//! LLL（画像鑑定カードバトル）の純粋ロジック。
//!
//! 原本: deshihito/BOT web/lib/lll/lll-game.ts
//! 鑑定（ティア・ステータス・属性の決定的生成）、AI 言葉の検証、
//! フォールバック言葉、強化計算、スターター、ラダー敵デッキを集約する。
//! バトル進行は lll_battle.rs（原本 lib/lll/lll-battle.ts）。

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LllElement {
    Fire,
    Water,
    Wind,
    Earth,
    Light,
    Dark,
}

impl LllElement {
    pub fn as_str(&self) -> &'static str {
        match self {
            LllElement::Fire => "fire",
            LllElement::Water => "water",
            LllElement::Wind => "wind",
            LllElement::Earth => "earth",
            LllElement::Light => "light",
            LllElement::Dark => "dark",
        }
    }
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "fire" => Some(LllElement::Fire),
            "water" => Some(LllElement::Water),
            "wind" => Some(LllElement::Wind),
            "earth" => Some(LllElement::Earth),
            "light" => Some(LllElement::Light),
            "dark" => Some(LllElement::Dark),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LllTier {
    Normal,
    Elite,
    Legend,
}

impl LllTier {
    pub fn as_str(&self) -> &'static str {
        match self {
            LllTier::Normal => "normal",
            LllTier::Elite => "elite",
            LllTier::Legend => "legend",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LllSkillKind {
    Damage,
    Heal,
    Shield,
    Burn,
    Stun,
    GuardBreak,
    Overdrive,
    Drain,
}

impl LllSkillKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            LllSkillKind::Damage => "damage",
            LllSkillKind::Heal => "heal",
            LllSkillKind::Shield => "shield",
            LllSkillKind::Burn => "burn",
            LllSkillKind::Stun => "stun",
            LllSkillKind::GuardBreak => "guard_break",
            LllSkillKind::Overdrive => "overdrive",
            LllSkillKind::Drain => "drain",
        }
    }
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "damage" => Some(LllSkillKind::Damage),
            "heal" => Some(LllSkillKind::Heal),
            "shield" => Some(LllSkillKind::Shield),
            "burn" => Some(LllSkillKind::Burn),
            "stun" => Some(LllSkillKind::Stun),
            "guard_break" => Some(LllSkillKind::GuardBreak),
            "overdrive" => Some(LllSkillKind::Overdrive),
            "drain" => Some(LllSkillKind::Drain),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LllTraitKind {
    Regen,
    Thorns,
    Haste,
    Guard,
    Focus,
}

impl LllTraitKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            LllTraitKind::Regen => "regen",
            LllTraitKind::Thorns => "thorns",
            LllTraitKind::Haste => "haste",
            LllTraitKind::Guard => "guard",
            LllTraitKind::Focus => "focus",
        }
    }
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "regen" => Some(LllTraitKind::Regen),
            "thorns" => Some(LllTraitKind::Thorns),
            "haste" => Some(LllTraitKind::Haste),
            "guard" => Some(LllTraitKind::Guard),
            "focus" => Some(LllTraitKind::Focus),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LllSkill {
    pub name: String,
    pub kind: LllSkillKind,
    pub power: i64,
    pub cooldown: i64,
    pub ap: i64,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LllTrait {
    pub name: String,
    pub kind: LllTraitKind,
    pub description: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct LllStats {
    pub hp: i64,
    pub atk: i64,
    pub def: i64,
    pub spd: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LllCard {
    pub id: String,
    pub name: String,
    pub flavor: String,
    pub element: LllElement,
    pub tier: LllTier,
    pub kind: String,
    pub stats: LllStats,
    pub skills: Vec<LllSkill>,
    #[serde(rename = "trait")]
    pub trait_: LllTrait,
    #[serde(
        rename = "imageDataUrl",
        skip_serializing_if = "Option::is_none",
        default
    )]
    pub image_data_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub glyph: Option<String>,
    #[serde(rename = "imageHash", skip_serializing_if = "Option::is_none", default)]
    pub image_hash: Option<String>,
    pub level: i64,
    #[serde(
        rename = "limitBreak",
        skip_serializing_if = "Option::is_none",
        default
    )]
    pub limit_break: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub awakened: Option<bool>,
    #[serde(rename = "createdAt")]
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageFeatures {
    #[serde(default)]
    pub hue: f64,
    #[serde(default)]
    pub saturation: f64,
    #[serde(default)]
    pub brightness: f64,
    #[serde(default)]
    pub color_variance: f64,
    #[serde(default)]
    pub edge_complexity: f64,
    #[serde(default)]
    pub warmth: f64,
    #[serde(default)]
    pub coolness: f64,
    #[serde(default)]
    pub pixel_hash: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AiWords {
    pub name: String,
    pub flavor: String,
    pub skill_names: [String; 2],
    pub trait_name: String,
}

/// ティア予算（原作 generate-card の正規化規則）。(base, min)。
pub fn tier_budget(tier: LllTier) -> (i64, i64) {
    match tier {
        LllTier::Normal => (300, 100),
        LllTier::Elite => (360, 260),
        LllTier::Legend => (420, 380),
    }
}

pub const STAT_TOTAL_CAP: i64 = 500;
pub const MAX_LEVEL: i64 = 10;
pub const MAX_LIMIT_BREAK: i64 = 5;
pub const COLLECTION_CAP: usize = 60;

pub fn duplicate_shards(tier: LllTier) -> i64 {
    match tier {
        LllTier::Normal => 5,
        LllTier::Elite => 15,
        LllTier::Legend => 40,
    }
}

pub fn dismantle_shards_base(tier: LllTier) -> i64 {
    match tier {
        LllTier::Normal => 4,
        LllTier::Elite => 12,
        LllTier::Legend => 35,
    }
}

/// レアリティ覚醒（昇格）のコスト。(shards, lumen)。
pub fn awaken_cost_table(tier: LllTier) -> Option<(i64, i64)> {
    match tier {
        LllTier::Normal => Some((40, 120)),
        LllTier::Elite => Some((100, 320)),
        LllTier::Legend => None,
    }
}

/* --- 決定的ハッシュ / 乱数 --- */

/// FNV-1a 32bit。文字列（UTF-16 コードユニット列）から決定的な数値を得る。
pub fn hash_string(s: &str) -> u32 {
    let mut hash: u32 = 0x811c9dc5;
    for unit in s.encode_utf16() {
        hash ^= unit as u32;
        hash = hash.wrapping_mul(0x01000193);
    }
    hash
}

/// 文字列シードから [0,1) の決定的な値を得る。
pub fn seeded01(seed_key: &str) -> f64 {
    hash_string(seed_key) as f64 / 4294967296.0
}

/// mulberry32。seed から決定的な乱数列を返す。
#[derive(Debug, Clone)]
pub struct Mulberry32 {
    pub state: u32,
}

impl Mulberry32 {
    pub fn new(seed: u32) -> Self {
        Self { state: seed }
    }
    pub fn next_f64(&mut self) -> f64 {
        self.state = self.state.wrapping_add(0x6d2b79f5);
        let mut t = self.state;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        ((t ^ (t >> 14)) as f64) / 4294967296.0
    }
}

pub fn clamp_f64(value: f64, min: f64, max: f64) -> f64 {
    value.max(min).min(max)
}

pub fn clamp_i64(value: i64, min: i64, max: i64) -> i64 {
    value.max(min).min(max)
}

/// JS の Math.round（.5 は +∞ 方向）。
pub fn js_round(value: f64) -> i64 {
    (value + 0.5).floor() as i64
}

fn pick_by_seed<T: Clone>(items: &[T], seed_key: &str) -> T {
    let index = ((seeded01(seed_key) * items.len() as f64).floor() as usize).min(items.len() - 1);
    items[index].clone()
}

/* --- 属性 --- */

/// 特徴量から属性を決める（仕様 §2.3）。
pub fn element_from_features(f: &ImageFeatures) -> LllElement {
    if f.saturation < 0.25 && f.brightness > 0.72 {
        return LllElement::Light;
    }
    if f.brightness < 0.28 {
        return LllElement::Dark;
    }
    let hue = ((f.hue % 360.0) + 360.0) % 360.0;
    if hue < 15.0 || hue >= 345.0 {
        return LllElement::Fire;
    }
    if hue < 70.0 {
        return LllElement::Earth;
    }
    if hue < 165.0 {
        return LllElement::Wind;
    }
    if hue < 260.0 {
        return LllElement::Water;
    }
    LllElement::Dark
}

/// 相性循環: 火→風→土→光→闇→水→火（矢印方向に有利）。
pub fn beats(atk: LllElement) -> LllElement {
    match atk {
        LllElement::Fire => LllElement::Wind,
        LllElement::Wind => LllElement::Earth,
        LllElement::Earth => LllElement::Light,
        LllElement::Light => LllElement::Dark,
        LllElement::Dark => LllElement::Water,
        LllElement::Water => LllElement::Fire,
    }
}

/// 属性倍率。有利 1.25 / 不利 0.8 / 中立 1。
pub fn affinity_multiplier(atk: LllElement, def: LllElement) -> f64 {
    if beats(atk) == def {
        1.25
    } else if beats(def) == atk {
        0.8
    } else {
        1.0
    }
}

/* --- ティア --- */

/// ティア決定（仕様 §2.1）。
pub fn tier_from_features(f: &ImageFeatures, image_sha: &str) -> LllTier {
    let roll = seeded01(&format!("{image_sha}:tier"));
    let score = roll + f.edge_complexity * 0.15 + f.color_variance * 0.1;
    if score >= 0.97 {
        LllTier::Legend
    } else if score >= 0.78 {
        LllTier::Elite
    } else {
        LllTier::Normal
    }
}

/* --- 技・特性の説明とプール --- */

pub fn skill_description(kind: LllSkillKind) -> &'static str {
    match kind {
        LllSkillKind::Damage => "敵1体にダメージを与える",
        LllSkillKind::Heal => "味方1体のHPを回復する",
        LllSkillKind::Shield => "味方1体にシールドを付与する",
        LllSkillKind::Burn => "敵1体にダメージを与え、やけどを付与する",
        LllSkillKind::Stun => "敵1体にダメージを与え、スタンを付与する",
        LllSkillKind::GuardBreak => "敵1体にダメージを与え、防御崩しを付与する",
        LllSkillKind::Overdrive => "自分の攻撃力を上げる",
        LllSkillKind::Drain => "敵1体にダメージを与え、与えたダメージの半分を回復する",
    }
}

