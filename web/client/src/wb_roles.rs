//! 冒険役職・技・実績（純粋ロジック）。
//!
//! 原本: deshihito/BOT web/lib/worldbox/roles.ts + achievements.ts。
//! 役職は国の役職とは無関係に本人が選ぶ「職業」で、常時効果1つ＋
//! 専門行為1つ。技はダブルタップの単一ジェスチャで発動する。

use std::collections::HashMap;

use crate::wb_profile::PlayerProfile;

// ---------------------------------------------------------------- 技

/// スキル演出プリセット名（fx.ts の SkillFxKind と対応）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkillDef {
    pub id: &'static str,
    pub name: &'static str,
    pub fx: &'static str,
    pub min_rank: i64,
    pub cooldown_ms: f64,
    pub radius: f64,
    pub power: f64,
}

pub const SKILLS: &[SkillDef] = &[
    SkillDef {
        id: "sweep",
        name: "薙ぎ払い",
        fx: "sweep",
        min_rank: 1,
        cooldown_ms: 12_000.0,
        radius: 1.7,
        power: 1.5,
    },
    SkillDef {
        id: "whirlwind",
        name: "旋風斬り",
        fx: "whirlwind",
        min_rank: 3,
        cooldown_ms: 30_000.0,
        radius: 2.3,
        power: 2.0,
    },
    SkillDef {
        id: "ice_lance",
        name: "アイスランス",
        fx: "ice_lance",
        min_rank: 1,
        cooldown_ms: 16_000.0,
        radius: 0.0,
        power: 0.8,
    },
    SkillDef {
        id: "thunder_strike",
        name: "サンダーストライク",
        fx: "thunder_strike",
        min_rank: 5,
        cooldown_ms: 45_000.0,
        radius: 0.0,
        power: 3.0,
    },
    SkillDef {
        id: "poison_field",
        name: "ポイズンフィールド",
        fx: "poison_field",
        min_rank: 1,
        cooldown_ms: 25_000.0,
        radius: 2.0,
        power: 1.2,
    },
    SkillDef {
        id: "arrow_rain",
        name: "アローレイン",
        fx: "arrow_rain",
        min_rank: 3,
        cooldown_ms: 40_000.0,
        radius: 2.1,
        power: 1.8,
    },
    SkillDef {
        id: "fireball",
        name: "ファイアーボール",
        fx: "fireball",
        min_rank: 1,
        cooldown_ms: 20_000.0,
        radius: 1.0,
        power: 2.0,
    },
    SkillDef {
        id: "meteor",
        name: "メテオ",
        fx: "meteor",
        min_rank: 5,
        cooldown_ms: 60_000.0,
        radius: 2.5,
        power: 2.5,
    },
    SkillDef {
        id: "heal_zone",
        name: "ヒーリングゾーン",
        fx: "heal_zone",
        min_rank: 1,
        cooldown_ms: 45_000.0,
        radius: 2.25,
        power: 30.0,
    },
    SkillDef {
        id: "taunt",
        name: "挑発",
        fx: "taunt",
        min_rank: 1,
        cooldown_ms: 20_000.0,
        radius: 3.5,
        power: 0.0,
    },
    SkillDef {
        id: "porter",
        name: "ポーター設置",
        fx: "warp",
        min_rank: 1,
        cooldown_ms: 30_000.0,
        radius: 0.0,
        power: 0.0,
    },
];

pub fn skill_by_id(id: &str) -> Option<&'static SkillDef> {
    SKILLS.iter().find(|s| s.id == id)
}

// ---------------------------------------------------------------- 役職

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoleDef {
    pub id: &'static str,
    pub name: &'static str,
    /// ネームプレート等で使う短い記号（絵文字は使わない）。
    pub symbol: &'static str,
    pub passive_name: &'static str,
    pub specialty_name: &'static str,
    pub skills: &'static [&'static str],
}

