//! AI TRPG のコアシステム（d100 技能％型、Discord 非依存の純ロジック）。
//!
//! 元: core/game/trpg/system.py
//!
//! 作法は d100 汎用 TRPG の範囲（技能値以下で成功）に留め、特定システムの
//! 固有名・固有データは使わない。能力値・技能・成功度はすべて AGO 独自の
//! 設計値。ダイスと成功度はコードが確定し、GM（LLM）は覆せない。
//!
//! Python 版との表現の差分:
//! - 能力値・技能の dict は挿入順を保つ `Vec<(String, i64)>` で表す。
//! - キャラシートの dict は `Character` 構造体に型付けした。精神
//!   ステータスはパックの任意ルールなので `Option`（キー無し = None）。

use rand::Rng;

use super::json::{int_map_to_json, py_int, Json};
use super::packs::{get_pack, Pack};

/// 能力値（全て％値として扱い、技能と同じ作法で判定する）。
pub const ABILITIES: [&str; 6] = ["筋力", "敏捷", "体力", "知力", "精神", "魅力"];

/// コア技能（名前, 群, 初期値）。テーマパックが差し替え・追加できる。
pub const CORE_SKILLS: [(&str, &str, i64); 21] = [
    // 知覚
    ("観察", "知覚", 25),
    ("聞き耳", "知覚", 20),
    ("追跡", "知覚", 10),
    ("第六感", "知覚", 10),
    // 対人
    ("説得", "対人", 10),
    ("交渉", "対人", 5),
    ("威圧", "対人", 15),
    ("嘘を見抜く", "対人", 5),
    ("変装", "対人", 5),
    // 知識・技術
    ("医学", "知識・技術", 5),
    ("応急手当", "知識・技術", 30),
    ("機械修理", "知識・技術", 10),
    ("電子機器", "知識・技術", 5),
    ("運転", "知識・技術", 20),
    ("学問", "知識・技術", 5),
    // 身体・戦闘
    ("運動", "身体・戦闘", 20),
    ("隠れる", "身体・戦闘", 20),
    ("鍵開け", "知識・技術", 5),
    ("近接戦闘", "身体・戦闘", 25),
    ("射撃", "身体・戦闘", 20),
    ("水泳", "身体・戦闘", 20),
];

/// 職業技能への上乗せ。
pub const OCCUPATION_BONUS: i64 = 30;
/// 興味技能への上乗せ。
pub const INTEREST_BONUS: i64 = 20;
/// 作成時の上限。
pub const SKILL_CAP: i64 = 85;
/// 能力値の振り直し（全体で1回まで）。
pub const MAX_REROLLS: usize = 1;

/// 成功度（system.py の LEVEL_LABELS のキー）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Critical,
    Hard,
    Success,
    Failure,
    Fumble,
}

impl Level {
    /// Python 版の文字列表現（"critical" 等）。
    pub fn as_str(&self) -> &'static str {
        match self {
            Level::Critical => "critical",
            Level::Hard => "hard",
            Level::Success => "success",
            Level::Failure => "failure",
            Level::Fumble => "fumble",
        }
    }

    /// 表示ラベル（LEVEL_LABELS）。
    pub fn label(&self) -> &'static str {
        match self {
            Level::Critical => "決定的成功",
            Level::Hard => "難しい成功",
            Level::Success => "成功",
            Level::Failure => "失敗",
            Level::Fumble => "決定的失敗",
        }
    }

    pub fn from_key(s: &str) -> Option<Level> {
        match s {
            "critical" => Some(Level::Critical),
            "hard" => Some(Level::Hard),
            "success" => Some(Level::Success),
            "failure" => Some(Level::Failure),
            "fumble" => Some(Level::Fumble),
            _ => None,
        }
    }
}

/// 成功とみなす段階か（SUCCESS_LEVELS）。
pub fn is_success(level: Level) -> bool {
    matches!(level, Level::Critical | Level::Hard | Level::Success)
}