pub fn trait_description(kind: LllTraitKind) -> &'static str {
    match kind {
        LllTraitKind::Regen => "自分のターン開始時にHPが少し回復する",
        LllTraitKind::Thorns => "受けたダメージの一部を相手に返す",
        LllTraitKind::Haste => "行動順が速くなる",
        LllTraitKind::Guard => "受けるダメージが軽減される",
        LllTraitKind::Focus => "与えるダメージが増える",
    }
}

pub const ALL_TRAIT_KINDS: [LllTraitKind; 5] = [
    LllTraitKind::Regen,
    LllTraitKind::Thorns,
    LllTraitKind::Haste,
    LllTraitKind::Guard,
    LllTraitKind::Focus,
];

pub const TUNABLE_SKILL2_KINDS: [LllSkillKind; 7] = [
    LllSkillKind::Burn,
    LllSkillKind::Stun,
    LllSkillKind::GuardBreak,
    LllSkillKind::Overdrive,
    LllSkillKind::Heal,
    LllSkillKind::Shield,
    LllSkillKind::Drain,
];

pub const TUNE_TRAIT_COST: (i64, i64) = (5, 25);
pub const TUNE_SKILL2_COST: (i64, i64) = (10, 40);

pub fn trait_default_name(kind: LllTraitKind) -> &'static str {
    match kind {
        LllTraitKind::Regen => "再生の脈動",
        LllTraitKind::Thorns => "茨の反撃",
        LllTraitKind::Haste => "疾風の心得",
        LllTraitKind::Guard => "鉄壁の構え",
        LllTraitKind::Focus => "集中の極意",
    }
}

pub fn skill2_kind_label(kind: LllSkillKind) -> &'static str {
    match kind {
        LllSkillKind::Damage => "強打",
        LllSkillKind::Heal => "回復",
        LllSkillKind::Shield => "防護シールド",
        LllSkillKind::Burn => "やけど付与",
        LllSkillKind::Stun => "スタン付与",
        LllSkillKind::GuardBreak => "防御崩し",
        LllSkillKind::Overdrive => "攻撃上昇",
        LllSkillKind::Drain => "HP吸収",
    }
}

pub struct SkillPools {
    pub first: &'static [LllSkillKind],
    pub second: &'static [LllSkillKind],
    pub traits: &'static [LllTraitKind],
}

pub fn skill_pools(element: LllElement) -> SkillPools {
    use LllSkillKind as S;
    use LllTraitKind as T;
    match element {
        LllElement::Fire => SkillPools {
            first: &[S::Damage, S::Damage, S::Drain],
            second: &[S::Burn, S::Overdrive, S::GuardBreak],
            traits: &[T::Thorns, T::Focus, T::Haste],
        },
        LllElement::Water => SkillPools {
            first: &[S::Damage, S::Drain, S::Damage],
            second: &[S::Heal, S::Shield, S::Drain],
            traits: &[T::Regen, T::Guard, T::Focus],
        },
        LllElement::Wind => SkillPools {
            first: &[S::Damage, S::Damage, S::Drain],
            second: &[S::Stun, S::Overdrive, S::GuardBreak],
            traits: &[T::Haste, T::Focus, T::Thorns],
        },
        LllElement::Earth => SkillPools {
            first: &[S::Damage, S::Damage],
            second: &[S::Shield, S::GuardBreak, S::Stun],
            traits: &[T::Guard, T::Thorns, T::Regen],
        },
        LllElement::Light => SkillPools {
            first: &[S::Damage, S::Damage, S::Drain],
            second: &[S::Heal, S::Overdrive, S::Shield],
            traits: &[T::Regen, T::Focus, T::Guard],
        },
        LllElement::Dark => SkillPools {
            first: &[S::Damage, S::Drain, S::Damage],
            second: &[S::Drain, S::Stun, S::GuardBreak],
            traits: &[T::Focus, T::Thorns, T::Haste],
        },
    }
}

pub fn element_skill_names(element: LllElement) -> &'static [&'static str] {
    match element {
        LllElement::Fire => &[
            "紅蓮斬",
            "灼熱の咆哮",
            "焔の舞",
            "火柱崩し",
            "煉獄の一撃",
            "燃ゆる牙",
        ],
        LllElement::Water => &[
            "蒼の奔流",
            "深海の抱擁",
            "潮騒の刃",
            "水鏡の守り",
            "大海の裁き",
            "雫の連弾",
        ],
        LllElement::Wind => &[
            "疾風裂き",
            "旋風の舞",
            "翠の疾走",
            "風読みの刃",
            "嵐の呼び声",
            "空裂き",
        ],
        LllElement::Earth => &[
            "大地の怒り",
            "岩盤砕き",
            "黄土の守り",
            "山鳴り",
            "堅陣の一撃",
            "地脈の牙",
        ],
        LllElement::Light => &[
            "暁光斬",
            "聖なる加護",
            "白日の裁き",
            "灯火の祈り",
            "閃光の連撃",
            "黎明の盾",
        ],
        LllElement::Dark => &[
            "影縫い",
            "深淵の囁き",
            "月蝕の刃",
            "闇の抱擁",
            "影喰らい",
            "夜霧の舞",
        ],
    }
}

pub fn make_skill(name: &str, kind: LllSkillKind, power: i64, cooldown: i64) -> LllSkill {
    LllSkill {
        name: name.to_string(),
        kind,
        power,
        cooldown,
        ap: 100,
        description: skill_description(kind).to_string(),
    }
}

pub fn make_trait(name: &str, kind: LllTraitKind) -> LllTrait {
    LllTrait {
        name: name.to_string(),
        kind,
        description: trait_description(kind).to_string(),
    }
}

/* --- AI 言葉の検証（仕様 §2.4） --- */

fn is_clean_word(value: Option<&Value>, max_length: usize) -> Option<String> {
    let s = value?.as_str()?;
    let trimmed = s.trim();
    let len = trimmed.encode_utf16().count();
    if len < 1 || len > max_length {
        return None;
    }
    for ch in s.chars() {
        let code = ch as u32;
        if code < 0x20 || code == 0x7f {
            return None;
        }
    }
    let lower = s.to_lowercase();
    if lower.contains("http://")
        || lower.contains("https://")
        || lower.contains("www.")
        || s.contains("://")
    {
        return None;
    }
    if s.chars().any(|c| "<>`#*_[]{}|\\".contains(c)) {
        return None;
    }
    Some(trimmed.to_string())
}

/// AI が供給する言葉だけを厳密に検証する。触れれば None。
pub fn validate_ai_words(raw: &Value) -> Option<AiWords> {
    let record = raw.as_object()?;
    let name = is_clean_word(record.get("name"), 24)?;
    let flavor = is_clean_word(record.get("flavor"), 120)?;
    let trait_name = is_clean_word(record.get("traitName"), 20)?;
    let skill_names = record.get("skillNames")?.as_array()?;
    if skill_names.len() != 2 {
        return None;
    }
    let s0 = is_clean_word(skill_names.first(), 20)?;
    let s1 = is_clean_word(skill_names.get(1), 20)?;
    Some(AiWords {
        name,
        flavor,
        skill_names: [s0, s1],
        trait_name,
    })
}

/* --- フォールバック言葉（決定的生成） --- */