pub const ADVENTURE_ROLES: &[RoleDef] = &[
    RoleDef {
        id: "free",
        name: "自由人",
        symbol: "—",
        passive_name: "なし",
        specialty_name: "なし",
        skills: &[],
    },
    RoleDef {
        id: "blade",
        name: "剣士",
        symbol: "剣",
        passive_name: "剣の攻撃上昇",
        specialty_name: "大振り",
        skills: &["sweep", "whirlwind"],
    },
    RoleDef {
        id: "guard",
        name: "守護",
        symbol: "盾",
        passive_name: "最大HP上昇・味方を守る",
        specialty_name: "挑発",
        skills: &["ice_lance", "thunder_strike", "taunt"],
    },
    RoleDef {
        id: "scout",
        name: "斥候",
        symbol: "斥",
        passive_name: "移動スタミナ節約",
        specialty_name: "罠の探知",
        skills: &["poison_field", "arrow_rain"],
    },
    RoleDef {
        id: "miner",
        name: "採掘者",
        symbol: "採",
        passive_name: "鉱脈の追加ドロップ",
        specialty_name: "鉱脈探知",
        skills: &["fireball", "meteor"],
    },
    RoleDef {
        id: "medic",
        name: "薬師",
        symbol: "薬",
        passive_name: "回復アイテム強化",
        specialty_name: "蘇生",
        skills: &["heal_zone"],
    },
    RoleDef {
        id: "teleporter",
        name: "テレポーター",
        symbol: "ポ",
        passive_name: "ポーター設置",
        specialty_name: "ポーター設置",
        skills: &["porter"],
    },
];

pub fn role_by_id(id: &str) -> &'static RoleDef {
    ADVENTURE_ROLES
        .iter()
        .find(|r| r.id == id)
        .unwrap_or(&ADVENTURE_ROLES[0])
}

pub fn is_adventure_role_id(id: &str) -> bool {
    ADVENTURE_ROLES.iter().any(|r| r.id == id)
}

// ---------------------------------------------------------------- 熟練

/// ランク到達に必要な累計 XP（ランク1は 0）。
pub const MASTERY_THRESHOLDS: &[i64] = &[0, 30, 80, 160, 300];
pub const MASTERY_MAX_RANK: i64 = 5;

pub fn rank_for_xp(xp: i64) -> i64 {
    let mut rank = 1i64;
    for (i, t) in MASTERY_THRESHOLDS.iter().enumerate() {
        if xp >= *t {
            rank = i as i64 + 1;
        }
    }
    rank.min(MASTERY_MAX_RANK)
}

pub fn mastery_rank_of(profile: &PlayerProfile, role: &str) -> i64 {
    rank_for_xp(profile.mastery.get(role).copied().unwrap_or(0))
}

// ---------------------------------------------------------------- 常時効果

/// 剣士の剣攻撃倍率。
pub const BLADE_ATTACK_MULT: f64 = 1.25;
/// 守護の隣接味方への被ダメージ軽減率。
pub const GUARD_AURA_REDUCTION: f64 = 0.3;
/// 採掘者の追加ドロップ抽選確率。
pub const MINER_BONUS_CHANCE: f64 = 0.3;
/// 斥候の移動スタミナ消費倍率。
pub const SCOUT_STAMINA_MULT: f64 = 0.8;

// ---------------------------------------------------------------- 技の選択

/// その役職・ランクでダブルタップ発動できる技（上位ランクで置き換わる
/// 分は最上位のみ。挑発とポーター設置は専用分岐のため返さない）。
pub fn active_skill_for(profile: &PlayerProfile) -> Option<&'static SkillDef> {
    let def = role_by_id(&profile.role);
    let rank = mastery_rank_of(profile, &profile.role);
    let mut best: Option<&'static SkillDef> = None;
    for id in def.skills {
        if *id == "taunt" || *id == "porter" {
            continue;
        }
        let skill = skill_by_id(id)?;
        if rank >= skill.min_rank {
            best = Some(skill);
        }
    }
    best
}