/// d100 を1回振る（1〜100）。
pub fn roll_d100(rng: &mut impl Rng) -> i64 {
    rng.gen_range(1..=100)
}

/// ダイスの合計（count 個の sides 面ダイス）。
pub fn roll_dice(count: i64, sides: i64, rng: &mut impl Rng) -> i64 {
    let mut total = 0;
    for _ in 0..count.max(0) {
        total += rng.gen_range(1..=sides);
    }
    total
}

/// 出目と実効技能値から成功度を確定する（コードだけが決める）。
///
/// 順序が仕様: 1 は常時クリティカル、96 以上かつ実効値超過はファンブル、
/// 実効値の 1/5 以下は難しい成功（hard）。require_hard の時は通常成功を
/// 失敗に落とす。
pub fn success_level(roll: i64, effective: i64, require_hard: bool) -> Level {
    let mut level = if roll == 1 {
        Level::Critical
    } else if roll >= 96 && roll > effective {
        Level::Fumble
    } else if roll <= effective.div_euclid(5) {
        Level::Hard
    } else if roll <= effective {
        Level::Success
    } else {
        Level::Failure
    };
    if require_hard && level == Level::Success {
        level = Level::Failure;
    }
    level
}

/// 能力値マップから値を引く（無ければ None）。
pub fn map_get(map: &[(String, i64)], name: &str) -> Option<i64> {
    map.iter().find(|(k, _)| k == name).map(|(_, v)| *v)
}

fn map_set(map: &mut Vec<(String, i64)>, name: &str, value: i64) {
    if let Some(slot) = map.iter_mut().find(|(k, _)| k == name) {
        slot.1 = value;
    } else {
        map.push((name.to_string(), value));
    }
}

/// 能力値をダイス生成する（3d6×5、15〜90）。
pub fn roll_abilities(rng: &mut impl Rng) -> Vec<(String, i64)> {
    ABILITIES
        .iter()
        .map(|name| (name.to_string(), roll_dice(3, 6, rng) * 5))
        .collect()
}

/// 最大 HP（体力 // 5 + 10、体力が無ければ 50 として計算）。
pub fn max_hp_for(abilities: &[(String, i64)]) -> i64 {
    map_get(abilities, "体力").unwrap_or(50).div_euclid(5) + 10
}

/// 回避（敏捷 // 2、敏捷が無ければ 50 として計算）。
pub fn dodge_for(abilities: &[(String, i64)]) -> i64 {
    map_get(abilities, "敏捷").unwrap_or(50).div_euclid(2)
}

/// 技能表の1件（群と初期値）。
#[derive(Debug, Clone, PartialEq)]
pub struct SkillSpec {
    pub group: String,
    pub base: i64,
}

/// テーマパックを適用した技能表（名前 → 仕様、定義順）。
pub type SkillTable = Vec<(String, SkillSpec)>;

/// テーマパックを適用した技能表を返す（差し替え・追加・除外）。
/// 除外 → 追加の順で適用し、既存技能の差し替えは元の位置を保つ
/// （Python の dict 代入と同じ）。
pub fn skill_table_for_pack(pack: &Pack) -> SkillTable {
    let mut table: SkillTable = CORE_SKILLS
        .iter()
        .map(|(name, group, base)| {
            (
                name.to_string(),
                SkillSpec {
                    group: group.to_string(),
                    base: *base,
                },
            )
        })
        .collect();
    for name in &pack.remove_skills {
        table.retain(|(n, _)| n != name);
    }
    for (name, (group, base)) in &pack.extra_skills {
        let spec = SkillSpec {
            group: group.clone(),
            base: *base,
        };
        if let Some(slot) = table.iter_mut().find(|(n, _)| n == name) {
            slot.1 = spec;
        } else {
            table.push((name.clone(), spec));
        }
    }
    table
}