fn name_parts(element: LllElement) -> (&'static [&'static str], &'static [&'static str]) {
    match element {
        LllElement::Fire => (
            &["紅蓮の", "灼熱の", "焔を纏う", "燃え盛る"],
            &["番人", "竜騎士", "精霊", "守護者"],
        ),
        LllElement::Water => (
            &["蒼穹の", "深海の", "星詠みの", "潮騒の"],
            &["守護者", "番人", "精霊", "詠み手"],
        ),
        LllElement::Wind => (
            &["疾風の", "翠の", "嵐を呼ぶ", "空を駆ける"],
            &["剣士", "精霊", "旅人", "守護者"],
        ),
        LllElement::Earth => (
            &["大地の", "岩盤の", "黄土の", "山脈の"],
            &["番人", "ゴーレム", "守護者", "巨人"],
        ),
        LllElement::Light => (
            &["暁光の", "白日の", "黎明の", "灯火の"],
            &["騎士", "守護者", "番人", "聖者"],
        ),
        LllElement::Dark => (
            &["深淵の", "月蝕の", "影を纏う", "夜霧の"],
            &["番人", "精霊", "守護者", "使者"],
        ),
    }
}

fn flavor_templates(element: LllElement) -> &'static [&'static str] {
    match element {
        LllElement::Fire => &[
            "燃え上がる想いを刃に宿した番人。",
            "静かな炎ほど熱いと知る守護者。",
            "夕映えの色をたたえた戦士。",
        ],
        LllElement::Water => &[
            "静かな青をたたえた守護者。",
            "深い水底の星明かりを映す存在。",
            "穏やかな流れと確かな意志を持つ番人。",
        ],
        LllElement::Wind => &[
            "風の行方を読む自由な魂。",
            "緑のざわめきと共に現れる旅人。",
            "嵐の前触れを告げる守護者。",
        ],
        LllElement::Earth => &[
            "揺るがぬ大地の意志を宿す番人。",
            "長い年月を見守ってきた守護者。",
            "陽だまりの土の匂いをまとう巨人。",
        ],
        LllElement::Light => &[
            "夜明けの光を背に立つ騎士。",
            "澄んだ光に選ばれた守護者。",
            "迷う者を照らす灯火の番人。",
        ],
        LllElement::Dark => &[
            "夜の静けさに溶け込む使者。",
            "影の中でこそ目覚める守護者。",
            "月明かりだけを道しるべとする番人。",
        ],
    }
}

pub fn trait_names_for(element: LllElement) -> &'static [&'static str] {
    match element {
        LllElement::Fire => &["反撃の炎", "燃ゆる心", "焔の加護"],
        LllElement::Water => &["潮の加護", "再生の雫", "深海の守り"],
        LllElement::Wind => &["風の加護", "疾風の心得", "空の祝福"],
        LllElement::Earth => &["大地の守り", "岩の加護", "揺るがぬ心"],
        LllElement::Light => &["光の加護", "暁の祈り", "守護の心得"],
        LllElement::Dark => &["影の加護", "深淵の眼", "夜の祝福"],
    }
}

/// AI が使えないときの決定的な言葉生成。
pub fn fallback_words(f: &ImageFeatures, image_sha: &str) -> AiWords {
    let element = element_from_features(f);
    let (prefixes, cores) = name_parts(element);
    let name = format!(
        "{}{}",
        pick_by_seed(prefixes, &format!("{image_sha}:fb-prefix")),
        pick_by_seed(cores, &format!("{image_sha}:fb-core"))
    );
    let flavor =
        pick_by_seed(flavor_templates(element), &format!("{image_sha}:fb-flavor")).to_string();
    let skill_pool = element_skill_names(element);
    let first_index =
        (seeded01(&format!("{image_sha}:fb-skill")) * skill_pool.len() as f64).floor() as usize;
    let second_index = (first_index
        + 1
        + (seeded01(&format!("{image_sha}:fb-skill2")) * (skill_pool.len() - 1) as f64).floor()
            as usize)
        % skill_pool.len();
    let trait_name =
        pick_by_seed(trait_names_for(element), &format!("{image_sha}:fb-trait")).to_string();
    AiWords {
        name,
        flavor,
        skill_names: [
            skill_pool[first_index].to_string(),
            skill_pool[second_index].to_string(),
        ],
        trait_name,
    }
}

/* --- ステータス配分 --- */

/// total を比率で配分する。各値最低20、端数は HP へ（仕様 §2.2）。
pub fn distribute_stats(total: i64, weights: (f64, f64, f64, f64)) -> LllStats {
    // weights は (hp, atk, def, spd) の順。
    let w = [weights.0, weights.1, weights.2, weights.3];
    let weight_sum: f64 = w.iter().sum();
    let remaining = (total - 20 * 4).max(0);
    let mut stats = [20i64; 4];
    let mut allocated = 20 * 4;
    for i in 0..4 {
        let share = (remaining as f64 * w[i] / weight_sum).floor() as i64;
        stats[i] += share;
        allocated += share;
    }
    stats[0] += total - allocated;
    LllStats {
        hp: stats[0],
        atk: stats[1],
        def: stats[2],
        spd: stats[3],
    }
}

/* --- 鑑定（決定的カード生成） --- */

/// 特徴量 + 画像 SHA + 言葉からカードを決定的に生成する（仕様 §2）。
pub fn appraise_deterministic(
    f: &ImageFeatures,
    image_sha: &str,
    words: &AiWords,
    now: i64,
) -> LllCard {
    let element = element_from_features(f);
    let tier = tier_from_features(f, image_sha);
    let (base, min) = tier_budget(tier);
    let raw_total = base + js_round((seeded01(&format!("{image_sha}:total")) - 0.5) * 120.0);
    let total = clamp_i64(raw_total, min, STAT_TOTAL_CAP);
    let stats = distribute_stats(
        total,
        (
            0.9 + f.brightness * 0.3,
            0.6 + f.saturation * 0.8 + f.warmth * 0.4,
            0.6 + f.coolness * 0.8 + (1.0 - f.color_variance) * 0.4,
            0.5 + f.edge_complexity * 1.0,
        ),
    );
    let pools = skill_pools(element);
    let skill1_kind = pick_by_seed(pools.first, &format!("{image_sha}:skill1"));
    let skill2_kind = pick_by_seed(pools.second, &format!("{image_sha}:skill2"));
    let skill1 = make_skill(
        &words.skill_names[0],
        skill1_kind,
        55,
        (seeded01(&format!("{image_sha}:cd1")) * 2.0).floor() as i64,
    );
    let skill2 = make_skill(
        &words.skill_names[1],
        skill2_kind,
        85,
        2 + (seeded01(&format!("{image_sha}:cd2")) * 2.0).floor() as i64,
    );
    let trait_kind = pick_by_seed(pools.traits, &format!("{image_sha}:trait"));
    LllCard {
        id: format!("card_{}", &image_sha[..image_sha.len().min(16)]),
        name: words.name.clone(),
        flavor: words.flavor.clone(),
        element,
        tier,
        kind: "action".to_string(),
        stats,
        skills: vec![skill1, skill2],
        trait_: make_trait(&words.trait_name, trait_kind),
        image_data_url: None,
        glyph: None,
        image_hash: Some(image_sha.to_string()),
        level: 1,
        limit_break: None,
        awakened: None,
        created_at: now,
    }
}

/* --- 強化（仕様 §5） --- */

/// 枠進化の段階。Lv5 で 1、Lv10 で 2。
pub fn evolution_stage(level: i64) -> i64 {
    if level >= 10 {
        2
    } else if level >= 5 {
        1
    } else {
        0
    }
}

const EVOLUTION_MULTIPLIER: [f64; 3] = [1.0, 1.1, 1.21];

/// レベル倍率 → 進化倍率 → 限界突破倍率の順で適用した実効ステータス。
pub fn effective_stats(card: &LllCard) -> LllStats {
    let level_scale = 1.0 + 0.08 * (clamp_i64(card.level, 1, MAX_LEVEL) - 1) as f64;
    let evolution = EVOLUTION_MULTIPLIER[evolution_stage(card.level) as usize];
    let lb = clamp_i64(card.limit_break.unwrap_or(0), 0, MAX_LIMIT_BREAK);
    let lb_scale = 1.0 + 0.05 * lb as f64;
    let apply = |value: i64| -> i64 {
        let base = js_round(js_round(value as f64 * level_scale) as f64 * evolution);
        if lb > 0 {
            js_round(base as f64 * lb_scale)
        } else {
            base
        }
    };
    LllStats {
        hp: apply(card.stats.hp),
        atk: apply(card.stats.atk),
        def: apply(card.stats.def),
        spd: apply(card.stats.spd),
    }
}

/// 現在Lvから次Lvへ上げるコスト（欠片）。
pub fn level_up_cost(level: i64) -> i64 {
    8 * level
}

/// 現在凸数から次の限界突破へ上げるコスト（欠片）。
pub fn limit_break_cost(limit_break: i64) -> i64 {
    12 * (clamp_i64(limit_break, 0, MAX_LIMIT_BREAK) + 1)
}

/// 次のレアリティティア。legend なら None。
pub fn next_tier(tier: LllTier) -> Option<LllTier> {
    match tier {
        LllTier::Normal => Some(LllTier::Elite),
        LllTier::Elite => Some(LllTier::Legend),
        LllTier::Legend => None,
    }
}

/// レアリティ覚醒コスト。legend なら None。
pub fn awaken_cost(tier: LllTier) -> Option<(i64, i64)> {
    awaken_cost_table(tier)
}