/// クールタイムの残りミリ秒（0 は発動可）。
pub fn skill_cooldown_left(profile: &PlayerProfile, skill_id: &str, now: f64) -> f64 {
    let Some(skill) = skill_by_id(skill_id) else {
        return 0.0;
    };
    let at = profile.skill_at.get(skill_id).copied().unwrap_or(0) as f64;
    (at + skill.cooldown_ms - now).max(0.0)
}

// ---------------------------------------------------------------- 転職コスト

/// 転職（2回目以降の役職変更）の価格。
pub const ROLE_CHANGE_COST: i64 = 100_000;

/// その変更に掛かるコイン。初めての役職選択は無料、同じ役職の再選択は無料。
pub fn role_change_cost(profile: &PlayerProfile, next_role: &str) -> i64 {
    if next_role == profile.role {
        return 0;
    }
    let picked = profile.role_picked || profile.role != "free";
    if picked {
        ROLE_CHANGE_COST
    } else {
        0
    }
}

/// ダンジョンの解放条件: F2 はランク2+ が1人、ボス部屋はランク3+ が1人。
pub fn party_gate_satisfied(ranks: &[i64], gate: &str) -> bool {
    let need = if gate == "floor2" { 2 } else { 3 };
    ranks.iter().any(|r| *r >= need)
}

// ---------------------------------------------------------------- 実績・称号
// achievements.ts の移植。

pub const STAT_KEYS: &[&str] = &[
    "chops",
    "mines",
    "harvests",
    "places",
    "fortifies",
    "crafts",
    "smelts",
    "cooks",
    "weaves",
    "enhances",
    "kills",
    "bossKills",
    "dungeons",
    "trades",
    "fishes",
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AchievementDef {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub label: &'static str,
    pub target: i64,
    pub title: &'static str,
    pub announce: bool,
}

pub const ACHIEVEMENT_CATEGORY_NAMES: &[(&str, &str)] = &[
    ("gather", "開拓"),
    ("craft", "クラフト"),
    ("combat", "戦闘"),
    ("social", "交流"),
];

pub fn achievement_category_name(cat: &str) -> &'static str {
    ACHIEVEMENT_CATEGORY_NAMES
        .iter()
        .find(|(k, _)| *k == cat)
        .map(|(_, v)| *v)
        .unwrap_or("")
}

/// 装備できる称号の最大文字数。
pub const PLAYER_TITLE_MAX: usize = 12;