/// キャラクターシート。
#[derive(Debug, Clone, PartialEq)]
pub struct Character {
    pub name: String,
    pub occupation: String,
    pub background: String,
    pub pack_id: String,
    /// 能力値（挿入順）。
    pub abilities: Vec<(String, i64)>,
    /// 技能値（挿入順）。
    pub skills: Vec<(String, i64)>,
    pub max_hp: i64,
    pub hp: i64,
    pub dodge: i64,
    pub items: Vec<String>,
    /// 精神ステータス（mental パックのみ Some）。
    pub max_mental: Option<i64>,
    pub mental: Option<i64>,
}

impl Character {
    pub fn ability(&self, name: &str) -> Option<i64> {
        map_get(&self.abilities, name)
    }

    pub fn skill(&self, name: &str) -> Option<i64> {
        map_get(&self.skills, name)
    }

    /// Python の dict 形式にする（キー順も Python 版に合わせる）。
    pub fn to_json(&self) -> Json {
        let mut pairs = vec![
            ("name", Json::Str(self.name.clone())),
            ("occupation", Json::Str(self.occupation.clone())),
            ("background", Json::Str(self.background.clone())),
            ("pack_id", Json::Str(self.pack_id.clone())),
            ("abilities", int_map_to_json(&self.abilities)),
            ("skills", int_map_to_json(&self.skills)),
            ("max_hp", Json::Int(self.max_hp)),
            ("hp", Json::Int(self.hp)),
            ("dodge", Json::Int(self.dodge)),
            (
                "items",
                Json::Arr(self.items.iter().cloned().map(Json::Str).collect()),
            ),
        ];
        if let (Some(max_mental), Some(mental)) = (self.max_mental, self.mental) {
            pairs.push(("max_mental", Json::Int(max_mental)));
            pairs.push(("mental", Json::Int(mental)));
        }
        Json::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    /// Python の dict から読み込む（緩い変換: 数値化できない値は落とす、
    /// 欠けたキーは既定値。mental は max_mental と揃った時だけ復元する）。
    pub fn from_json(value: &Json) -> Option<Character> {
        value.as_obj()?;
        let get_str = |key: &str| -> String {
            value
                .get(key)
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string()
        };
        let get_int = |key: &str| -> i64 { value.get(key).and_then(py_int).unwrap_or(0) };
        let get_map = |key: &str| -> Vec<(String, i64)> {
            match value.get(key).and_then(|v| v.as_obj()) {
                Some(entries) => entries
                    .iter()
                    .filter_map(|(k, v)| py_int(v).map(|n| (k.clone(), n)))
                    .collect(),
                None => Vec::new(),
            }
        };
        let has_mental = value.get("mental").is_some() && value.get("max_mental").is_some();
        Some(Character {
            name: get_str("name"),
            occupation: get_str("occupation"),
            background: get_str("background"),
            pack_id: get_str("pack_id"),
            abilities: get_map("abilities"),
            skills: get_map("skills"),
            max_hp: get_int("max_hp"),
            hp: get_int("hp"),
            dodge: get_int("dodge"),
            items: match value.get("items").and_then(|v| v.as_arr()) {
                Some(items) => items
                    .iter()
                    .map(|v| v.as_str().unwrap_or("").to_string())
                    .collect(),
                None => Vec::new(),
            },
            max_mental: if has_mental {
                Some(get_int("max_mental"))
            } else {
                None
            },
            mental: if has_mental {
                Some(get_int("mental"))
            } else {
                None
            },
        })
    }
}

/// キャラシートを作る。職業技能と興味技能にボーナスを載せる。
///
/// Python 版は `abilities` 未指定時に内部で振る。こちらは abilities が
/// None の時だけ rng を使う（呼び出し側が常時渡す形に寄せた）。
#[allow(clippy::too_many_arguments)]
pub fn create_character(
    name: &str,
    occupation: &str,
    background: &str,
    pack: &Pack,
    interest_skills: &[&str],
    abilities: Option<&[(String, i64)]>,
    rng: &mut impl Rng,
) -> Character {
    let table = skill_table_for_pack(pack);
    let mut skills: Vec<(String, i64)> = table
        .iter()
        .map(|(name, spec)| (name.clone(), spec.base))
        .collect();
    for skill in pack.occupation_skills(occupation) {
        if let Some(current) = map_get(&skills, skill) {
            map_set(
                &mut skills,
                skill,
                (current + OCCUPATION_BONUS).min(SKILL_CAP),
            );
        }
    }
    for skill in interest_skills {
        if let Some(current) = map_get(&skills, skill) {
            map_set(
                &mut skills,
                skill,
                (current + INTEREST_BONUS).min(SKILL_CAP),
            );
        }
    }
    let rolled: Vec<(String, i64)> = match abilities {
        Some(given) => given.to_vec(),
        None => roll_abilities(rng),
    };
    let max_hp = max_hp_for(&rolled);
    let mut character = Character {
        name: {
            let trimmed: String = name.trim().chars().take(32).collect();
            if trimmed.is_empty() {
                "名無し".to_string()
            } else {
                trimmed
            }
        },
        occupation: occupation.to_string(),
        background: background.chars().take(200).collect(),
        pack_id: pack.id.clone(),
        abilities: rolled.clone(),
        skills,
        max_hp,
        hp: max_hp,
        dodge: dodge_for(&rolled),
        items: pack.starting_items.clone(),
        max_mental: None,
        mental: None,
    };
    if pack.mental {
        // 減少型の精神ステータスはテーマパックの任意ルール（ホラー系で有効）。
        let max_mental = map_get(&rolled, "精神").unwrap_or(50);
        character.max_mental = Some(max_mental);
        character.mental = Some(max_mental);
    }
    character
}

/// 能力値を ABILITIES の順で1行に並べる。
pub fn abilities_text(abilities: &[(String, i64)]) -> String {
    ABILITIES
        .iter()
        .map(|name| format!("{}{}", name, map_get(abilities, name).unwrap_or(0)))
        .collect::<Vec<_>>()
        .join(" ")
}

/// キャラシートの詳細テキスト（全技能を群ごとに表示）。
pub fn full_sheet_text(character: &Character) -> String {
    // 群はパック適用後の技能表から引く（パック追加技能の群も正しく出す）。
    let table = skill_table_for_pack(get_pack(&character.pack_id));
    let group_of = |skill: &str| -> String {
        table
            .iter()
            .find(|(name, _)| name == skill)
            .map(|(_, spec)| spec.group.clone())
            .unwrap_or_else(|| "その他".to_string())
    };
    let mut groups: Vec<(String, Vec<(String, i64)>)> = Vec::new();
    for (skill, value) in &character.skills {
        let group = group_of(skill);
        if let Some(slot) = groups.iter_mut().find(|(g, _)| *g == group) {
            slot.1.push((skill.clone(), *value));
        } else {
            groups.push((group, vec![(skill.clone(), *value)]));
        }
    }
    let mut lines = vec![
        format!("**{}**（{}）", character.name, character.occupation),
        format!(
            "HP {}/{}　回避 {}",
            character.hp, character.max_hp, character.dodge
        ),
    ];
    if let (Some(mental), Some(max_mental)) = (character.mental, character.max_mental) {
        lines.push(format!("精神 {mental}/{max_mental}"));
    }
    lines.push(format!("能力: {}", abilities_text(&character.abilities)));
    lines.push("技能:".to_string());
    for (group, skills) in &groups {
        let joined = skills
            .iter()
            .map(|(name, value)| format!("{name}{value}"))
            .collect::<Vec<_>>()
            .join(" ");
        lines.push(format!("　{group}: {joined}"));
    }
    if !character.items.is_empty() {
        lines.push(format!("所持品: {}", character.items.join("、")));
    }
    if !character.background.is_empty() {
        lines.push(format!("背景: {}", character.background));
    }
    lines.join("\n")
}

/// キャラシートの要約テキスト（パネル表示用）。
pub fn sheet_text(character: &Character) -> String {
    let abilities = character
        .abilities
        .iter()
        .map(|(k, v)| format!("{k}{v}"))
        .collect::<Vec<_>>()
        .join(" ");
    // Python の sorted(key=-value) は安定ソート（同値は挿入順）。
    let mut strong = character.skills.clone();
    strong.sort_by_key(|a| std::cmp::Reverse(a.1));
    strong.truncate(6);
    let skills = strong
        .iter()
        .map(|(k, v)| format!("{k}{v}"))
        .collect::<Vec<_>>()
        .join(" ");
    let mut lines = vec![
        format!("**{}**（{}）", character.name, character.occupation),
        format!(
            "HP {}/{}　回避 {}",
            character.hp, character.max_hp, character.dodge
        ),
    ];
    if let (Some(mental), Some(max_mental)) = (character.mental, character.max_mental) {
        lines.insert(2, format!("精神 {mental}/{max_mental}"));
    }
    lines.push(format!("能力: {abilities}"));
    lines.push(format!("主な技能: {skills}"));
    if !character.items.is_empty() {
        lines.push(format!("所持品: {}", character.items.join("、")));
    }
    if !character.background.is_empty() {
        lines.push(character.background.clone());
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::game::trpg::packs::get_pack;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn fixed_abilities() -> Vec<(String, i64)> {
        [
            ("筋力", 60),
            ("敏捷", 55),
            ("体力", 45),
            ("知力", 70),
            ("精神", 50),
            ("魅力", 40),
        ]
        .iter()
        .map(|(k, v)| (k.to_string(), *v))
        .collect()
    }

    #[test]
    fn success_level_oracle_table() {
        // Python オラクル（system.success_level の実測表）から抜粋。
        // (effective, roll, level, require_hard時のlevel)
        let cases: [(i64, i64, Level, Level); 24] = [
            (0, 1, Level::Critical, Level::Critical),
            (0, 2, Level::Failure, Level::Failure),
            (0, 96, Level::Fumble, Level::Fumble),
            (1, 2, Level::Failure, Level::Failure),
            (5, 1, Level::Critical, Level::Critical),
            (5, 10, Level::Failure, Level::Failure),
            (20, 2, Level::Hard, Level::Hard),
            (20, 10, Level::Success, Level::Failure),
            (25, 2, Level::Hard, Level::Hard),
            (25, 10, Level::Success, Level::Failure),
            (25, 20, Level::Success, Level::Failure),
            (50, 10, Level::Hard, Level::Hard),
            (50, 17, Level::Success, Level::Failure),
            (50, 50, Level::Success, Level::Failure),
            (50, 85, Level::Failure, Level::Failure),
            (50, 96, Level::Fumble, Level::Fumble),
            (85, 17, Level::Hard, Level::Hard),
            (85, 85, Level::Success, Level::Failure),
            (85, 95, Level::Failure, Level::Failure),
            (85, 96, Level::Fumble, Level::Fumble),
            (99, 96, Level::Success, Level::Failure),
            (99, 99, Level::Success, Level::Failure),
            (100, 100, Level::Success, Level::Failure),
            (100, 20, Level::Hard, Level::Hard),
        ];
        for (eff, roll, want, want_hard) in cases {
            assert_eq!(
                success_level(roll, eff, false),
                want,
                "eff={eff} roll={roll}"
            );
            assert_eq!(
                success_level(roll, eff, true),
                want_hard,
                "eff={eff} roll={roll} hard"
            );
        }
        assert!(is_success(Level::Critical));
        assert!(is_success(Level::Hard));
        assert!(is_success(Level::Success));
        assert!(!is_success(Level::Failure));
        assert!(!is_success(Level::Fumble));
        assert_eq!(Level::Fumble.label(), "決定的失敗");
        assert_eq!(Level::Hard.as_str(), "hard");
    }

    #[test]
    fn dice_ranges() {
        let mut rng = StdRng::seed_from_u64(7);
        for _ in 0..200 {
            let v = roll_d100(&mut rng);
            assert!((1..=100).contains(&v));
        }
        let mut rng = StdRng::seed_from_u64(7);
        for _ in 0..200 {
            let v = roll_dice(3, 6, &mut rng);
            assert!((3..=18).contains(&v));
        }
        let mut rng = StdRng::seed_from_u64(7);
        assert_eq!(roll_dice(0, 6, &mut rng), 0);
        assert_eq!(roll_dice(-2, 6, &mut rng), 0);
    }

    #[test]
    fn roll_abilities_shape() {
        let mut rng = StdRng::seed_from_u64(42);
        let abilities = roll_abilities(&mut rng);
        assert_eq!(abilities.len(), 6);
        assert_eq!(
            abilities
                .iter()
                .map(|(k, _)| k.as_str())
                .collect::<Vec<_>>(),
            ABILITIES.to_vec()
        );
        for (_, v) in &abilities {
            assert!((15..=90).contains(v) && v % 5 == 0);
        }
    }

    #[test]
    fn hp_and_dodge_oracle() {
        // Python オラクル: 体力45 → 19、敏捷55 → 27、空 dict は 50 基準。
        assert_eq!(max_hp_for(&fixed_abilities()), 19);
        assert_eq!(dodge_for(&fixed_abilities()), 27);
        assert_eq!(max_hp_for(&[]), 20);
        assert_eq!(dodge_for(&[]), 25);
    }

    #[test]
    fn skill_table_fantasy_oracle() {
        // Python オラクル: fantasy は 電子機器/運転 を除き、魔法/生存 を末尾に追加。
        let table = skill_table_for_pack(get_pack("fantasy"));
        let names: Vec<&str> = table.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names.len(), 21);
        assert!(!names.contains(&"電子機器"));
        assert!(!names.contains(&"運転"));
        assert_eq!(names[19], "魔法");
        assert_eq!(names[20], "生存");
        let magic = &table[19].1;
        assert_eq!(magic.group, "知識・技術");
        assert_eq!(magic.base, 5);
        // mystery はコア技能そのまま（21件）。
        let table = skill_table_for_pack(get_pack("modern_mystery"));
        assert_eq!(table.len(), 21);
        assert_eq!(table[0].0, "観察");
        assert_eq!(table[0].1.base, 25);
    }

    #[test]
    fn create_character_fantasy_oracle() {
        // Python オラクル（create_character の実測）と全項目一致。
        let mut rng = StdRng::seed_from_u64(1);
        let c = create_character(
            "アリア",
            "魔術師",
            "塔の弟子",
            get_pack("fantasy"),
            &["魔法", "生存", "電子機器"],
            Some(&fixed_abilities()),
            &mut rng,
        );
        assert_eq!(c.name, "アリア");
        assert_eq!(c.max_hp, 19);
        assert_eq!(c.hp, 19);
        assert_eq!(c.dodge, 27);
        assert_eq!(c.skill("観察"), Some(55)); // 25 + 職業30
        assert_eq!(c.skill("魔法"), Some(55)); // 5 + 職業30 + 興味20
        assert_eq!(c.skill("生存"), Some(30)); // 10 + 興味20
        assert_eq!(c.skill("学問"), Some(35));
        assert_eq!(c.skill("第六感"), Some(40));
        assert_eq!(c.skill("電子機器"), None); // パックで除外済み
        assert_eq!(c.items, vec!["たいまつ", "保存食", "ロープ"]);
        assert_eq!(c.mental, None);
        assert_eq!(
            sheet_text(&c),
            "**アリア**（魔術師）\nHP 19/19　回避 27\n能力: 筋力60 敏捷55 体力45 知力70 精神50 魅力40\n主な技能: 観察55 魔法55 第六感40 学問35 応急手当30 生存30\n所持品: たいまつ、保存食、ロープ\n塔の弟子"
        );
        assert_eq!(
            full_sheet_text(&c),
            "**アリア**（魔術師）\nHP 19/19　回避 27\n能力: 筋力60 敏捷55 体力45 知力70 精神50 魅力40\n技能:\n　知覚: 観察55 聞き耳20 追跡10 第六感40\n　対人: 説得10 交渉5 威圧15 嘘を見抜く5 変装5\n　知識・技術: 医学5 応急手当30 機械修理10 学問35 鍵開け5 魔法55\n　身体・戦闘: 運動20 隠れる20 近接戦闘25 射撃20 水泳20 生存30\n所持品: たいまつ、保存食、ロープ\n背景: 塔の弟子"
        );
    }

    #[test]
    fn create_character_horror_has_mental() {
        // Python オラクル: horror は精神 = 精神能力値、シートに精神行が入る。
        let mut rng = StdRng::seed_from_u64(1);
        let c = create_character(
            "佐藤",
            "看護師",
            "",
            get_pack("modern_horror"),
            &["第六感"],
            Some(&fixed_abilities()),
            &mut rng,
        );
        assert_eq!(c.max_mental, Some(50));
        assert_eq!(c.mental, Some(50));
        assert_eq!(c.skill("応急手当"), Some(60));
        assert_eq!(
            sheet_text(&c),
            "**佐藤**（看護師）\nHP 19/19　回避 27\n精神 50/50\n能力: 筋力60 敏捷55 体力45 知力70 精神50 魅力40\n主な技能: 応急手当60 観察55 説得40 医学35 第六感30 近接戦闘25\n所持品: スマートフォン、懐中電灯"
        );
    }

    #[test]
    fn create_character_name_and_background_rules() {
        // Python オラクル: 空白だけの名前は「名無し」、背景は200字で切る。
        let mut rng = StdRng::seed_from_u64(1);
        let c = create_character(
            "   ",
            "学生",
            &"x".repeat(250),
            get_pack("modern_mystery"),
            &[],
            Some(&fixed_abilities()),
            &mut rng,
        );
        assert_eq!(c.name, "名無し");
        assert_eq!(c.background.chars().count(), 200);
        // 名前は前後空白を除いて32字まで。
        let c = create_character(
            "  山田 太郎  ",
            "探偵",
            "元刑事。",
            get_pack("modern_mystery"),
            &["観察", "運転"],
            Some(&fixed_abilities()),
            &mut rng,
        );
        assert_eq!(c.name, "山田 太郎");
        assert_eq!(c.skill("観察"), Some(75)); // 25 + 職業30 + 興味20
    }

    #[test]
    fn create_character_unknown_occupation_and_interest() {
        // Python オラクル: 存在しない職業・技能はボーナスなしで素通り。
        let mut rng = StdRng::seed_from_u64(1);
        let c = create_character(
            "謎",
            "存在しない職業",
            "",
            get_pack("modern_mystery"),
            &["存在しない技能"],
            Some(&fixed_abilities()),
            &mut rng,
        );
        assert_eq!(c.skills.len(), 21);
        assert_eq!(c.skill("観察"), Some(25));
    }

    #[test]
    fn character_json_roundtrip() {
        let mut rng = StdRng::seed_from_u64(1);
        let c = create_character(
            "佐藤",
            "看護師",
            "",
            get_pack("modern_horror"),
            &["第六感"],
            Some(&fixed_abilities()),
            &mut rng,
        );
        let back = Character::from_json(&c.to_json()).unwrap();
        assert_eq!(back, c);
    }

    #[test]
    fn abilities_text_oracle() {
        assert_eq!(
            abilities_text(&fixed_abilities()),
            "筋力60 敏捷55 体力45 知力70 精神50 魅力40"
        );
        assert_eq!(abilities_text(&[]), "筋力0 敏捷0 体力0 知力0 精神0 魅力0");
    }
}