/// 分解時に得られる欠片（レベルや凸の一部も還元）。
pub fn dismantle_shards(card: &LllCard) -> i64 {
    let base = dismantle_shards_base(card.tier);
    let lv_bonus = ((card.level - 1).max(0)) * 3;
    let lb_bonus = (card.limit_break.unwrap_or(0).max(0)) * 6;
    base + lv_bonus + lb_bonus
}

/// カードの総合戦闘力（表示用スコア）。
pub fn card_power_score(card: &LllCard) -> i64 {
    let s = effective_stats(card);
    let tier_bonus = match card.tier {
        LllTier::Legend => 1.15,
        LllTier::Elite => 1.07,
        LllTier::Normal => 1.0,
    };
    js_round(
        (s.hp as f64 * 0.8 + s.atk as f64 * 1.4 + s.def as f64 * 1.1 + s.spd as f64 * 1.1)
            * tier_bonus,
    )
}

/// UI用のダメージ予測（バトル式の 0.8〜1.2 乱数幅）。
#[allow(clippy::too_many_arguments)]
pub fn predict_damage_range(
    atk: f64,
    atk_element: LllElement,
    atk_trait: Option<LllTraitKind>,
    overdrive: bool,
    buff_mult: Option<f64>,
    def: f64,
    def_element: LllElement,
    def_trait: Option<LllTraitKind>,
    defending: bool,
    guard_break: bool,
    power: f64,
) -> (i64, i64, f64) {
    let mut atk = atk;
    if atk_trait == Some(LllTraitKind::Focus) {
        atk *= 1.1;
    }
    if overdrive {
        atk *= 1.3;
    }
    if let Some(m) = buff_mult {
        if m > 0.0 {
            atk *= m;
        }
    }
    let def = def * if guard_break { 0.6 } else { 1.0 };
    let affinity = affinity_multiplier(atk_element, def_element);
    let base = power
        * (atk / (atk + def).max(1.0))
        * affinity
        * if defending { 0.5 } else { 1.0 }
        * if def_trait == Some(LllTraitKind::Guard) {
            0.9
        } else {
            1.0
        };
    (
        ((base * 0.8).floor() as i64).max(1),
        ((base * 1.2).floor() as i64).max(1),
        affinity,
    )
}

/* --- スターター（仕様 §1。初回付与の3枚、紋章グラフィック） --- */

#[allow(clippy::too_many_arguments)]
fn starter_card(
    id: &str,
    name: &str,
    flavor: &str,
    element: LllElement,
    glyph: &str,
    stats: LllStats,
    skills: Vec<LllSkill>,
    trait_: LllTrait,
) -> LllCard {
    LllCard {
        id: id.to_string(),
        name: name.to_string(),
        flavor: flavor.to_string(),
        element,
        tier: LllTier::Normal,
        kind: "action".to_string(),
        stats,
        skills,
        trait_,
        image_data_url: None,
        glyph: Some(glyph.to_string()),
        image_hash: None,
        level: 1,
        limit_break: None,
        awakened: None,
        created_at: 0,
    }
}

pub fn starter_cards() -> Vec<LllCard> {
    vec![
        starter_card(
            "starter_knight",
            "暁光の騎士",
            "夜明けの光を背に立つ騎士。",
            LllElement::Light,
            "⚔",
            LllStats {
                hp: 110,
                atk: 70,
                def: 70,
                spd: 50,
            },
            vec![
                make_skill("暁光斬", LllSkillKind::Damage, 55, 0),
                make_skill("聖なる加護", LllSkillKind::Shield, 85, 2),
            ],
            make_trait("守護の心得", LllTraitKind::Guard),
        ),
        starter_card(
            "starter_guardian",
            "星詠みの守護者",
            "星の巡りを読み、仲間を守る守護者。",
            LllElement::Water,
            "星",
            LllStats {
                hp: 120,
                atk: 55,
                def: 75,
                spd: 50,
            },
            vec![
                make_skill("蒼の奔流", LllSkillKind::Damage, 55, 1),
                make_skill("癒しの星詠み", LllSkillKind::Heal, 85, 2),
            ],
            make_trait("再生の雫", LllTraitKind::Regen),
        ),
        starter_card(
            "starter_warden",
            "紅蓮の番人",
            "燃え上がる想いを刃に宿した番人。",
            LllElement::Fire,
            "炎",
            LllStats {
                hp: 100,
                atk: 80,
                def: 55,
                spd: 65,
            },
            vec![
                make_skill("紅蓮斬", LllSkillKind::Damage, 55, 0),
                make_skill("灼熱の咆哮", LllSkillKind::Burn, 85, 2),
            ],
            make_trait("反撃の炎", LllTraitKind::Thorns),
        ),
    ]
}

/* --- ラダー（仕様 §4.1） --- */

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LadderTier {
    pub index: i64,
    pub name: &'static str,
    pub enemy_level: i64,
    pub win_shards: i64,
    pub win_lumen: i64,
    pub lose_shards: i64,
    pub first_clear_bonus: bool,
}

pub const LADDER_TIERS: &[LadderTier] = &[
    LadderTier {
        index: 0,
        name: "試し切り",
        enemy_level: 1,
        win_shards: 10,
        win_lumen: 30,
        lose_shards: 2,
        first_clear_bonus: true,
    },
    LadderTier {
        index: 1,
        name: "ブロンズ",
        enemy_level: 2,
        win_shards: 14,
        win_lumen: 45,
        lose_shards: 3,
        first_clear_bonus: true,
    },
    LadderTier {
        index: 2,
        name: "シルバー",
        enemy_level: 4,
        win_shards: 20,
        win_lumen: 65,
        lose_shards: 4,
        first_clear_bonus: true,
    },
    LadderTier {
        index: 3,
        name: "ゴールド",
        enemy_level: 6,
        win_shards: 28,
        win_lumen: 90,
        lose_shards: 5,
        first_clear_bonus: true,
    },
    LadderTier {
        index: 4,
        name: "プラチナ",
        enemy_level: 8,
        win_shards: 38,
        win_lumen: 120,
        lose_shards: 6,
        first_clear_bonus: true,
    },
    LadderTier {
        index: 5,
        name: "ダイヤ",
        enemy_level: 10,
        win_shards: 50,
        win_lumen: 160,
        lose_shards: 8,
        first_clear_bonus: true,
    },
    LadderTier {
        index: 6,
        name: "マスター",
        enemy_level: 10,
        win_shards: 65,
        win_lumen: 210,
        lose_shards: 10,
        first_clear_bonus: true,
    },
    LadderTier {
        index: 7,
        name: "レジェンド",
        enemy_level: 10,
        win_shards: 85,
        win_lumen: 280,
        lose_shards: 12,
        first_clear_bonus: true,
    },
];

const LADDER_TEMPLATES: &[([&str; 3], [LllElement; 3])] = &[
    (
        ["紅蓮の番人", "訓練用ゴーレム", "見習い剣士"],
        [LllElement::Fire, LllElement::Earth, LllElement::Wind],
    ),
    (
        ["ブロンズゴーレム", "銅の槍兵", "大地の番人"],
        [LllElement::Earth, LllElement::Wind, LllElement::Water],
    ),
    (
        ["シルバーナイト", "銀の射手", "月光の守護者"],
        [LllElement::Water, LllElement::Light, LllElement::Earth],
    ),
    (
        ["ゴールドタイタン", "金の魔導士", "太陽の番人"],
        [LllElement::Light, LllElement::Fire, LllElement::Dark],
    ),
    (
        ["プラチナセンチネル", "白金の騎士", "星屑の守護者"],
        [LllElement::Dark, LllElement::Water, LllElement::Wind],
    ),
    (
        ["ダイヤモンドゴーレム", "蒼玉の魔導士", "結晶の番人"],
        [LllElement::Earth, LllElement::Light, LllElement::Fire],
    ),
    (
        ["マスターブレイド", "達人の守護者", "深淵の騎士"],
        [LllElement::Fire, LllElement::Dark, LllElement::Light],
    ),
    (
        ["レジェンドドラゴン", "伝説の勇者", "世界樹の守護者"],
        [LllElement::Light, LllElement::Dark, LllElement::Fire],
    ),
];

pub fn element_glyph(element: LllElement) -> &'static str {
    match element {
        LllElement::Fire => "火",
        LllElement::Water => "水",
        LllElement::Wind => "風",
        LllElement::Earth => "土",
        LllElement::Light => "光",
        LllElement::Dark => "闇",
    }
}