pub const ACHIEVEMENTS: &[AchievementDef] = &[
    AchievementDef {
        id: "first_chop",
        name: "森への第一歩",
        category: "gather",
        label: "伐採 1回",
        target: 1,
        title: "木こり",
        announce: false,
    },
    AchievementDef {
        id: "master_miner",
        name: "岩盤を砕く者",
        category: "gather",
        label: "採掘 50回",
        target: 50,
        title: "鉱夫",
        announce: false,
    },
    AchievementDef {
        id: "harvest_50",
        name: "実りの季節",
        category: "gather",
        label: "収穫 50回",
        target: 50,
        title: "農匠",
        announce: false,
    },
    AchievementDef {
        id: "master_builder",
        name: "世界を創る手",
        category: "gather",
        label: "建築設置 100回",
        target: 100,
        title: "建築家",
        announce: false,
    },
    AchievementDef {
        id: "iron_bastion",
        name: "鉄壁の守り手",
        category: "gather",
        label: "要塞化 10回",
        target: 10,
        title: "城塞守",
        announce: false,
    },
    AchievementDef {
        id: "angler_20",
        name: "太公望",
        category: "gather",
        label: "釣り 20回",
        target: 20,
        title: "釣り師",
        announce: false,
    },
    AchievementDef {
        id: "first_craft",
        name: "職人の目覚め",
        category: "craft",
        label: "製作 1回",
        target: 1,
        title: "見習い職人",
        announce: false,
    },
    AchievementDef {
        id: "chef_25",
        name: "森の料理番",
        category: "craft",
        label: "調理 25回",
        target: 25,
        title: "料理長",
        announce: false,
    },
    AchievementDef {
        id: "smith_30",
        name: "炉端の熟練",
        category: "craft",
        label: "精錬・合成 30回",
        target: 30,
        title: "鍛冶師",
        announce: false,
    },
    AchievementDef {
        id: "enchanter",
        name: "限界突破",
        category: "craft",
        label: "道具強化 1回",
        target: 1,
        title: "研鑽者",
        announce: true,
    },
    AchievementDef {
        id: "recipe_collector",
        name: "知恵の探究者",
        category: "craft",
        label: "レシピ発見 15種",
        target: 15,
        title: "博物学者",
        announce: true,
    },
    AchievementDef {
        id: "first_kill",
        name: "初陣の勇気",
        category: "combat",
        label: "討伐 1体",
        target: 1,
        title: "冒険者",
        announce: false,
    },
    AchievementDef {
        id: "slayer_50",
        name: "百戦錬磨",
        category: "combat",
        label: "討伐 50体",
        target: 50,
        title: "討伐隊",
        announce: false,
    },
    AchievementDef {
        id: "boss_slayer",
        name: "巨獣を屠る者",
        category: "combat",
        label: "ボス討伐 1体",
        target: 1,
        title: "竜殺し",
        announce: true,
    },
    AchievementDef {
        id: "boss_legend",
        name: "伝説の英雄",
        category: "combat",
        label: "ボス討伐 5体",
        target: 5,
        title: "英雄",
        announce: true,
    },
    AchievementDef {
        id: "dungeon_conqueror",
        name: "深淵踏破",
        category: "combat",
        label: "迷宮制覇 1回",
        target: 1,
        title: "迷宮踏破者",
        announce: true,
    },
    AchievementDef {
        id: "first_trade",
        name: "商いの縁",
        category: "social",
        label: "取引完了 1回",
        target: 1,
        title: "行商人",
        announce: false,
    },
    AchievementDef {
        id: "merchant_10",
        name: "大商人の風格",
        category: "social",
        label: "取引完了 10回",
        target: 10,
        title: "豪商",
        announce: true,
    },
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AchievementProgress {
    pub def: &'static AchievementDef,
    pub current: i64,
    pub target: i64,
    pub unlocked: bool,
}

pub fn sanitize_player_title(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    cleaned.trim().chars().take(PLAYER_TITLE_MAX).collect()
}

fn stat(stats: &HashMap<String, i64>, key: &str) -> i64 {
    stats.get(key).copied().unwrap_or(0)
}

/// 実績 ID ごとの現在達成度。
pub fn achievement_progress_value(
    id: &str,
    stats: &HashMap<String, i64>,
    discovered_recipes: &[String],
) -> i64 {
    match id {
        "first_chop" => stat(stats, "chops"),
        "master_miner" => stat(stats, "mines"),
        "harvest_50" => stat(stats, "harvests"),
        "master_builder" => stat(stats, "places"),
        "iron_bastion" => stat(stats, "fortifies"),
        "angler_20" => stat(stats, "fishes"),
        "first_craft" => {
            stat(stats, "crafts")
                + stat(stats, "smelts")
                + stat(stats, "cooks")
                + stat(stats, "weaves")
        }
        "chef_25" => stat(stats, "cooks"),
        "smith_30" => stat(stats, "smelts") + stat(stats, "crafts"),
        "enchanter" => stat(stats, "enhances"),
        "recipe_collector" => discovered_recipes.len() as i64,
        "first_kill" | "slayer_50" => stat(stats, "kills"),
        "boss_slayer" | "boss_legend" => stat(stats, "bossKills"),
        "dungeon_conqueror" => stat(stats, "dungeons"),
        "first_trade" | "merchant_10" => stat(stats, "trades"),
        _ => 0,
    }
}

pub fn evaluate_achievements(profile: &PlayerProfile) -> Vec<AchievementProgress> {
    ACHIEVEMENTS
        .iter()
        .map(|def| {
            let raw =
                achievement_progress_value(def.id, &profile.stats, &profile.discovered_recipes)
                    .max(0);
            AchievementProgress {
                def,
                current: raw.min(def.target),
                target: def.target,
                unlocked: raw >= def.target,
            }
        })
        .collect()
}

pub fn unlocked_titles(profile: &PlayerProfile) -> Vec<&'static str> {
    evaluate_achievements(profile)
        .into_iter()
        .filter(|a| a.unlocked)
        .map(|a| a.def.title)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wb_profile::{default_profile, PlayerProfile};

    fn profile(role: &str, xp: i64) -> PlayerProfile {
        let mut p = default_profile();
        p.role = role.to_string();
        p.mastery.insert(role.to_string(), xp);
        p
    }

    #[test]
    fn ranks_and_skills() {
        assert_eq!(rank_for_xp(0), 1);
        assert_eq!(rank_for_xp(29), 1);
        assert_eq!(rank_for_xp(30), 2);
        assert_eq!(rank_for_xp(300), 5);
        assert_eq!(rank_for_xp(9999), 5);
        // 剣士ランク1は薙ぎ払い、ランク3で旋風斬りに置き換わる。
        assert_eq!(active_skill_for(&profile("blade", 0)).unwrap().id, "sweep");
        assert_eq!(
            active_skill_for(&profile("blade", 80)).unwrap().id,
            "whirlwind"
        );
        // 守護の通常技はアイスランス（挑発は返さない）。
        assert_eq!(
            active_skill_for(&profile("guard", 0)).unwrap().id,
            "ice_lance"
        );
        // テレポーターは戦闘技を持たない。
        assert!(active_skill_for(&profile("teleporter", 300)).is_none());
        assert!(active_skill_for(&profile("free", 0)).is_none());
    }

    #[test]
    fn cooldown_and_cost() {
        let mut p = profile("blade", 0);
        p.skill_at.insert("sweep".to_string(), 1000);
        assert_eq!(skill_cooldown_left(&p, "sweep", 5000.0), 8000.0);
        assert_eq!(skill_cooldown_left(&p, "sweep", 13000.0), 0.0);
        // 初回選択は無料、2回目以降は 100,000。
        let mut q = default_profile();
        assert_eq!(role_change_cost(&q, "blade"), 0);
        q.role = "blade".to_string();
        q.role_picked = true;
        assert_eq!(role_change_cost(&q, "guard"), ROLE_CHANGE_COST);
        assert_eq!(role_change_cost(&q, "blade"), 0);
    }

    #[test]
    fn achievements_evaluate() {
        let mut p = default_profile();
        p.stats.insert("chops".to_string(), 3);
        p.stats.insert("crafts".to_string(), 1);
        p.discovered_recipes = (0..15).map(|i| format!("r{i}")).collect();
        let prog = evaluate_achievements(&p);
        assert_eq!(prog.len(), 18);
        let by_id = |id: &str| prog.iter().find(|a| a.def.id == id).unwrap();
        assert!(by_id("first_chop").unlocked);
        assert_eq!(by_id("first_chop").current, 1); // target で丸める
        assert!(by_id("first_craft").unlocked);
        assert!(by_id("recipe_collector").unlocked);
        assert!(!by_id("master_miner").unlocked);
        assert!(unlocked_titles(&p).contains(&"木こり"));
        assert_eq!(
            sanitize_player_title(" あ\u{7}bcdefghijklm "),
            "あ bcdefghijk"
        );
    }
}