/// ラダー敵デッキ。ティアごとに決定的な3枚（純粋関数: 時刻・乱数なし）。
pub fn ladder_deck(tier_index: i64) -> Vec<LllCard> {
    let index = clamp_i64(tier_index, 0, LADDER_TIERS.len() as i64 - 1);
    let tier = &LADDER_TIERS[index as usize];
    let template = &LADDER_TEMPLATES[index as usize];
    let card_tier = if index >= 7 {
        LllTier::Legend
    } else if index >= 6 {
        LllTier::Elite
    } else {
        LllTier::Normal
    };
    let base_total = (280 + index * 45).min(STAT_TOTAL_CAP);
    let weight_sets = [
        (1.2, 0.8, 1.0, 0.7),
        (0.9, 1.25, 0.8, 0.9),
        (0.95, 1.0, 0.85, 1.25),
    ];
    // weight_sets は (hp, atk, def, spd) 順に直す
    let weight_sets = [
        (
            weight_sets[0].0,
            weight_sets[0].1,
            weight_sets[0].2,
            weight_sets[0].3,
        ),
        (
            weight_sets[1].0,
            weight_sets[1].1,
            weight_sets[1].2,
            weight_sets[1].3,
        ),
        (
            weight_sets[2].0,
            weight_sets[2].1,
            weight_sets[2].2,
            weight_sets[2].3,
        ),
    ];
    template
        .0
        .iter()
        .enumerate()
        .map(|(slot, name)| {
            let element = template.1[slot];
            let total = clamp_i64(base_total + (slot as i64 - 1) * 10, 100, STAT_TOTAL_CAP);
            let stats = distribute_stats(total, weight_sets[slot]);
            let seed_key = format!("ladder:{index}:{slot}");
            let pools = skill_pools(element);
            let skill_names = element_skill_names(element);
            let skills = vec![
                make_skill(
                    pick_by_seed(skill_names, &format!("{seed_key}:s1")),
                    pick_by_seed(pools.first, &format!("{seed_key}:k1")),
                    55,
                    (slot % 2) as i64,
                ),
                make_skill(
                    pick_by_seed(skill_names, &format!("{seed_key}:s2")),
                    pick_by_seed(pools.second, &format!("{seed_key}:k2")),
                    85,
                    2 + (slot % 2) as i64,
                ),
            ];
            LllCard {
                id: format!("ladder_{index}_{slot}"),
                name: name.to_string(),
                flavor: format!("{}に立ちはだかる対戦相手。", tier.name),
                element,
                tier: card_tier,
                kind: "action".to_string(),
                stats,
                skills,
                trait_: make_trait(
                    pick_by_seed(trait_names_for(element), &format!("{seed_key}:t")),
                    pick_by_seed(pools.traits, &format!("{seed_key}:tk")),
                ),
                image_data_url: None,
                glyph: Some(element_glyph(element).to_string()),
                image_hash: None,
                level: tier.enemy_level,
                limit_break: None,
                awakened: None,
                created_at: 0,
            }
        })
        .collect()
}

/* --- 深淵の試練（エンドコンテンツ連戦） --- */

const ABYSS_ELEMENTS: [LllElement; 6] = [
    LllElement::Fire,
    LllElement::Water,
    LllElement::Wind,
    LllElement::Earth,
    LllElement::Light,
    LllElement::Dark,
];
const ABYSS_PREFIXES: &[&str] = &[
    "深淵の",
    "虚無の",
    "星骸の",
    "黄昏の",
    "永久の",
    "禁忌の",
    "蒼穹の",
    "煉獄の",
];
const ABYSS_TITLES: &[&str] = &[
    "監視者",
    "守護龍",
    "剣聖",
    "魔導卿",
    "使徒",
    "星詠み",
    "影騎士",
    "覇者",
];

/// 深淵の試練（階層 1..N）の敵3体デッキ。5階層ごとにボス階。
pub fn abyss_enemy_deck(floor: i64) -> Vec<LllCard> {
    let f = floor.max(1);
    let is_boss = f % 5 == 0;
    let card_tier = if is_boss || f >= 12 {
        LllTier::Legend
    } else if f >= 5 {
        LllTier::Elite
    } else {
        LllTier::Normal
    };
    let base_total = (300 + f * 18 + if is_boss { 40 } else { 0 }).min(STAT_TOTAL_CAP);
    let level = clamp_i64(
        (2 + (f as f64 * 0.7).floor() as i64).min(MAX_LEVEL),
        1,
        MAX_LEVEL,
    );
    let limit_break = clamp_i64(((f - 8).max(0)) / 3, 0, MAX_LIMIT_BREAK);
    let weight_sets = [
        (1.25, 0.85, 1.05, 0.75),
        (0.95, 1.3, 0.8, 0.95),
        (0.9, 1.05, 0.85, 1.3),
    ];
    (0..3)
        .map(|slot| {
            let seed_key = format!("abyss:{f}:{slot}");
            let element = ABYSS_ELEMENTS[(seeded01(&format!("{seed_key}:el"))
                * ABYSS_ELEMENTS.len() as f64)
                .floor() as usize];
            let prefix = pick_by_seed(ABYSS_PREFIXES, &format!("{seed_key}:pre"));
            let title = if is_boss && slot == 1 {
                "深淵魔王"
            } else {
                pick_by_seed(ABYSS_TITLES, &format!("{seed_key}:tit"))
            };
            let total = clamp_i64(
                base_total + if slot == 1 && is_boss { 30 } else { 0 },
                100,
                STAT_TOTAL_CAP,
            );
            let stats = distribute_stats(total, weight_sets[slot]);
            let pools = skill_pools(element);
            let skill_names = element_skill_names(element);
            LllCard {
                id: format!("abyss_{f}_{slot}"),
                name: format!("{prefix}{title}"),
                flavor: if is_boss {
                    format!("深淵第{f}階層を統べる守護主。")
                } else {
                    format!("深淵第{f}階層に潜む影。")
                },
                element,
                tier: card_tier,
                kind: "action".to_string(),
                stats,
                skills: vec![
                    make_skill(
                        pick_by_seed(skill_names, &format!("{seed_key}:s1")),
                        pick_by_seed(pools.first, &format!("{seed_key}:k1")),
                        55,
                        (slot % 2) as i64,
                    ),
                    make_skill(
                        pick_by_seed(skill_names, &format!("{seed_key}:s2")),
                        pick_by_seed(pools.second, &format!("{seed_key}:k2")),
                        85,
                        2,
                    ),
                ],
                trait_: make_trait(
                    pick_by_seed(trait_names_for(element), &format!("{seed_key}:t")),
                    pick_by_seed(pools.traits, &format!("{seed_key}:tk")),
                ),
                image_data_url: None,
                glyph: Some(element_glyph(element).to_string()),
                image_hash: None,
                level,
                limit_break: Some(limit_break),
                awakened: None,
                created_at: 0,
            }
        })
        .collect()
}

/// 深淵の試練クリア時の報酬。(shards, lumen, tickets)
pub fn abyss_rewards(floor: i64) -> (i64, i64, i64) {
    let f = floor.max(1);
    let is_boss = f % 5 == 0;
    (
        12 + f * 4 + if is_boss { 25 } else { 0 },
        35 + f * 12 + if is_boss { 80 } else { 0 },
        if is_boss { 1 } else { 0 },
    )
}

/* --- 模擬 PvP ゴーストライバル（規定ライバル） --- */

#[derive(Debug, Clone, PartialEq)]
pub struct RivalGhostPreset {
    pub id: &'static str,
    pub player_name: &'static str,
    pub title: &'static str,
    pub rating: i64,
    pub tactic_deck_id: &'static str,
    pub cards: Vec<LllCard>,
}

pub fn rival_ghost_presets() -> Vec<RivalGhostPreset> {
    let mut iris = ladder_deck(2);
    for (i, c) in iris.iter_mut().enumerate() {
        c.id = format!("ghost_iris_{i}");
        c.level = 5;
        c.limit_break = Some(1);
    }
    let mut ren = ladder_deck(4);
    for (i, c) in ren.iter_mut().enumerate() {
        c.id = format!("ghost_ren_{i}");
        c.level = 7;
        c.limit_break = Some(2);
        c.tier = LllTier::Elite;
    }
    let mut kuro = ladder_deck(7);
    for (i, c) in kuro.iter_mut().enumerate() {
        c.id = format!("ghost_kuro_{i}");
        c.level = 10;
        c.limit_break = Some(3);
        c.tier = LllTier::Legend;
    }
    vec![
        RivalGhostPreset {
            id: "ghost_iris",
            player_name: "イリス",
            title: "蒼穹の鑑定士",
            rating: 1120,
            tactic_deck_id: "chain",
            cards: iris,
        },
        RivalGhostPreset {
            id: "ghost_ren",
            player_name: "レン",
            title: "残響の構築者",
            rating: 1340,
            tactic_deck_id: "echo",
            cards: ren,
        },
        RivalGhostPreset {
            id: "ghost_kuro",
            player_name: "クロウ",
            title: "深淵の戦術家",
            rating: 1580,
            tactic_deck_id: "pursuit",
            cards: kuro,
        },
    ]
}

/* --- ログインボーナス / ミッション / 実績（ソシャゲ循環） --- */

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct RewardBundle {
    pub shards: i64,
    pub lumen: i64,
    pub tickets: i64,
}

pub const LOGIN_BONUS_REWARDS: &[RewardBundle] = &[
    RewardBundle {
        shards: 15,
        lumen: 50,
        tickets: 1,
    },
    RewardBundle {
        shards: 20,
        lumen: 60,
        tickets: 0,
    },
    RewardBundle {
        shards: 25,
        lumen: 80,
        tickets: 1,
    },
    RewardBundle {
        shards: 30,
        lumen: 100,
        tickets: 0,
    },
    RewardBundle {
        shards: 40,
        lumen: 120,
        tickets: 1,
    },
    RewardBundle {
        shards: 50,
        lumen: 150,
        tickets: 0,
    },
    RewardBundle {
        shards: 80,
        lumen: 250,
        tickets: 2,
    },
];

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DailyMissionDef {
    pub id: &'static str,
    pub title: &'static str,
    pub metric: &'static str,
    pub target: i64,
    pub reward: RewardBundle,
}

pub const DAILY_MISSIONS: &[DailyMissionDef] = &[
    DailyMissionDef {
        id: "daily_scout_1",
        title: "画像を1回スカウトする",
        metric: "scout",
        target: 1,
        reward: RewardBundle {
            shards: 12,
            lumen: 40,
            tickets: 0,
        },
    },
    DailyMissionDef {
        id: "daily_win_2",
        title: "バトルで2回勝利する",
        metric: "wins",
        target: 2,
        reward: RewardBundle {
            shards: 20,
            lumen: 70,
            tickets: 1,
        },
    },
    DailyMissionDef {
        id: "daily_tactic_5",
        title: "戦術カードを累計5枚使う",
        metric: "tactics",
        target: 5,
        reward: RewardBundle {
            shards: 15,
            lumen: 50,
            tickets: 0,
        },
    },
    DailyMissionDef {
        id: "daily_weak_3",
        title: "属性弱点を3回突く",
        metric: "weakHits",
        target: 3,
        reward: RewardBundle {
            shards: 18,
            lumen: 60,
            tickets: 0,
        },
    },
];

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AchievementDef {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub reward: RewardBundle,
}

pub const ACHIEVEMENTS: &[AchievementDef] = &[
    AchievementDef {
        id: "ach_cards_5",
        title: "鑑定の見習い",
        description: "カードを5枚以上所持する",
        reward: RewardBundle {
            shards: 20,
            lumen: 60,
            tickets: 1,
        },
    },
    AchievementDef {
        id: "ach_cards_12",
        title: "記憶の収集家",
        description: "カードを12枚以上所持する",
        reward: RewardBundle {
            shards: 45,
            lumen: 140,
            tickets: 2,
        },
    },
    AchievementDef {
        id: "ach_wins_5",
        title: "アリーナの挑戦者",
        description: "通算5勝を達成する",
        reward: RewardBundle {
            shards: 30,
            lumen: 90,
            tickets: 1,
        },
    },
    AchievementDef {
        id: "ach_legend_1",
        title: "黄金の切り札",
        description: "レジェンドカードを所持または覚醒させる",
        reward: RewardBundle {
            shards: 50,
            lumen: 160,
            tickets: 2,
        },
    },
    AchievementDef {
        id: "ach_lv10_1",
        title: "極致の一枚",
        description: "カードをLv10まで強化する",
        reward: RewardBundle {
            shards: 60,
            lumen: 180,
            tickets: 1,
        },
    },
    AchievementDef {
        id: "ach_abyss_5",
        title: "深淵踏破者",
        description: "深淵の試練 第5階層をクリアする",
        reward: RewardBundle {
            shards: 75,
            lumen: 240,
            tickets: 2,
        },
    },
    AchievementDef {
        id: "ach_relic_1",
        title: "遺物の鍛冶師",
        description: "遺物を1つ鍛造する",
        reward: RewardBundle {
            shards: 25,
            lumen: 80,
            tickets: 1,
        },
    },
    AchievementDef {
        id: "ach_wins_10",
        title: "歴戦の調律者",
        description: "通算10勝を達成する",
        reward: RewardBundle {
            shards: 55,
            lumen: 180,
            tickets: 2,
        },
    },
];

/* --- 属性共鳴（編成ボーナス） --- */

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PartyResonanceId {
    Mono,
    Dual,
    Eclipse,
    Triad,
    Harmony,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartyResonance {
    pub id: PartyResonanceId,
    pub name: String,
    pub short_label: String,
    pub description: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub element: Option<LllElement>,
    pub atk_mult: f64,
    pub def_mult: f64,
    pub spd_mult: f64,
    pub heal_shield_mult: f64,
    pub weak_bonus_mult: f64,
    pub start_burst: i64,
}

fn resonance_base(id: PartyResonanceId) -> PartyResonance {
    let (name, short_label, description, atk, def, spd, hs, weak, burst) = match id {
        PartyResonanceId::Mono => (
            "単色極致",
            "同属性×3",
            "ATK +16% / 共鳴バースト初期値 +25%",
            1.16,
            1.0,
            1.0,
            1.0,
            1.0,
            25,
        ),
        PartyResonanceId::Eclipse => (
            "光闇交錯",
            "光＋闇を含む",
            "ATK +8% / 弱点ダメージさらに +12%",
            1.08,
            1.0,
            1.0,
            1.0,
            1.12,
            10,
        ),
        PartyResonanceId::Dual => (
            "双星共鳴",
            "同属性×2",
            "ATK +9% / SPD +6%",
            1.09,
            1.0,
            1.06,
            1.0,
            1.0,
            10,
        ),
        PartyResonanceId::Triad => (
            "四元循環",
            "火・水・風・土から3種",
            "SPD +10% / 弱点ダメージさらに +10%",
            1.0,
            1.0,
            1.1,
            1.0,
            1.1,
            10,
        ),
        PartyResonanceId::Harmony => (
            "三界調和",
            "異なる3属性",
            "ATK +6% / DEF +6% / 回復・シールド +10%",
            1.06,
            1.06,
            1.0,
            1.1,
            1.0,
            0,
        ),
    };
    PartyResonance {
        id,
        name: name.to_string(),
        short_label: short_label.to_string(),
        description: description.to_string(),
        element: None,
        atk_mult: atk,
        def_mult: def,
        spd_mult: spd,
        heal_shield_mult: hs,
        weak_bonus_mult: weak,
        start_burst: burst,
    }
}

fn element_jp(element: LllElement) -> &'static str {
    match element {
        LllElement::Fire => "火",
        LllElement::Water => "水",
        LllElement::Wind => "風",
        LllElement::Earth => "土",
        LllElement::Light => "光",
        LllElement::Dark => "闇",
    }
}

/// 3枚（または任意枚数）の編成から発動する属性共鳴を判定する。
pub fn evaluate_party_resonance(elements: &[LllElement]) -> PartyResonance {
    // 元本は Map の挿入順（= 最初に現れた属性順）で走査する。
    let mut counts: Vec<(LllElement, i64)> = Vec::new();
    for el in elements {
        if let Some(entry) = counts.iter_mut().find(|(e, _)| e == el) {
            entry.1 += 1;
        } else {
            counts.push((*el, 1));
        }
    }
    let count_of = |el: LllElement| {
        counts
            .iter()
            .find(|(e, _)| *e == el)
            .map(|(_, c)| *c)
            .unwrap_or(0)
    };
    for (el, cnt) in &counts {
        if *cnt >= 3 {
            let mut base = resonance_base(PartyResonanceId::Mono);
            base.name = format!("{}・{}", element_jp(*el), base.name);
            base.element = Some(*el);
            return base;
        }
    }
    if count_of(LllElement::Light) >= 1 && count_of(LllElement::Dark) >= 1 {
        return resonance_base(PartyResonanceId::Eclipse);
    }
    for (el, cnt) in &counts {
        if *cnt >= 2 {
            let mut base = resonance_base(PartyResonanceId::Dual);
            base.name = format!("{}・{}", element_jp(*el), base.name);
            base.element = Some(*el);
            return base;
        }
    }
    let unique_core = counts
        .iter()
        .filter(|(el, _)| {
            matches!(
                el,
                LllElement::Fire | LllElement::Water | LllElement::Wind | LllElement::Earth
            )
        })
        .count();
    if unique_core >= 3 {
        return resonance_base(PartyResonanceId::Triad);
    }
    resonance_base(PartyResonanceId::Harmony)
}

/* --- フィールド地脈（アリーナギミック） --- */

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BattleFieldId {
    Neutral,
    Inferno,
    MirrorLake,
    GaleCorridor,
    Monolith,
    EclipseSanctum,
    AbyssMiasma,
}

impl BattleFieldId {
    pub fn as_str(&self) -> &'static str {
        match self {
            BattleFieldId::Neutral => "neutral",
            BattleFieldId::Inferno => "inferno",
            BattleFieldId::MirrorLake => "mirror_lake",
            BattleFieldId::GaleCorridor => "gale_corridor",
            BattleFieldId::Monolith => "monolith",
            BattleFieldId::EclipseSanctum => "eclipse_sanctum",
            BattleFieldId::AbyssMiasma => "abyss_miasma",
        }
    }
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "neutral" => Some(BattleFieldId::Neutral),
            "inferno" => Some(BattleFieldId::Inferno),
            "mirror_lake" => Some(BattleFieldId::MirrorLake),
            "gale_corridor" => Some(BattleFieldId::GaleCorridor),
            "monolith" => Some(BattleFieldId::Monolith),
            "eclipse_sanctum" => Some(BattleFieldId::EclipseSanctum),
            "abyss_miasma" => Some(BattleFieldId::AbyssMiasma),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BattleFieldDef {
    pub id: BattleFieldId,
    pub name: &'static str,
    pub short_tag: &'static str,
    pub description: &'static str,
    pub accent_hex: &'static str,
    pub arena_tint_hex: &'static str,
    pub heal_shield_mult: Option<f64>,
    pub burn_damage_mult: Option<f64>,
    pub weak_bonus_mult: Option<f64>,
    pub guard_mult: Option<f64>,
    pub round_erosion_pct: Option<f64>,
}

impl BattleFieldDef {
    pub fn element_boost(&self, element: LllElement) -> f64 {
        match (self.id, element) {
            (BattleFieldId::Inferno, LllElement::Fire) => 1.15,
            (BattleFieldId::MirrorLake, LllElement::Water) => 1.15,
            (BattleFieldId::GaleCorridor, LllElement::Wind) => 1.15,
            (BattleFieldId::Monolith, LllElement::Earth) => 1.15,
            (BattleFieldId::EclipseSanctum, LllElement::Light) => 1.15,
            (BattleFieldId::EclipseSanctum, LllElement::Dark) => 1.15,
            _ => 1.0,
        }
    }
}

pub fn battle_field(id: BattleFieldId) -> BattleFieldDef {
    match id {
        BattleFieldId::Neutral => BattleFieldDef {
            id,
            name: "調律の石盤",
            short_tag: "標準地脈",
            description: "属性補正のない均整の取れた戦場。基本の相性と戦術が勝敗を分ける。",
            accent_hex: "#d4a24c",
            arena_tint_hex: "#8a7a5a",
            heal_shield_mult: None,
            burn_damage_mult: None,
            weak_bonus_mult: None,
            guard_mult: None,
            round_erosion_pct: None,
        },
        BattleFieldId::Inferno => BattleFieldDef {
            id,
            name: "紅蓮の炉心",
            short_tag: "火強化・灼熱",
            description: "火属性の与ダメージ +15% / やけどダメージが 1.5倍。",
            accent_hex: "#e06d53",
            arena_tint_hex: "#b8462c",
            heal_shield_mult: None,
            burn_damage_mult: Some(1.5),
            weak_bonus_mult: None,
            guard_mult: None,
            round_erosion_pct: None,
        },
        BattleFieldId::MirrorLake => BattleFieldDef {
            id,
            name: "鏡面の蒼湖",
            short_tag: "水強化・癒し",
            description: "水属性の与ダメージ +15% / すべての回復・シールド効果 +20%。",
            accent_hex: "#4e98c8",
            arena_tint_hex: "#2d6f9e",
            heal_shield_mult: Some(1.2),
            burn_damage_mult: None,
            weak_bonus_mult: None,
            guard_mult: None,
            round_erosion_pct: None,
        },
        BattleFieldId::GaleCorridor => BattleFieldDef {
            id,
            name: "蒼穹の風廊",
            short_tag: "風強化・疾走",
            description: "風属性の与ダメージ +15% / 共鳴バーストの蓄積速度 +25%。",
            accent_hex: "#55b084",
            arena_tint_hex: "#2e7f5a",
            heal_shield_mult: None,
            burn_damage_mult: None,
            weak_bonus_mult: None,
            guard_mult: None,
            round_erosion_pct: None,
        },
        BattleFieldId::Monolith => BattleFieldDef {
            id,
            name: "玄武の岩窟",
            short_tag: "土強化・堅牢",
            description: "土属性の与ダメージ +15% / 防御時の軽減がさらに強化（被ダメ 0.4倍）。",
            accent_hex: "#c99a49",
            arena_tint_hex: "#8d6b32",
            heal_shield_mult: None,
            burn_damage_mult: None,
            weak_bonus_mult: None,
            guard_mult: Some(0.4),
            round_erosion_pct: None,
        },
        BattleFieldId::EclipseSanctum => BattleFieldDef {
            id,
            name: "黄昏の聖域",
            short_tag: "光闇強化・鋭利",
            description: "光・闇属性の与ダメージ +15% / 属性弱点ダメージさらに +12%。",
            accent_hex: "#d7b46a",
            arena_tint_hex: "#7b6c4a",
            heal_shield_mult: None,
            burn_damage_mult: None,
            weak_bonus_mult: Some(1.12),
            guard_mult: None,
            round_erosion_pct: None,
        },
        BattleFieldId::AbyssMiasma => BattleFieldDef {
            id,
            name: "深淵の瘴気",
            short_tag: "毎R侵蝕・高揚",
            description:
                "毎ラウンド開始時に全員へ最大HPの3%侵蝕（最低HP1残る） / 反応ダメージ +20%。",
            accent_hex: "#c46373",
            arena_tint_hex: "#7d2e3d",
            heal_shield_mult: None,
            burn_damage_mult: None,
            weak_bonus_mult: None,
            guard_mult: None,
            round_erosion_pct: Some(0.03),
        },
    }
}

const LADDER_FIELD_SEQUENCE: [BattleFieldId; 8] = [
    BattleFieldId::Neutral,
    BattleFieldId::Monolith,
    BattleFieldId::MirrorLake,
    BattleFieldId::EclipseSanctum,
    BattleFieldId::GaleCorridor,
    BattleFieldId::Inferno,
    BattleFieldId::EclipseSanctum,
    BattleFieldId::AbyssMiasma,
];

pub fn field_for_ladder_tier(tier_index: i64) -> BattleFieldId {
    let idx = clamp_i64(tier_index, 0, LADDER_FIELD_SEQUENCE.len() as i64 - 1);
    LADDER_FIELD_SEQUENCE[idx as usize]
}

const ABYSS_FIELD_CYCLE: [BattleFieldId; 5] = [
    BattleFieldId::Inferno,
    BattleFieldId::MirrorLake,
    BattleFieldId::GaleCorridor,
    BattleFieldId::Monolith,
    BattleFieldId::AbyssMiasma,
];

pub fn field_for_abyss_floor(floor: i64) -> BattleFieldId {
    let f = floor.max(1);
    if f % 5 == 0 {
        return BattleFieldId::AbyssMiasma;
    }
    ABYSS_FIELD_CYCLE[((f - 1) % ABYSS_FIELD_CYCLE.len() as i64) as usize]
}

pub fn field_for_pvp_rival(rival_id: &str) -> BattleFieldId {
    match rival_id {
        "ghost_iris" => BattleFieldId::MirrorLake,
        "ghost_ren" => BattleFieldId::GaleCorridor,
        "ghost_kuro" => BattleFieldId::EclipseSanctum,
        _ => BattleFieldId::Neutral,
    }
}

/* --- 属性反応（状態異常×攻撃属性コンボ） --- */

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElementalReactionId {
    Vaporize,
    Spread,
    Shatter,
    Judgment,
    Overload,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElementalReactionDef {
    pub id: ElementalReactionId,
    pub name: &'static str,
    /// "light_or_dark" は trigger_element が None で表す。
    pub trigger_element: Option<LllElement>,
    pub required_status: &'static str,
    pub consumes_status: bool,
    pub bonus_ratio: f64,
    pub min_bonus: i64,
    pub extra_effect: &'static str,
    pub summary: &'static str,
}

pub const ELEMENTAL_REACTIONS: &[ElementalReactionDef] = &[
    ElementalReactionDef {
        id: ElementalReactionId::Vaporize,
        name: "蒸発",
        trigger_element: Some(LllElement::Water),
        required_status: "burn",
        consumes_status: true,
        bonus_ratio: 0.45,
        min_bonus: 14,
        extra_effect: "やけどを消費して大ダメージ",
        summary: "やけど中の敵へ水属性攻撃 → やけど消費＋与ダメの45%追加ダメージ",
    },
    ElementalReactionDef {
        id: ElementalReactionId::Spread,
        name: "熱風拡散",
        trigger_element: Some(LllElement::Wind),
        required_status: "burn",
        consumes_status: false,
        bonus_ratio: 0.22,
        min_bonus: 8,
        extra_effect: "他の生存敵にもやけど(2T)を拡散",
        summary: "やけど中の敵へ風属性攻撃 → 22%追加ダメージ＋他の敵全員にやけど拡散",
    },
    ElementalReactionDef {
        id: ElementalReactionId::Shatter,
        name: "岩盤粉砕",
        trigger_element: Some(LllElement::Earth),
        required_status: "guard_break",
        consumes_status: true,
        bonus_ratio: 0.35,
        min_bonus: 12,
        extra_effect: "防御崩しを消費し、攻撃者にシールド+24",
        summary: "防御崩し中の敵へ土属性攻撃 → 防御崩し消費＋35%追加ダメージ＋自身シールド24",
    },
    ElementalReactionDef {
        id: ElementalReactionId::Judgment,
        name: "断罪閃光",
        trigger_element: None,
        required_status: "stun",
        consumes_status: false,
        bonus_ratio: 0.4,
        min_bonus: 14,
        extra_effect: "スタン中の敵へ追撃＋防御崩し(2T)",
        summary: "スタン中の敵へ光/闇属性攻撃 → 40%追加ダメージ＋防御崩し(2T)",
    },
    ElementalReactionDef {
        id: ElementalReactionId::Overload,
        name: "過負荷",
        trigger_element: Some(LllElement::Fire),
        required_status: "guard_break",
        consumes_status: true,
        bonus_ratio: 0.35,
        min_bonus: 12,
        extra_effect: "防御崩しを消費し、共鳴バースト +18%",
        summary: "防御崩し中の敵へ火属性攻撃 → 防御崩し消費＋35%追加ダメージ＋バースト+18%",
    },
];

/// 攻撃属性と対象の現在状態（状態種別の文字列列）から誘発する属性反応を返す。
pub fn detect_elemental_reaction(
    attack_element: LllElement,
    target_status_kinds: &[&str],
) -> Option<&'static ElementalReactionDef> {
    for r in ELEMENTAL_REACTIONS {
        if !target_status_kinds.contains(&r.required_status) {
            continue;
        }
        match r.trigger_element {
            None => {
                if attack_element == LllElement::Light || attack_element == LllElement::Dark {
                    return Some(r);
                }
            }
            Some(el) => {
                if el == attack_element {
                    return Some(r);
                }
            }
        }
    }
    None
}

/* --- 共鳴バースト（チーム必殺技） --- */

pub fn resonance_burst_info(element: LllElement) -> (&'static str, &'static str) {
    match element {
        LllElement::Fire => ("紅蓮覇壊", "敵全体へ威力68ダメージ＋全員にやけど(2T)"),
        LllElement::Water => (
            "蒼穹星癒",
            "敵全体へ威力52ダメージ＋味方全員を回復＆シールド20",
        ),
        LllElement::Wind => ("烈風連刃", "敵全体へ威力58ダメージ＋戦術カードを2枚ドロー"),
        LllElement::Earth => ("玄武要塞", "味方全員にシールド45＋敵全体へ威力42ダメージ"),
        LllElement::Light => (
            "暁光裁定",
            "敵単体へ威力115の極大ダメージ＋味方全員にシールド20",
        ),
        LllElement::Dark => (
            "深淵蝕滅",
            "敵全体へ威力64ダメージ＋敵全員に防御崩し(2T)＋HP吸収",
        ),
    }
}

/* --- 遺物（アーティファクト装備: 最大2枠） --- */

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LllRelicDef {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub summary: &'static str,
    pub craft_shards: i64,
    pub craft_lumen: i64,
}

pub const MAX_EQUIPPED_RELICS: usize = 2;

pub const RELICS: &[LllRelicDef] = &[
    LllRelicDef {
        id: "relic_aegis",
        name: "真鍮の防壁章",
        category: "defense",
        summary: "開幕時、味方全員にシールド +28 を付与。",
        craft_shards: 18,
        craft_lumen: 90,
    },
    LllRelicDef {
        id: "relic_chronometer",
        name: "星刻の懐中時計",
        category: "tactics",
        summary: "開幕の戦術TP +1・初期手札 +1枚。",
        craft_shards: 22,
        craft_lumen: 110,
    },
    LllRelicDef {
        id: "relic_ember_core",
        name: "炉心の熾火玉",
        category: "offense",
        summary: "与ダメージ +8%、敵へのやけどダメージ +35%。",
        craft_shards: 24,
        craft_lumen: 120,
    },
    LllRelicDef {
        id: "relic_prism_lens",
        name: "分光プリズム",
        category: "offense",
        summary: "弱点ダメージさらに +15%、属性反応ダメージ +25%。",
        craft_shards: 28,
        craft_lumen: 140,
    },
    LllRelicDef {
        id: "relic_resonance_bell",
        name: "共鳴の調律鈴",
        category: "resonance",
        summary: "共鳴バースト初期値 +35%、蓄積速度 +20%。",
        craft_shards: 26,
        craft_lumen: 130,
    },
    LllRelicDef {
        id: "relic_vampire_fang",
        name: "紅玉の吸血牙",
        category: "defense",
        summary: "直接攻撃の与ダメージの 12% を自身のHPとして吸収。",
        craft_shards: 30,
        craft_lumen: 150,
    },
    LllRelicDef {
        id: "relic_iron_vow",
        name: "黒鉄の誓約印",
        category: "defense",
        summary: "防御コマンド選択時、自身にシールド +24 とバースト +10%。",
        craft_shards: 20,
        craft_lumen: 100,
    },
    LllRelicDef {
        id: "relic_gale_feather",
        name: "白銀の疾風羽",
        category: "tactics",
        summary: "味方全員の行動順 SPD +12%。先手を取りやすい。",
        craft_shards: 22,
        craft_lumen: 110,
    },
];

pub fn relic_by_id(id: &str) -> Option<&'static LllRelicDef> {
    RELICS.iter().find(|r| r.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn features(hue: f64, sat: f64, bright: f64) -> ImageFeatures {
        ImageFeatures {
            hue,
            saturation: sat,
            brightness: bright,
            color_variance: 0.5,
            edge_complexity: 0.5,
            warmth: 0.5,
            coolness: 0.5,
            pixel_hash: "x".to_string(),
        }
    }

    #[test]
    fn hash_and_rng_match_mulberry32() {
        // FNV-1a の既知値（空文字はオフセット基底）。
        assert_eq!(hash_string(""), 0x811c9dc5);
        let mut rng = Mulberry32::new(42);
        let a = rng.next_f64();
        assert!((0.0..1.0).contains(&a));
        let mut rng2 = Mulberry32::new(42);
        assert_eq!(a, rng2.next_f64());
    }

    #[test]
    fn element_rules_priority() {
        assert_eq!(
            element_from_features(&features(0.0, 0.1, 0.9)),
            LllElement::Light
        );
        assert_eq!(
            element_from_features(&features(200.0, 0.9, 0.1)),
            LllElement::Dark
        );
        assert_eq!(
            element_from_features(&features(10.0, 0.9, 0.5)),
            LllElement::Fire
        );
        assert_eq!(
            element_from_features(&features(200.0, 0.9, 0.5)),
            LllElement::Water
        );
        assert_eq!(
            affinity_multiplier(LllElement::Fire, LllElement::Wind),
            1.25
        );
        assert_eq!(affinity_multiplier(LllElement::Wind, LllElement::Fire), 0.8);
        assert_eq!(
            affinity_multiplier(LllElement::Fire, LllElement::Water),
            0.8
        );
    }

    #[test]
    fn appraise_is_deterministic() {
        let f = features(120.0, 0.6, 0.5);
        let words = fallback_words(&f, "abcdef0123456789");
        let c1 = appraise_deterministic(&f, "abcdef0123456789", &words, 100);
        let c2 = appraise_deterministic(&f, "abcdef0123456789", &words, 200);
        assert_eq!(c1.id, "card_abcdef0123456789");
        assert_eq!(c1.stats, c2.stats);
        assert_eq!(c1.skills, c2.skills);
        let total = c1.stats.hp + c1.stats.atk + c1.stats.def + c1.stats.spd;
        assert!((100..=STAT_TOTAL_CAP).contains(&total));
    }

    #[test]
    fn validate_ai_words_rejects_bad() {
        let ok = validate_ai_words(&json!({
            "name": "蒼の騎士", "flavor": "静かな守護者。",
            "skillNames": ["蒼の奔流", "雫の連弾"], "traitName": "潮の加護"
        }))
        .unwrap();
        assert_eq!(ok.name, "蒼の騎士");
        assert!(validate_ai_words(&json!({
            "name": "http://example.com", "flavor": "x",
            "skillNames": ["a", "b"], "traitName": "t"
        }))
        .is_none());
        assert!(validate_ai_words(&json!({
            "name": "n", "flavor": "f", "skillNames": ["only"], "traitName": "t"
        }))
        .is_none());
        assert!(validate_ai_words(&json!(null)).is_none());
    }

    #[test]
    fn growth_math() {
        let mut card = starter_cards()[0].clone();
        assert_eq!(level_up_cost(1), 8);
        assert_eq!(limit_break_cost(0), 12);
        assert_eq!(dismantle_shards(&card), 4);
        card.level = 10;
        assert_eq!(evolution_stage(card.level), 2);
        let eff = effective_stats(&card);
        // Lv10: ×1.72 → round → ×1.21
        assert_eq!(eff.hp, js_round(js_round(110.0 * 1.72) as f64 * 1.21));
        assert_eq!(next_tier(LllTier::Normal), Some(LllTier::Elite));
        assert_eq!(next_tier(LllTier::Legend), None);
    }

    #[test]
    fn decks_are_deterministic_and_sized() {
        assert_eq!(ladder_deck(3), ladder_deck(3));
        assert_eq!(ladder_deck(3).len(), 3);
        assert_eq!(abyss_enemy_deck(5).len(), 3);
        assert_eq!(abyss_rewards(5), (12 + 20 + 25, 35 + 60 + 80, 1));
        assert_eq!(rival_ghost_presets().len(), 3);
        let res = evaluate_party_resonance(&[LllElement::Fire, LllElement::Fire, LllElement::Fire]);
        assert_eq!(res.id, PartyResonanceId::Mono);
        assert_eq!(res.name, "火・単色極致");
        let res2 =
            evaluate_party_resonance(&[LllElement::Light, LllElement::Dark, LllElement::Fire]);
        assert_eq!(res2.id, PartyResonanceId::Eclipse);
    }
}
