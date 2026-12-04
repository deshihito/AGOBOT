//! BALKU（建築ブラフのカードゲーム）の純粋ロジック。
//!
//! 原本: deshihito/BOT web/lib/balku/balku-game.ts
//! オンライン同期は rooms::balku（原本 lib/balku/balku-server.ts）が
//! この状態遷移関数だけを使って行う。
//!
//! 原本からの読み替え:
//! - `Date.now()` は引数 `now`（Unix ミリ秒）で受ける。
//! - `Math.random()` は引数 `rng`（0.0〜1.0 の一様乱数）で受ける。
//! - `structuredClone` は Clone 導出で置き換える（関数は元の状態を変更しない）。
//! - エラーは TS の `Error` のメッセージ文字列をそのまま返す。

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

/// 注入用乱数（Math.random 相当: 0.0 以上 1.0 未満）。
pub type Rng<'a> = &'a mut (dyn FnMut() -> f64 + Send + 'a);

pub const TURN_LIMIT_MS: i64 = 60_000;
pub const AUCTION_LIMIT_MS: i64 = 15_000;

// ---------------------------------------------------------------- 素材・効果

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum MaterialKind {
    Wood,
    Steel,
    Concrete,
    Glass,
    Copper,
    Alloy,
    Superconductor,
    Garbage,
}

impl MaterialKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            MaterialKind::Wood => "木材",
            MaterialKind::Steel => "鉄骨",
            MaterialKind::Concrete => "コンクリート",
            MaterialKind::Glass => "ガラス",
            MaterialKind::Copper => "銅線",
            MaterialKind::Alloy => "合金",
            MaterialKind::Superconductor => "超伝導体",
            MaterialKind::Garbage => "ゴミ",
        }
    }

    pub fn from_name(s: &str) -> Option<MaterialKind> {
        Some(match s {
            "木材" => MaterialKind::Wood,
            "鉄骨" => MaterialKind::Steel,
            "コンクリート" => MaterialKind::Concrete,
            "ガラス" => MaterialKind::Glass,
            "銅線" => MaterialKind::Copper,
            "合金" => MaterialKind::Alloy,
            "超伝導体" => MaterialKind::Superconductor,
            "ゴミ" => MaterialKind::Garbage,
            _ => return None,
        })
    }
}

impl Serialize for MaterialKind {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for MaterialKind {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        MaterialKind::from_name(&s).ok_or_else(|| serde::de::Error::custom("unknown material"))
    }
}

/// ランダム素材・山札生成で使う素材種（超伝導体は含まない。原本 materialKinds）。
pub const MATERIAL_KINDS: [MaterialKind; 7] = [
    MaterialKind::Wood,
    MaterialKind::Steel,
    MaterialKind::Concrete,
    MaterialKind::Glass,
    MaterialKind::Copper,
    MaterialKind::Alloy,
    MaterialKind::Garbage,
];

/// 調達市場で買える素材（表示順。原本 MARKET_MATERIALS）。
pub const MARKET_MATERIALS: [MaterialKind; 8] = [
    MaterialKind::Wood,
    MaterialKind::Steel,
    MaterialKind::Concrete,
    MaterialKind::Glass,
    MaterialKind::Copper,
    MaterialKind::Alloy,
    MaterialKind::Superconductor,
    MaterialKind::Garbage,
];

pub fn get_market_price(kind: MaterialKind) -> i64 {
    match kind {
        MaterialKind::Wood
        | MaterialKind::Steel
        | MaterialKind::Concrete
        | MaterialKind::Glass
        | MaterialKind::Copper => 5,
        MaterialKind::Alloy => 7,
        MaterialKind::Superconductor => 10,
        MaterialKind::Garbage => 1,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EffectType {
    Coins,
    Draw,
    GainMaterial,
    RandomMaterial,
    RandomProject,
    PointBoost,
    Income,
    RandomMaterialIncome,
    MysteryHouse,
    StealCoins,
    StealCard,
    Discard,
    ForceBulk,
}

impl EffectType {
    pub fn as_str(&self) -> &'static str {
        match self {
            EffectType::Coins => "coins",
            EffectType::Draw => "draw",
            EffectType::GainMaterial => "gainMaterial",
            EffectType::RandomMaterial => "randomMaterial",
            EffectType::RandomProject => "randomProject",
            EffectType::PointBoost => "pointBoost",
            EffectType::Income => "income",
            EffectType::RandomMaterialIncome => "randomMaterialIncome",
            EffectType::MysteryHouse => "mysteryHouse",
            EffectType::StealCoins => "stealCoins",
            EffectType::StealCard => "stealCard",
            EffectType::Discard => "discard",
            EffectType::ForceBulk => "forceBulk",
        }
    }

    pub fn from_name(s: &str) -> Option<EffectType> {
        Some(match s {
            "coins" => EffectType::Coins,
            "draw" => EffectType::Draw,
            "gainMaterial" => EffectType::GainMaterial,
            "randomMaterial" => EffectType::RandomMaterial,
            "randomProject" => EffectType::RandomProject,
            "pointBoost" => EffectType::PointBoost,
            "income" => EffectType::Income,
            "randomMaterialIncome" => EffectType::RandomMaterialIncome,
            "mysteryHouse" => EffectType::MysteryHouse,
            "stealCoins" => EffectType::StealCoins,
            "stealCard" => EffectType::StealCard,
            "discard" => EffectType::Discard,
            "forceBulk" => EffectType::ForceBulk,
            _ => return None,
        })
    }
}

impl Serialize for EffectType {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for EffectType {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        EffectType::from_name(&s).ok_or_else(|| serde::de::Error::custom("unknown effect type"))
    }
}

/// 提出時に対象の他社を選ぶ必要がある効果（原本 TARGETED_EFFECTS）。
pub fn is_targeted_effect(effect: EffectType) -> bool {
    matches!(effect, EffectType::StealCoins | EffectType::Discard)
}

// ---------------------------------------------------------------- カード

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaterialCard {
    pub id: String,
    pub material: MaterialKind,
    pub name: String,
    pub value: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rarity: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Effect {
    #[serde(rename = "type")]
    pub effect_type: EffectType,
    pub amount: i64,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<MaterialKind>,
}

/// 企画の素材条件。原本は `Partial<Record<MaterialKind, number>>`（JS オブジェクト）。
/// 定義順を保持するため (素材, 枚数) の列で持ち、JSON ではオブジェクトとして読み書きする。
pub type Requirements = Vec<(MaterialKind, i64)>;

fn serialize_requirements<S: serde::Serializer>(
    reqs: &Requirements,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let mut map = Map::new();
    for (kind, amount) in reqs {
        map.insert(kind.as_str().to_string(), json!(amount));
    }
    map.serialize(serializer)
}

fn deserialize_requirements<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Requirements, D::Error> {
    let map = Map::<String, Value>::deserialize(deserializer)?;
    let mut reqs = Vec::new();
    for (key, value) in map {
        let kind = MaterialKind::from_name(&key)
            .ok_or_else(|| serde::de::Error::custom("unknown material in requirements"))?;
        let amount = value
            .as_i64()
            .ok_or_else(|| serde::de::Error::custom("requirement amount must be a number"))?;
        reqs.push((kind, amount));
    }
    Ok(reqs)
}

pub fn requirement_amount(reqs: &Requirements, kind: MaterialKind) -> i64 {
    reqs.iter()
        .find(|(k, _)| *k == kind)
        .map(|(_, amount)| *amount)
        .unwrap_or(0)
}

/// ProjectCard の `kind: "project"` タグ（TS の判別共用体のタグ）。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ProjectKindTag;

impl Serialize for ProjectKindTag {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str("project")
    }
}

impl<'de> Deserialize<'de> for ProjectKindTag {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        if s == "project" {
            Ok(ProjectKindTag)
        } else {
            Err(serde::de::Error::custom("expected kind=project"))
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectCard {
    #[serde(rename = "kind", default)]
    pub kind: ProjectKindTag,
    pub id: String,
    pub name: String,
    pub points: i64,
    #[serde(
        serialize_with = "serialize_requirements",
        deserialize_with = "deserialize_requirements"
    )]
    pub requirements: Requirements,
    pub effect: Effect,
    pub immediate: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum GameCard {
    #[serde(rename = "material")]
    Material(MaterialCard),
    #[serde(rename = "project")]
    Project(ProjectCard),
}

impl GameCard {
    pub fn id(&self) -> &str {
        match self {
            GameCard::Material(card) => &card.id,
            GameCard::Project(card) => &card.id,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            GameCard::Material(card) => &card.name,
            GameCard::Project(card) => &card.name,
        }
    }

    pub fn as_material(&self) -> Option<&MaterialCard> {
        match self {
            GameCard::Material(card) => Some(card),
            GameCard::Project(_) => None,
        }
    }

    pub fn as_project(&self) -> Option<&ProjectCard> {
        match self {
            GameCard::Material(_) => None,
            GameCard::Project(card) => Some(card),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Submission {
    pub id: String,
    pub project: ProjectCard,
    /// 添付素材（常に material カード）。
    pub materials: Vec<GameCard>,
    pub face_up: bool,
    pub legal: bool,
    pub effect_activated: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect_target_seat: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceBulkCharge {
    pub id: String,
    pub source_project: String,
    pub used: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GamePlayer {
    pub seat: i64,
    pub name: String,
    pub coins: i64,
    pub hand: Vec<GameCard>,
    pub submitted: Vec<Submission>,
    pub eliminated: bool,
    pub action_used: bool,
    #[serde(default)]
    pub score_bonus: i64,
    #[serde(default)]
    pub force_bulk_charges: Vec<ForceBulkCharge>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Auction {
    pub card: GameCard,
    pub highest_bid: i64,
    pub highest_bidder_seat: Option<i64>,
    pub deadline_at: i64,
    pub round_opened: i64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogTone {
    Neutral,
    Good,
    Warning,
    Danger,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameLog {
    pub id: String,
    pub text: String,
    pub tone: LogTone,
    pub created_at: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FinalScore {
    pub seat: i64,
    pub name: String,
    pub points: i64,
    pub submitted_points: i64,
    pub bonus_points: i64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Lobby,
    Active,
    Finished,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomGameState {
    pub phase: Phase,
    pub turn: i64,
    pub active_seat: i64,
    pub turn_deadline_at: Option<i64>,
    pub deck: Vec<GameCard>,
    pub deck_initial_count: i64,
    pub turns_per_player: i64,
    pub players: Vec<GamePlayer>,
    pub logs: Vec<GameLog>,
    pub auction: Option<Auction>,
    pub winner_seat: Option<i64>,
    pub winner_seats: Vec<i64>,
    pub final_scores: Vec<FinalScore>,
    pub serial: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum GameAction {
    Submit {
        project_id: String,
        material_ids: Vec<String>,
        face_up: bool,
        target_seat: Option<i64>,
    },
    BuyMaterial {
        material: MaterialKind,
    },
    SellCards {
        card_ids: Vec<String>,
    },
    Bid {
        amount: i64,
    },
    BulkCall {
        target_seat: i64,
        submission_id: String,
    },
    ForceBulk {
        charge_id: String,
        target_seat: i64,
        submission_id: String,
    },
    EndTurn,
}

// ---------------------------------------------------------------- カード定義

#[allow(clippy::too_many_arguments)]
fn make_project(
    name: &str,
    points: i64,
    requirements: Requirements,
    effect_type: EffectType,
    amount: i64,
    label: &str,
    immediate: bool,
    gained_material: Option<MaterialKind>,
) -> ProjectCard {
    ProjectCard {
        kind: ProjectKindTag,
        id: String::new(),
        name: name.to_string(),
        points,
        requirements,
        effect: Effect {
            effect_type,
            amount,
            label: label.to_string(),
            material: gained_material,
        },
        immediate,
    }
}

fn make_material(id: String, kind: MaterialKind) -> GameCard {
    GameCard::Material(MaterialCard {
        id,
        material: kind,
        name: kind.as_str().to_string(),
        value: 0,
        rarity: if kind == MaterialKind::Superconductor {
            Some("premium".to_string())
        } else {
            None
        },
    })
}

use MaterialKind as M;

fn req(pairs: &[(MaterialKind, i64)]) -> Requirements {
    pairs.to_vec()
}

/// 高級素材や継続効果を持つ後半の企画群（原本 NEW_PROJECT_DEFINITIONS）。
fn new_project_definitions() -> Vec<(ProjectCard, i64)> {
    vec![
        (
            make_project(
                "ミステリーハウス",
                5,
                req(&[
                    (M::Superconductor, 2),
                    (M::Copper, 3),
                    (M::Concrete, 2),
                    (M::Steel, 2),
                ]),
                EffectType::MysteryHouse,
                1,
                "+3コイン / 毎ターン ランダム素材 +1",
                false,
                None,
            ),
            1,
        ),
        (
            make_project(
                "小屋",
                6,
                req(&[(M::Wood, 3)]),
                EffectType::Coins,
                1,
                "コイン +1",
                false,
                None,
            ),
            3,
        ),
        (
            make_project(
                "光ファイバー",
                1,
                req(&[(M::Copper, 3)]),
                EffectType::GainMaterial,
                1,
                "超伝導体を1枚獲得",
                false,
                Some(M::Superconductor),
            ),
            2,
        ),
        (
            make_project(
                "ミュージアム",
                2,
                req(&[(M::Concrete, 1), (M::Steel, 1), (M::Glass, 1)]),
                EffectType::RandomProject,
                1,
                "ランダムな企画カードを1枚獲得",
                false,
                None,
            ),
            2,
        ),
        (
            make_project(
                "ゴミ山",
                1,
                req(&[(M::Garbage, 3)]),
                EffectType::Coins,
                1,
                "コイン +1",
                false,
                None,
            ),
            3,
        ),
        (
            make_project(
                "解体工事",
                3,
                req(&[(M::Wood, 1), (M::Steel, 1)]),
                EffectType::Discard,
                1,
                "指定会社の手札を1枚破棄",
                true,
                None,
            ),
            2,
        ),
        (
            make_project(
                "環境アセス",
                4,
                req(&[(M::Glass, 2), (M::Copper, 1)]),
                EffectType::Draw,
                2,
                "カードを2枚引く",
                true,
                None,
            ),
            2,
        ),
        (
            make_project(
                "地下シェルター",
                9,
                req(&[(M::Concrete, 3), (M::Steel, 2)]),
                EffectType::PointBoost,
                3,
                "最終ポイント +3",
                false,
                None,
            ),
            2,
        ),
        (
            make_project(
                "スマート農場",
                5,
                req(&[(M::Alloy, 1), (M::Glass, 2)]),
                EffectType::Income,
                1,
                "毎ターン開始時 コイン +1",
                false,
                None,
            ),
            2,
        ),
        (
            make_project(
                "風力発電所",
                7,
                req(&[(M::Steel, 2), (M::Alloy, 2), (M::Copper, 1)]),
                EffectType::Coins,
                3,
                "コイン +3",
                false,
                None,
            ),
            2,
        ),
        (
            make_project(
                "水族館",
                6,
                req(&[(M::Glass, 3), (M::Concrete, 1)]),
                EffectType::RandomMaterial,
                2,
                "ランダム素材を2枚獲得",
                false,
                None,
            ),
            2,
        ),
        (
            make_project(
                "宇宙港",
                14,
                req(&[
                    (M::Superconductor, 2),
                    (M::Alloy, 2),
                    (M::Steel, 2),
                    (M::Concrete, 1),
                ]),
                EffectType::PointBoost,
                5,
                "最終ポイント +5",
                false,
                None,
            ),
            1,
        ),
        (
            make_project(
                "緊急補修",
                2,
                req(&[]),
                EffectType::RandomMaterial,
                2,
                "ランダム素材を2枚獲得",
                true,
                None,
            ),
            2,
        ),
        (
            make_project(
                "独占契約",
                5,
                req(&[(M::Copper, 2), (M::Alloy, 1)]),
                EffectType::StealCard,
                1,
                "ランダムに手札1枚を奪う",
                false,
                None,
            ),
            2,
        ),
        (
            make_project(
                "高層ビル",
                10,
                req(&[(M::Concrete, 3), (M::Steel, 3), (M::Glass, 2)]),
                EffectType::Draw,
                4,
                "カードを4枚引く",
                false,
                None,
            ),
            1,
        ),
        (
            make_project(
                "原子力施設",
                13,
                req(&[(M::Superconductor, 1), (M::Alloy, 3), (M::Concrete, 2)]),
                EffectType::Coins,
                8,
                "コイン +8",
                false,
                None,
            ),
            1,
        ),
        (
            make_project(
                "遊園地",
                8,
                req(&[(M::Wood, 2), (M::Steel, 1), (M::Glass, 2), (M::Copper, 1)]),
                EffectType::PointBoost,
                2,
                "最終ポイント +2",
                false,
                None,
            ),
            1,
        ),
    ]
}

/// 基本の企画群（原本 BASE_PROJECT_DEFINITIONS）。
fn base_project_definitions() -> Vec<(ProjectCard, i64)> {
    vec![
        (
            make_project(
                "整地",
                1,
                req(&[]),
                EffectType::Coins,
                2,
                "コイン +2",
                true,
                None,
            ),
            3,
        ),
        (
            make_project(
                "資材調達",
                0,
                req(&[]),
                EffectType::Draw,
                2,
                "カードを2枚引く",
                true,
                None,
            ),
            3,
        ),
        (
            make_project(
                "コストカット",
                1,
                req(&[]),
                EffectType::PointBoost,
                2,
                "最終ポイント +2",
                true,
                None,
            ),
            2,
        ),
        (
            make_project(
                "文句",
                1,
                req(&[]),
                EffectType::StealCoins,
                2,
                "指定会社から2コイン徴収",
                true,
                None,
            ),
            2,
        ),
        (
            make_project(
                "産業スパイ",
                1,
                req(&[]),
                EffectType::StealCard,
                1,
                "ランダムに手札1枚を奪う",
                true,
                None,
            ),
            2,
        ),
        (
            make_project(
                "内部工作",
                1,
                req(&[]),
                EffectType::Discard,
                1,
                "指定会社の手札を1枚破棄",
                true,
                None,
            ),
            2,
        ),
        (
            make_project(
                "木材調達",
                0,
                req(&[]),
                EffectType::GainMaterial,
                2,
                "木材を2枚獲得",
                true,
                Some(M::Wood),
            ),
            2,
        ),
        (
            make_project(
                "鉄骨調達",
                0,
                req(&[]),
                EffectType::GainMaterial,
                2,
                "鉄骨を2枚獲得",
                true,
                Some(M::Steel),
            ),
            2,
        ),
        (
            make_project(
                "コンクリ調達",
                0,
                req(&[]),
                EffectType::GainMaterial,
                2,
                "コンクリートを2枚獲得",
                true,
                Some(M::Concrete),
            ),
            2,
        ),
        (
            make_project(
                "ガラス調達",
                0,
                req(&[]),
                EffectType::GainMaterial,
                2,
                "ガラスを2枚獲得",
                true,
                Some(M::Glass),
            ),
            2,
        ),
        (
            make_project(
                "銅線調達",
                0,
                req(&[]),
                EffectType::GainMaterial,
                2,
                "銅線を2枚獲得",
                true,
                Some(M::Copper),
            ),
            2,
        ),
        (
            make_project(
                "ホール",
                5,
                req(&[(M::Wood, 2), (M::Steel, 1)]),
                EffectType::Coins,
                4,
                "コイン +4",
                false,
                None,
            ),
            3,
        ),
        (
            make_project(
                "住宅街",
                4,
                req(&[(M::Wood, 2), (M::Concrete, 1)]),
                EffectType::Draw,
                2,
                "カードを2枚引く",
                false,
                None,
            ),
            3,
        ),
        (
            make_project(
                "再開発",
                7,
                req(&[(M::Steel, 2), (M::Concrete, 1)]),
                EffectType::Coins,
                5,
                "コイン +5",
                false,
                None,
            ),
            2,
        ),
        (
            make_project(
                "巨大温室",
                6,
                req(&[(M::Wood, 1), (M::Glass, 2), (M::Copper, 1)]),
                EffectType::Coins,
                4,
                "コイン +4",
                false,
                None,
            ),
            2,
        ),
        (
            make_project(
                "つり橋",
                8,
                req(&[(M::Steel, 2), (M::Concrete, 2)]),
                EffectType::Draw,
                3,
                "カードを3枚引く",
                false,
                None,
            ),
            2,
        ),
        (
            make_project(
                "オフィス",
                7,
                req(&[(M::Concrete, 2), (M::Copper, 2)]),
                EffectType::Coins,
                5,
                "コイン +5",
                false,
                None,
            ),
            2,
        ),
        (
            make_project(
                "ガラスドーム",
                6,
                req(&[(M::Steel, 1), (M::Glass, 2), (M::Wood, 1)]),
                EffectType::Coins,
                4,
                "コイン +4",
                false,
                None,
            ),
            2,
        ),
        (
            make_project(
                "言いがかり",
                5,
                req(&[(M::Steel, 2), (M::Copper, 1)]),
                EffectType::ForceBulk,
                1,
                "強制BALKUを1回獲得",
                false,
                None,
            ),
            3,
        ),
        (
            make_project(
                "品質保証",
                5,
                req(&[(M::Wood, 1), (M::Glass, 2)]),
                EffectType::PointBoost,
                3,
                "最終ポイント +3",
                false,
                None,
            ),
            2,
        ),
        (
            make_project(
                "文句を言うもんく",
                4,
                req(&[(M::Copper, 2), (M::Concrete, 1)]),
                EffectType::StealCoins,
                3,
                "指定会社から3コイン徴収",
                false,
                None,
            ),
            2,
        ),
        (
            make_project(
                "施工停止命令",
                3,
                req(&[(M::Wood, 1), (M::Steel, 1), (M::Glass, 1)]),
                EffectType::Discard,
                2,
                "指定会社の手札を2枚破棄",
                false,
                None,
            ),
            2,
        ),
        (
            make_project(
                "通信制御棟",
                7,
                req(&[(M::Alloy, 2), (M::Copper, 1), (M::Glass, 1)]),
                EffectType::Coins,
                4,
                "コイン +4",
                false,
                None,
            ),
            2,
        ),
        (
            make_project(
                "高耐久ドーム",
                8,
                req(&[(M::Alloy, 2), (M::Concrete, 2), (M::Glass, 1)]),
                EffectType::Draw,
                3,
                "カードを3枚引く",
                false,
                None,
            ),
            2,
        ),
        (
            make_project(
                "都市物流港",
                9,
                req(&[(M::Alloy, 2), (M::Steel, 1), (M::Concrete, 1)]),
                EffectType::PointBoost,
                2,
                "最終ポイント +2",
                false,
                None,
            ),
            2,
        ),
        (
            make_project(
                "深層研究区",
                8,
                req(&[(M::Alloy, 1), (M::Copper, 2), (M::Steel, 1)]),
                EffectType::Coins,
                5,
                "コイン +5",
                false,
                None,
            ),
            2,
        ),
        (
            make_project(
                "量子通信塔",
                11,
                req(&[(M::Superconductor, 2), (M::Alloy, 1), (M::Glass, 1)]),
                EffectType::Coins,
                7,
                "コイン +7",
                false,
                None,
            ),
            1,
        ),
        (
            make_project(
                "浮体都市中枢",
                12,
                req(&[(M::Superconductor, 1), (M::Alloy, 2), (M::Steel, 2)]),
                EffectType::PointBoost,
                4,
                "最終ポイント +4",
                false,
                None,
            ),
            1,
        ),
        (
            make_project(
                "電力供給網",
                6,
                req(&[(M::Copper, 2), (M::Alloy, 1), (M::Concrete, 1)]),
                EffectType::Income,
                1,
                "毎ターン開始時 コイン +1",
                false,
                None,
            ),
            3,
        ),
    ]
}

// ---------------------------------------------------------------- エンジン本体

fn next_id(state: &mut RoomGameState, prefix: &str) -> String {
    state.serial += 1;
    format!("{}-{}", prefix, state.serial)
}

fn push_log(state: &mut RoomGameState, text: String, tone: LogTone, now: i64) {
    let id = next_id(state, "log");
    state.logs.insert(
        0,
        GameLog {
            id,
            text,
            tone,
            created_at: now,
        },
    );
    state.logs.truncate(24);
}

/// (提出点, ボーナス, 合計)。原本 scoreBreakdown。
pub fn score_breakdown(player: &GamePlayer) -> (i64, i64, i64) {
    let submitted_points: i64 = player.submitted.iter().map(|s| s.project.points).sum();
    let bonus_points = player.score_bonus;
    (
        submitted_points,
        bonus_points,
        submitted_points + bonus_points,
    )
}

pub fn get_total_points(player: &GamePlayer) -> i64 {
    score_breakdown(player).2
}

pub fn is_legal_submission(plan: &ProjectCard, materials: &[GameCard]) -> bool {
    plan.requirements.iter().all(|(kind, amount)| {
        materials
            .iter()
            .filter(|card| card.as_material().is_some_and(|m| m.material == *kind))
            .count() as i64
            >= *amount
    })
}

/// 正規完成に必要な素材を手札からちょうど必要枚数だけ選ぶ。足りなければ None。
pub fn select_legal_materials(plan: &ProjectCard, hand: &[GameCard]) -> Option<Vec<GameCard>> {
    let mut picked: Vec<GameCard> = Vec::new();
    let mut used: Vec<String> = Vec::new();
    for (kind, amount) in &plan.requirements {
        let need = *amount;
        let candidates: Vec<&GameCard> = hand
            .iter()
            .filter(|card| {
                card.as_material().is_some_and(|m| m.material == *kind)
                    && !used.iter().any(|id| id == card.id())
            })
            .collect();
        if (candidates.len() as i64) < need {
            return None;
        }
        for candidate in candidates.iter().take(need.max(0) as usize) {
            picked.push((*candidate).clone());
            used.push(candidate.id().to_string());
        }
    }
    Some(picked)
}

fn draw_cards(state: &mut RoomGameState, player_idx: usize, count: i64) -> i64 {
    let mut drawn = 0;
    while drawn < count && !state.deck.is_empty() {
        let card = state.deck.remove(0);
        state.players[player_idx].hand.push(card);
        drawn += 1;
    }
    drawn
}

fn create_deck(
    state: &mut RoomGameState,
    player_count: usize,
    rng: Rng,
) -> Result<Vec<GameCard>, String> {
    let mut library: Vec<GameCard> = Vec::new();
    for kind in MATERIAL_KINDS {
        for _ in 0..18 {
            let id = next_id(state, "mat");
            library.push(make_material(id, kind));
        }
    }
    for _ in 0..5 {
        let id = next_id(state, "rare");
        library.push(make_material(id, MaterialKind::Superconductor));
    }
    for (card, copies) in base_project_definitions()
        .into_iter()
        .chain(new_project_definitions())
    {
        for _ in 0..copies {
            let mut card = card.clone();
            card.id = next_id(state, "prj");
            library.push(GameCard::Project(card));
        }
    }
    // Fisher-Yates（原本と同じ後方からの入れ替え）。
    for i in (1..library.len()).rev() {
        let swap = (rng() * (i + 1) as f64).floor() as usize;
        library.swap(i, swap);
    }
    let fixed_count = player_count * 36;
    if library.len() < fixed_count {
        return Err("固定山札の作成に必要なカードが不足しています。".to_string());
    }
    library.truncate(fixed_count);
    Ok(library)
}

fn blank_player(seat: i64, name: &str) -> GamePlayer {
    GamePlayer {
        seat,
        name: name.to_string(),
        coins: 3,
        hand: Vec::new(),
        submitted: Vec::new(),
        eliminated: false,
        action_used: false,
        score_bonus: 0,
        force_bulk_charges: Vec::new(),
    }
}

pub fn create_lobby_state(host_name: &str) -> RoomGameState {
    RoomGameState {
        phase: Phase::Lobby,
        turn: 1,
        active_seat: 0,
        turn_deadline_at: None,
        deck: Vec::new(),
        deck_initial_count: 0,
        turns_per_player: 10,
        players: vec![blank_player(0, host_name)],
        logs: Vec::new(),
        auction: None,
        winner_seat: None,
        winner_seats: Vec::new(),
        final_scores: Vec::new(),
        serial: 0,
    }
}

pub fn add_lobby_player(
    state: &RoomGameState,
    display_name: &str,
    now: i64,
) -> Result<RoomGameState, String> {
    if state.phase != Phase::Lobby {
        return Err("対戦開始後の入室はできません。".to_string());
    }
    if state.players.len() >= 4 {
        return Err("このルームは満席です。".to_string());
    }
    let mut next = state.clone();
    let seat = next.players.len() as i64;
    next.players.push(blank_player(seat, display_name));
    let count = next.players.len();
    push_log(
        &mut next,
        format!("{} が現場に合流。現在 {} 人。", display_name, count),
        LogTone::Good,
        now,
    );
    Ok(next)
}

pub fn start_game(state: &RoomGameState, now: i64, rng: Rng) -> Result<RoomGameState, String> {
    if state.phase != Phase::Lobby {
        return Err("このルームはすでに開始されています。".to_string());
    }
    if state.players.len() < 2 {
        return Err("開始には2人以上の参加者が必要です。".to_string());
    }
    let mut next = state.clone();
    next.phase = Phase::Active;
    next.turn = 1;
    next.active_seat = 0;
    next.turn_deadline_at = Some(now + TURN_LIMIT_MS);
    next.winner_seat = None;
    next.winner_seats = Vec::new();
    next.final_scores = Vec::new();
    next.auction = None;
    let player_count = next.players.len();
    next.deck = create_deck(&mut next, player_count, rng)?;
    next.deck_initial_count = next.deck.len() as i64;
    next.players = next
        .players
        .iter()
        .map(|player| blank_player(player.seat, &player.name))
        .collect();
    for idx in 0..next.players.len() {
        draw_cards(&mut next, idx, 8);
    }
    let initial = next.deck_initial_count;
    push_log(
        &mut next,
        format!(
            "固定山札 {} 枚で開始。山札が尽きると最終精算です。",
            initial
        ),
        LogTone::Good,
        now,
    );
    let first_name = next.players[0].name.clone();
    push_log(
        &mut next,
        format!(
            "全施工者へ初期手札8枚を配布。第1ターンは{}の施工ターンです。",
            first_name
        ),
        LogTone::Good,
        now,
    );
    Ok(next)
}

pub fn reset_to_lobby(state: &RoomGameState, now: i64) -> RoomGameState {
    let names: Vec<String> = state.players.iter().map(|p| p.name.clone()).collect();
    let mut next = create_lobby_state(names.first().map(String::as_str).unwrap_or("施工者"));
    for name in names.iter().skip(1) {
        // ロビー状態への追加は失敗しない（人数は元のプレイヤー数以下）。
        next = add_lobby_player(&next, name, now).unwrap_or(next);
    }
    push_log(
        &mut next,
        "同じ現場で再戦を準備中。作成者が開始すると新しい施工競争が始まる。".to_string(),
        LogTone::Neutral,
        now,
    );
    next
}

fn find_player_idx(state: &RoomGameState, seat: i64) -> Result<usize, String> {
    state
        .players
        .iter()
        .position(|p| p.seat == seat && !p.eliminated)
        .ok_or_else(|| "操作できるプレイヤーが見つかりません。".to_string())
}

fn assert_active_turn(state: &RoomGameState, seat: i64) -> Result<(), String> {
    if state.phase != Phase::Active {
        return Err("この対戦は開始されていません。".to_string());
    }
    if state.active_seat != seat {
        return Err("いまはあなたの施工ターンではありません。".to_string());
    }
    Ok(())
}

fn resolve_effect_target(
    state: &RoomGameState,
    owner_seat: i64,
    target_seat: Option<i64>,
) -> Result<usize, String> {
    let target_seat =
        target_seat.ok_or_else(|| "この企画は対象となる他社を選択してください。".to_string())?;
    let idx = find_player_idx(state, target_seat)?;
    if target_seat == owner_seat {
        return Err("自分自身を効果対象にはできません。".to_string());
    }
    Ok(idx)
}

#[allow(clippy::too_many_arguments)]
fn activate_effect(
    state: &mut RoomGameState,
    owner_seat: i64,
    submission_id: &str,
    source: &str,
    now: i64,
    rng: Rng,
) -> Result<(), String> {
    let owner_idx = find_player_idx(state, owner_seat)?;
    let sub_idx = state.players[owner_idx]
        .submitted
        .iter()
        .position(|s| s.id == submission_id)
        .ok_or_else(|| "操作できるプレイヤーが見つかりません。".to_string())?;
    if state.players[owner_idx].submitted[sub_idx].effect_activated {
        return Ok(());
    }
    state.players[owner_idx].submitted[sub_idx].effect_activated = true;
    let submission = state.players[owner_idx].submitted[sub_idx].clone();
    let effect = submission.project.effect.clone();
    let (effect_type, amount, label) = (effect.effect_type, effect.amount, effect.label.clone());
    let owner_name = state.players[owner_idx].name.clone();
    let project_name = submission.project.name.clone();

    match effect_type {
        EffectType::Coins => {
            state.players[owner_idx].coins += amount;
        }
        EffectType::MysteryHouse => {
            state.players[owner_idx].coins += 3;
        }
        EffectType::Draw => {
            draw_cards(state, owner_idx, amount);
        }
        EffectType::GainMaterial => {
            if let Some(material) = effect.material {
                for _ in 0..amount {
                    let id = next_id(state, "supply");
                    let card = make_material(id, material);
                    state.players[owner_idx].hand.push(card);
                }
            }
        }
        EffectType::RandomMaterial => {
            // 意図的修正: amount 枚ぶん与える（元実装は1枚だけだった）
            for _ in 0..amount {
                let kind = MATERIAL_KINDS[(rng() * MATERIAL_KINDS.len() as f64).floor() as usize];
                let id = next_id(state, "random-supply");
                let card = make_material(id, kind);
                state.players[owner_idx].hand.push(card);
            }
        }
        EffectType::RandomProject => {
            let project_indexes: Vec<usize> = state
                .deck
                .iter()
                .enumerate()
                .filter(|(_, card)| card.as_project().is_some())
                .map(|(index, _)| index)
                .collect();
            if !project_indexes.is_empty() {
                let pick = project_indexes[(rng() * project_indexes.len() as f64).floor() as usize];
                let card = state.deck.remove(pick);
                state.players[owner_idx].hand.push(card);
            }
        }
        EffectType::PointBoost => {
            state.players[owner_idx].score_bonus += amount;
        }
        EffectType::ForceBulk => {
            state.players[owner_idx]
                .force_bulk_charges
                .push(ForceBulkCharge {
                    id: submission.id.clone(),
                    source_project: project_name.clone(),
                    used: false,
                });
        }
        EffectType::StealCoins => {
            let target_idx =
                resolve_effect_target(state, owner_seat, submission.effect_target_seat)?;
            let stolen = state.players[target_idx].coins.min(amount);
            state.players[target_idx].coins -= stolen;
            state.players[owner_idx].coins += stolen;
        }
        EffectType::StealCard => {
            let candidates: Vec<usize> = state
                .players
                .iter()
                .enumerate()
                .filter(|(_, p)| p.seat != owner_seat && !p.eliminated && !p.hand.is_empty())
                .map(|(idx, _)| idx)
                .collect();
            if candidates.is_empty() {
                push_log(
                    state,
                    format!("{}: 奪取可能な他社の手札がなく、効果は不発。", source),
                    LogTone::Neutral,
                    now,
                );
            } else {
                let target_idx = candidates[(rng() * candidates.len() as f64).floor() as usize];
                let card_idx =
                    (rng() * state.players[target_idx].hand.len() as f64).floor() as usize;
                let stolen = state.players[target_idx].hand.remove(card_idx);
                let target_name = state.players[target_idx].name.clone();
                state.players[owner_idx].hand.push(stolen);
                push_log(
                    state,
                    format!(
                        "{}: {}はランダム対象の{}から手札1枚を奪取。",
                        source, owner_name, target_name
                    ),
                    LogTone::Warning,
                    now,
                );
            }
        }
        EffectType::Discard => {
            let target_idx =
                resolve_effect_target(state, owner_seat, submission.effect_target_seat)?;
            let discard_count = (amount.max(0) as usize).min(state.players[target_idx].hand.len());
            state.players[target_idx].hand.drain(0..discard_count);
            let target_name = state.players[target_idx].name.clone();
            push_log(
                state,
                format!(
                    "{}: {}の手札 {} 枚を破棄。",
                    source, target_name, discard_count
                ),
                LogTone::Danger,
                now,
            );
        }
        EffectType::Income | EffectType::RandomMaterialIncome => {}
    }
    push_log(
        state,
        format!(
            "{}: {}の「{}」が発動 — {}。",
            source, owner_name, project_name, label
        ),
        if matches!(
            effect_type,
            EffectType::StealCoins
                | EffectType::StealCard
                | EffectType::Discard
                | EffectType::ForceBulk
        ) {
            LogTone::Warning
        } else {
            LogTone::Good
        },
        now,
    );
    Ok(())
}

fn resolve_auto_auction(state: &mut RoomGameState, now: i64) -> Result<(), String> {
    let Some(auction) = state.auction.take() else {
        return Ok(());
    };
    if let Some(bidder_seat) = auction.highest_bidder_seat {
        let winner_idx = find_player_idx(state, bidder_seat)?;
        state.players[winner_idx].coins -= auction.highest_bid;
        let winner_name = state.players[winner_idx].name.clone();
        state.players[winner_idx].hand.push(auction.card.clone());
        push_log(
            state,
            format!(
                "自動オークション成立。「{}」を{}が{}コインで落札。",
                auction.card.name(),
                winner_name,
                auction.highest_bid
            ),
            LogTone::Good,
            now,
        );
    } else {
        push_log(
            state,
            format!(
                "自動オークション不成立。「{}」は市場から取り下げ。",
                auction.card.name()
            ),
            LogTone::Neutral,
            now,
        );
    }
    Ok(())
}

fn open_auto_auction(state: &mut RoomGameState, now: i64) {
    let Some(card) = (if state.deck.is_empty() {
        None
    } else {
        Some(state.deck.remove(0))
    }) else {
        return;
    };
    state.auction = Some(Auction {
        card: card.clone(),
        highest_bid: 0,
        highest_bidder_seat: None,
        deadline_at: now + AUCTION_LIMIT_MS,
        round_opened: state.turn,
    });
    push_log(
        state,
        format!(
            "自動オークション開始。市場に「{}」が出品されました。残り15秒。入札が入るたびに期限が延長されます。",
            card.name()
        ),
        LogTone::Warning,
        now,
    );
}

fn finish_by_score(state: &mut RoomGameState, now: i64) -> Result<(), String> {
    if state.phase == Phase::Finished {
        return Ok(());
    }
    if state.auction.is_some() {
        resolve_auto_auction(state, now)?;
    }
    for player in state.players.iter_mut() {
        for submission in player.submitted.iter_mut() {
            submission.face_up = true;
        }
    }
    let mut scores: Vec<FinalScore> = state
        .players
        .iter()
        .filter(|player| !player.eliminated)
        .map(|player| {
            let (submitted_points, bonus_points, points) = score_breakdown(player);
            FinalScore {
                seat: player.seat,
                name: player.name.clone(),
                points,
                submitted_points,
                bonus_points,
            }
        })
        .collect();
    scores.sort_by(|a, b| {
        b.points
            .cmp(&a.points)
            .then(b.submitted_points.cmp(&a.submitted_points))
    });
    state.final_scores = scores;
    let top_score = state.final_scores.first().map(|s| s.points).unwrap_or(0);
    state.winner_seats = state
        .final_scores
        .iter()
        .filter(|s| s.points == top_score)
        .map(|s| s.seat)
        .collect();
    state.winner_seat = if state.winner_seats.len() == 1 {
        Some(state.winner_seats[0])
    } else {
        None
    };
    state.phase = Phase::Finished;
    state.turn_deadline_at = None;
    if state.winner_seats.len() == 1 {
        let winner_name = state
            .final_scores
            .first()
            .map(|s| s.name.clone())
            .unwrap_or_else(|| "勝者".to_string());
        push_log(
            state,
            format!(
                "山札消尽。最終精算の結果、{} が {} PT で勝利。",
                winner_name, top_score
            ),
            LogTone::Good,
            now,
        );
    } else {
        push_log(
            state,
            format!("山札消尽。最終精算は {} PT で共同勝利。", top_score),
            LogTone::Warning,
            now,
        );
    }
    Ok(())
}

fn activate_turn_income(state: &mut RoomGameState, player_idx: usize, now: i64, rng: Rng) {
    let income: i64 = state.players[player_idx]
        .submitted
        .iter()
        .filter(|s| {
            s.legal && s.effect_activated && s.project.effect.effect_type == EffectType::Income
        })
        .map(|s| s.project.effect.amount)
        .sum();
    if income > 0 {
        state.players[player_idx].coins += income;
        let name = state.players[player_idx].name.clone();
        push_log(
            state,
            format!("{}は継続収入により {} コインを獲得。", name, income),
            LogTone::Good,
            now,
        );
    }
    let material_income: i64 = state.players[player_idx]
        .submitted
        .iter()
        .filter(|s| {
            s.legal
                && s.effect_activated
                && matches!(
                    s.project.effect.effect_type,
                    EffectType::RandomMaterialIncome | EffectType::MysteryHouse
                )
        })
        .map(|s| s.project.effect.amount)
        .sum();
    for _ in 0..material_income {
        let kind = MATERIAL_KINDS[(rng() * MATERIAL_KINDS.len() as f64).floor() as usize];
        let id = next_id(state, "mystery-supply");
        let card = make_material(id, kind);
        state.players[player_idx].hand.push(card);
    }
    if material_income > 0 {
        let name = state.players[player_idx].name.clone();
        push_log(
            state,
            format!(
                "{}はミステリーハウスからランダム素材 {}枚を獲得。",
                name, material_income
            ),
            LogTone::Good,
            now,
        );
    }
}

fn advance_turn(state: &mut RoomGameState, now: i64, rng: Rng) -> Result<(), String> {
    let player_count = state.players.len();
    let mut cursor = state.active_seat;
    for _ in 0..player_count {
        cursor = (cursor + 1) % player_count as i64;
        let Some(next_idx) = state
            .players
            .iter()
            .position(|p| p.seat == cursor && !p.eliminated)
        else {
            // 脱落者はスキップ（原本は find できなければ continue）。
            if state.players.iter().any(|p| p.seat == cursor) {
                continue;
            }
            continue;
        };
        let new_round = cursor == 0;
        if new_round {
            if !state.deck.is_empty() && state.auction.is_none() {
                open_auto_auction(state, now);
            }
            if state.deck.is_empty() && state.auction.is_none() {
                finish_by_score(state, now)?;
                return Ok(());
            }
        }
        state.active_seat = cursor;
        state.turn += 1;
        state.turn_deadline_at = Some(now + TURN_LIMIT_MS);
        state.players[next_idx].action_used = false;
        activate_turn_income(state, next_idx, now, rng);
        let drawn = draw_cards(state, next_idx, 2);
        let name = state.players[next_idx].name.clone();
        let turn = state.turn;
        push_log(
            state,
            format!(
                "第{}ターン。{}が{}枚をドローし、施工ターンに入った。",
                turn, name, drawn
            ),
            LogTone::Good,
            now,
        );
        if state.deck.is_empty() && state.auction.is_none() {
            finish_by_score(state, now)?;
        }
        return Ok(());
    }
    finish_by_score(state, now)
}

fn finish_action_and_advance(state: &mut RoomGameState, now: i64, rng: Rng) -> Result<(), String> {
    if state.deck.is_empty() && state.auction.is_none() {
        finish_by_score(state, now)
    } else {
        advance_turn(state, now, rng)
    }
}

/// 期限切れの処理。何も変わらなければ None を返す（原本は元の state と
/// 同一参照を返す）。オークション期限が来ていれば決済し、手番期限が
/// 来ていれば自動パスする。
pub fn expire_timed_out_turn(
    state: &RoomGameState,
    now: i64,
    rng: Rng,
) -> Result<Option<RoomGameState>, String> {
    if state.phase != Phase::Active {
        return Ok(None);
    }
    let mut next: Option<RoomGameState> = None;
    if let Some(auction) = &state.auction {
        if auction.deadline_at <= now {
            let mut resolved = state.clone();
            resolve_auto_auction(&mut resolved, now)?;
            next = Some(resolved);
        }
    }
    let current = next.as_ref().unwrap_or(state);
    if current.phase != Phase::Active {
        return Ok(next);
    }
    match current.turn_deadline_at {
        None => {
            let mut initialized = current.clone();
            initialized.turn_deadline_at = Some(now + TURN_LIMIT_MS);
            return Ok(Some(initialized));
        }
        Some(deadline) if deadline > now => {
            return Ok(next);
        }
        _ => {}
    }
    let mut working = current.clone();
    let active_idx = find_player_idx(&working, working.active_seat)?;
    let name = working.players[active_idx].name.clone();
    push_log(
        &mut working,
        format!("{}の施工時間が終了。行動なしで自動パス。", name),
        LogTone::Warning,
        now,
    );
    advance_turn(&mut working, now, rng)?;
    Ok(Some(working))
}

/// BALKU の解決（原本 resolveBulk）。違法なら接収、正規なら開示＋効果発動し、
/// コール側は手札の企画カードを点数の高い順に合計が対象点以上になるまで失う。
/// 合計が届かなければ全ロストで脱落する。
fn resolve_bulk(
    state: &mut RoomGameState,
    caller_seat: i64,
    owner_seat: i64,
    submission_id: &str,
    now: i64,
    rng: Rng,
) -> Result<(), String> {
    let owner_idx = find_player_idx(state, owner_seat)?;
    let target = state.players[owner_idx]
        .submitted
        .iter()
        .find(|s| s.id == submission_id)
        .cloned()
        .ok_or_else(|| "対象となる企画が見つかりません。".to_string())?;
    let caller_idx = find_player_idx(state, caller_seat)?;
    if !target.legal {
        state.players[owner_idx]
            .submitted
            .retain(|item| item.id != target.id);
        let caller_idx = find_player_idx(state, caller_seat)?;
        state.players[caller_idx]
            .hand
            .push(GameCard::Project(target.project.clone()));
        for material in &target.materials {
            state.players[caller_idx].hand.push(material.clone());
        }
        let caller_name = state.players[caller_idx].name.clone();
        push_log(
            state,
            format!(
                "BALKU成功。{}が違法建築「{}」と添付素材を接収。",
                caller_name, target.project.name
            ),
            LogTone::Good,
            now,
        );
        return Ok(());
    }
    let sub_pos = state.players[owner_idx]
        .submitted
        .iter()
        .position(|s| s.id == submission_id)
        .unwrap();
    state.players[owner_idx].submitted[sub_pos].face_up = true;
    activate_effect(state, owner_seat, submission_id, "BALKU開示", now, rng)?;
    let mut losses: Vec<ProjectCard> = state.players[caller_idx]
        .hand
        .iter()
        .filter_map(|card| card.as_project().cloned())
        .collect();
    losses.sort_by_key(|card| std::cmp::Reverse(card.points));
    let mut lost: Vec<ProjectCard> = Vec::new();
    let mut value = 0;
    for card in losses {
        if value >= target.project.points {
            break;
        }
        value += card.points;
        lost.push(card);
    }
    let caller_name = state.players[caller_idx].name.clone();
    if value < target.project.points {
        state.players[caller_idx].hand = Vec::new();
        state.players[caller_idx].submitted = Vec::new();
        state.players[caller_idx].eliminated = true;
        push_log(
            state,
            format!(
                "BALKU失敗。{}は{}点以上をロストできず、全ロストで脱落。",
                caller_name, target.project.points
            ),
            LogTone::Danger,
            now,
        );
        return Ok(());
    }
    let lost_ids: Vec<&str> = lost.iter().map(|card| card.id.as_str()).collect();
    state.players[caller_idx]
        .hand
        .retain(|card| !lost_ids.contains(&card.id()));
    push_log(
        state,
        format!(
            "BALKU失敗。{}は合計{}ポイントの企画をロスト。",
            caller_name, value
        ),
        LogTone::Danger,
        now,
    );
    Ok(())
}

/// 強制BALKU の解決（原本 resolveForceBulk）。合法・違法を問わず接収する。
fn resolve_force_bulk(
    state: &mut RoomGameState,
    caller_seat: i64,
    owner_seat: i64,
    submission_id: &str,
    charge_id: &str,
    now: i64,
) -> Result<(), String> {
    let caller_idx = find_player_idx(state, caller_seat)?;
    if let Some(charge) = state.players[caller_idx]
        .force_bulk_charges
        .iter_mut()
        .find(|c| c.id == charge_id)
    {
        charge.used = true;
    }
    let charge_source = state.players[caller_idx]
        .force_bulk_charges
        .iter()
        .find(|c| c.id == charge_id)
        .map(|c| c.source_project.clone())
        .unwrap_or_default();
    let owner_idx = find_player_idx(state, owner_seat)?;
    let target = state.players[owner_idx]
        .submitted
        .iter()
        .find(|s| s.id == submission_id)
        .cloned()
        .ok_or_else(|| "対象となる企画が見つかりません。".to_string())?;
    state.players[owner_idx]
        .submitted
        .retain(|item| item.id != target.id);
    let caller_idx = find_player_idx(state, caller_seat)?;
    state.players[caller_idx]
        .hand
        .push(GameCard::Project(target.project.clone()));
    for material in &target.materials {
        state.players[caller_idx].hand.push(material.clone());
    }
    let caller_name = state.players[caller_idx].name.clone();
    let owner_name = state.players[owner_idx].name.clone();
    push_log(
        state,
        format!(
            "強制BALKU発動。{}は「{}」を使い、{}の「{}」を強制違法建築として接収。",
            caller_name, charge_source, owner_name, target.project.name
        ),
        LogTone::Danger,
        now,
    );
    Ok(())
}

/// 行動を適用する（原本 applyGameAction）。状態は変更せず新しい状態を返す。
/// 処理順は原本どおり: 入札・BALKU・強制BALKU（手番外可）→ 手番確認 →
/// ターン終了 → 購入 → 売却 → 行動権確認 → 提出。
pub fn apply_action(
    state: &RoomGameState,
    seat: i64,
    action: &GameAction,
    now: i64,
    rng: Rng,
) -> Result<RoomGameState, String> {
    let mut next = state.clone();
    let actor_idx = find_player_idx(&next, seat)?;

    // 手番外でもできる行動（入札・BALKU・強制BALKU）
    match action {
        GameAction::Bid { amount } => {
            let Some(auction) = &next.auction else {
                return Err("進行中の自動オークションはありません。".to_string());
            };
            if *amount <= auction.highest_bid || *amount > next.players[actor_idx].coins {
                return Err("入札額は現在額より高く、保有コイン以下にしてください。".to_string());
            }
            let card_name = auction.card.name().to_string();
            if let Some(auction) = next.auction.as_mut() {
                auction.highest_bid = *amount;
                auction.highest_bidder_seat = Some(seat);
                auction.deadline_at = now + AUCTION_LIMIT_MS;
            }
            let actor_name = next.players[actor_idx].name.clone();
            push_log(
                &mut next,
                format!(
                    "{}が市場の「{}」に{}コインで入札。期限を15秒へ延長。",
                    actor_name, card_name, amount
                ),
                LogTone::Warning,
                now,
            );
            return Ok(next);
        }
        GameAction::BulkCall {
            target_seat,
            submission_id,
        } => {
            if next.phase != Phase::Active {
                return Err("BALKUできるのは対戦中のみです。".to_string());
            }
            let owner_idx = find_player_idx(&next, *target_seat)?;
            if next.players[owner_idx].seat == seat {
                return Err("自分の企画にはBALKUできません。".to_string());
            }
            if !next.players[owner_idx]
                .submitted
                .iter()
                .any(|item| &item.id == submission_id)
            {
                return Err("対象となる企画が見つかりません。".to_string());
            }
            resolve_bulk(&mut next, seat, *target_seat, submission_id, now, rng)?;
            return Ok(next);
        }
        GameAction::ForceBulk {
            charge_id,
            target_seat,
            submission_id,
        } => {
            if next.phase != Phase::Active {
                return Err("強制BALKUできるのは対戦中のみです。".to_string());
            }
            if !next.players[actor_idx]
                .force_bulk_charges
                .iter()
                .any(|charge| &charge.id == charge_id && !charge.used)
            {
                return Err("使用可能な強制BALKU権がありません。".to_string());
            }
            let owner_idx = find_player_idx(&next, *target_seat)?;
            if next.players[owner_idx].seat == seat {
                return Err("自分の企画には強制BALKUできません。".to_string());
            }
            if !next.players[owner_idx]
                .submitted
                .iter()
                .any(|item| &item.id == submission_id)
            {
                return Err("対象となる企画が見つかりません。".to_string());
            }
            resolve_force_bulk(&mut next, seat, *target_seat, submission_id, charge_id, now)?;
            return Ok(next);
        }
        _ => {}
    }

    assert_active_turn(&next, seat)?;
    let actor_idx = find_player_idx(&next, seat)?;

    match action {
        GameAction::EndTurn => {
            if next.players[actor_idx].action_used {
                return Err("行動後は自動で次の施工者へ移ります。".to_string());
            }
            let actor_name = next.players[actor_idx].name.clone();
            push_log(
                &mut next,
                format!("{}は行動権を残してターンを終了。", actor_name),
                LogTone::Neutral,
                now,
            );
            advance_turn(&mut next, now, rng)?;
            Ok(next)
        }
        // 調達市場の購入は手番を消費しない（コインの限り何度でも買える）
        GameAction::BuyMaterial { material } => {
            let price = get_market_price(*material);
            if next.players[actor_idx].coins < price {
                return Err(format!(
                    "{}の直接調達には{}コイン必要です。",
                    material.as_str(),
                    price
                ));
            }
            next.players[actor_idx].coins -= price;
            let id = next_id(&mut next, "market");
            let card = make_material(id, *material);
            let actor_name = next.players[actor_idx].name.clone();
            next.players[actor_idx].hand.push(card);
            push_log(
                &mut next,
                format!(
                    "{}は調達市場から「{}」を{}コインで直接獲得。",
                    actor_name,
                    material.as_str(),
                    price
                ),
                LogTone::Good,
                now,
            );
            Ok(next)
        }
        // 売却は手番を消費しない
        GameAction::SellCards { card_ids } => {
            let mut ids: Vec<&str> = Vec::new();
            for id in card_ids {
                if !ids.contains(&id.as_str()) {
                    ids.push(id.as_str());
                }
            }
            if ids.is_empty() {
                return Err("売却するカードを1枚以上選択してください。".to_string());
            }
            let cards: Vec<GameCard> = next.players[actor_idx]
                .hand
                .iter()
                .filter(|card| ids.contains(&card.id()))
                .cloned()
                .collect();
            if cards.len() != ids.len() {
                return Err("売却できるのは手札にあるカードのみです。".to_string());
            }
            next.players[actor_idx]
                .hand
                .retain(|card| !ids.contains(&card.id()));
            let sold = cards.len() as i64;
            next.players[actor_idx].coins += sold;
            let actor_name = next.players[actor_idx].name.clone();
            push_log(
                &mut next,
                format!(
                    "{}はカード {} 枚を売却し、{}コインを獲得。",
                    actor_name, sold, sold
                ),
                LogTone::Good,
                now,
            );
            Ok(next)
        }
        GameAction::Submit {
            project_id,
            material_ids,
            face_up,
            target_seat,
        } => {
            if next.players[actor_idx].action_used {
                return Err("今ターンの行動権は使用済みです。".to_string());
            }
            let project = next.players[actor_idx]
                .hand
                .iter()
                .find_map(|card| match card.as_project() {
                    Some(p) if &p.id == project_id => Some(p.clone()),
                    _ => None,
                })
                .ok_or_else(|| "提出する企画カードを選択してください。".to_string())?;
            if is_targeted_effect(project.effect.effect_type) && target_seat.is_none() {
                return Err("この企画は対象となる他社を選択してください。".to_string());
            }
            if *target_seat == Some(seat) {
                return Err("自分自身を効果対象にはできません。".to_string());
            }
            // 添付素材は「素材カードかつ ID が指定集合にある」ものだけ。
            // 指定に無い・重複・素材以外は原本どおり無言で落ちる（手札からは
            // ID 指定されたカードが企画と一緒に抜ける）。
            let materials: Vec<GameCard> = next.players[actor_idx]
                .hand
                .iter()
                .filter(|card| {
                    card.as_material().is_some() && material_ids.iter().any(|id| id == card.id())
                })
                .cloned()
                .collect();
            next.players[actor_idx].hand.retain(|card| {
                card.id() != project_id.as_str() && !material_ids.iter().any(|id| id == card.id())
            });
            let legal = is_legal_submission(&project, &materials);
            let submission_id = next_id(&mut next, "sub");
            let submission = Submission {
                id: submission_id.clone(),
                project: project.clone(),
                materials,
                face_up: *face_up,
                legal,
                effect_activated: false,
                effect_target_seat: *target_seat,
            };
            let material_count = submission.materials.len();
            next.players[actor_idx].submitted.push(submission);
            next.players[actor_idx].action_used = true;
            let actor_name = next.players[actor_idx].name.clone();
            push_log(
                &mut next,
                if *face_up {
                    format!(
                        "{}が公開で「{}」を完成。添付素材 {}枚。",
                        actor_name, project.name, material_count
                    )
                } else {
                    format!(
                        "{}が伏せ企画を完成。添付素材 {}枚。",
                        actor_name, material_count
                    )
                },
                if *face_up {
                    LogTone::Good
                } else {
                    LogTone::Warning
                },
                now,
            );
            if *face_up && legal {
                activate_effect(&mut next, seat, &submission_id, "公開提出", now, rng)?;
            }
            if *face_up && !legal {
                push_log(
                    &mut next,
                    format!("「{}」は素材不足。BALKUの対象になります。", project.name),
                    LogTone::Danger,
                    now,
                );
            }
            finish_action_and_advance(&mut next, now, rng)?;
            Ok(next)
        }
        GameAction::BulkCall { .. } | GameAction::ForceBulk { .. } | GameAction::Bid { .. } => {
            unreachable!("上で処理済み")
        }
    }
}

/// 退出処理（原本 removePlayerFromState）。
/// ロビー時は配列から削除して seat を振り直し、対戦中は脱落扱いにして
/// 残り1社以下なら即座に終了判定する。
pub fn remove_player_from_state(
    state: &RoomGameState,
    player_seat: i64,
    now: i64,
    rng: Rng,
) -> Result<RoomGameState, String> {
    let mut next = state.clone();
    let player_index = next
        .players
        .iter()
        .position(|p| p.seat == player_seat)
        .ok_or_else(|| "プレイヤーが見つかりません。".to_string())?;
    let player_name = next.players[player_index].name.clone();

    if next.phase == Phase::Lobby {
        next.players.remove(player_index);
        for (index, player) in next.players.iter_mut().enumerate() {
            player.seat = index as i64;
        }
        push_log(
            &mut next,
            format!("{}が退出しました。", player_name),
            LogTone::Warning,
            now,
        );
        return Ok(next);
    }

    next.players[player_index].eliminated = true;
    next.players[player_index].hand = Vec::new();
    next.players[player_index].submitted = Vec::new();

    let was_active = next.active_seat == player_seat;
    let active_players: Vec<String> = next
        .players
        .iter()
        .filter(|p| !p.eliminated)
        .map(|p| p.name.clone())
        .collect();

    if active_players.len() <= 1 && next.phase == Phase::Active {
        finish_by_score(&mut next, now)?;
        push_log(
            &mut next,
            format!(
                "{}が退出。{}",
                player_name,
                if active_players.len() == 1 {
                    format!("残り1社で{}の勝利。", active_players[0])
                } else {
                    "全社脱落で対戦終了。".to_string()
                }
            ),
            LogTone::Danger,
            now,
        );
        return Ok(next);
    }

    if was_active && next.phase == Phase::Active {
        push_log(
            &mut next,
            format!("{}が退出し、ターンをスキップ。", player_name),
            LogTone::Danger,
            now,
        );
        advance_turn(&mut next, now, rng)?;
    } else {
        push_log(
            &mut next,
            format!("{}が退出し、脱落しました。", player_name),
            LogTone::Danger,
            now,
        );
    }
    Ok(next)
}

/// JSON 値から GameAction を解釈する（原本 parseAction）。解釈できなければ None。
pub fn parse_action(value: &Value) -> Option<GameAction> {
    let obj = value.as_object()?;
    let action_type = obj.get("type")?.as_str()?;
    match action_type {
        "submit" => {
            let project_id = obj.get("projectId")?.as_str()?.to_string();
            let material_ids: Vec<String> = obj
                .get("materialIds")?
                .as_array()?
                .iter()
                .map(|v| v.as_str().map(str::to_string))
                .collect::<Option<Vec<_>>>()?;
            let face_up = obj.get("faceUp")?.as_bool()?;
            let target_seat = match obj.get("targetSeat") {
                None | Some(Value::Null) => None,
                Some(v) => Some(v.as_i64()?),
            };
            Some(GameAction::Submit {
                project_id,
                material_ids,
                face_up,
                target_seat,
            })
        }
        "buyMaterial" => {
            let material = MaterialKind::from_name(obj.get("material")?.as_str()?)?;
            Some(GameAction::BuyMaterial { material })
        }
        "sellCards" => {
            let card_ids: Vec<String> = obj
                .get("cardIds")?
                .as_array()?
                .iter()
                .map(|v| v.as_str().map(str::to_string))
                .collect::<Option<Vec<_>>>()?;
            Some(GameAction::SellCards { card_ids })
        }
        "bid" => {
            let amount = obj.get("amount")?.as_i64()?;
            Some(GameAction::Bid { amount })
        }
        "bulkCall" => Some(GameAction::BulkCall {
            target_seat: obj.get("targetSeat")?.as_i64()?,
            submission_id: obj.get("submissionId")?.as_str()?.to_string(),
        }),
        "forceBulk" => Some(GameAction::ForceBulk {
            charge_id: obj.get("chargeId")?.as_str()?.to_string(),
            target_seat: obj.get("targetSeat")?.as_i64()?,
            submission_id: obj.get("submissionId")?.as_str()?.to_string(),
        }),
        "endTurn" => Some(GameAction::EndTurn),
        _ => None,
    }
}

// ---------------------------------------------------------------- 閲覧用スナップショット

fn submission_view(submission: &Submission, viewer_seat: i64, owner_seat: i64) -> Value {
    let visible = submission.face_up || owner_seat == viewer_seat;
    let mut value = serde_json::to_value(submission).expect("submission serializes");
    let map = value.as_object_mut().expect("submission is an object");
    map.insert(
        "materialCount".to_string(),
        json!(submission.materials.len()),
    );
    if !visible {
        // 伏せ企画は原本どおり、企画名・点数・条件・効果と legal/発動状態を隠す
        // （id・kind・immediate・effectTargetSeat は原本の spread で残る）。
        let mut project = serde_json::to_value(&submission.project).expect("project serializes");
        let project_map = project.as_object_mut().expect("project is an object");
        project_map.insert("name".to_string(), json!("非開示企画"));
        project_map.insert("points".to_string(), json!(0));
        project_map.insert("requirements".to_string(), json!({}));
        project_map.insert(
            "effect".to_string(),
            json!({ "type": "coins", "amount": 0, "label": "BALKUで開示" }),
        );
        map.insert("project".to_string(), project);
        map.insert("materials".to_string(), json!([]));
        map.insert("legal".to_string(), json!(false));
        map.insert("effectActivated".to_string(), json!(false));
    }
    value
}

/// 閲覧者向けスナップショット（原本 snapshotFor）。状態全体から山札の中身を
/// 抜き（deckCount のみ）、他人の手札は空＋枚数、伏せ企画は秘匿表示にする。
pub fn snapshot_for(state: &RoomGameState, viewer_seat: i64) -> Value {
    let mut value = serde_json::to_value(state).expect("state serializes");
    let map = value.as_object_mut().expect("state is an object");
    map.remove("deck");
    map.insert("deckCount".to_string(), json!(state.deck.len()));
    let players: Vec<Value> = state
        .players
        .iter()
        .map(|player| {
            let mut player_value = serde_json::to_value(player).expect("player serializes");
            let player_map = player_value.as_object_mut().expect("player is an object");
            player_map.insert(
                "hand".to_string(),
                if player.seat == viewer_seat {
                    serde_json::to_value(&player.hand).expect("hand serializes")
                } else {
                    json!([])
                },
            );
            player_map.insert("handCount".to_string(), json!(player.hand.len()));
            let submitted: Vec<Value> = player
                .submitted
                .iter()
                .map(|s| submission_view(s, viewer_seat, player.seat))
                .collect();
            player_map.insert("submitted".to_string(), Value::Array(submitted));
            player_value
        })
        .collect();
    map.insert("players".to_string(), Value::Array(players));
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seq_rng(values: Vec<f64>) -> impl FnMut() -> f64 {
        let mut index = 0;
        move || {
            let value = values.get(index).copied().unwrap_or(0.0);
            index += 1;
            value
        }
    }

    fn started_state() -> RoomGameState {
        let mut rng = seq_rng(vec![0.42; 4096]);
        let lobby = create_lobby_state("ホスト");
        let lobby = add_lobby_player(&lobby, "ゲスト", 0).unwrap();
        start_game(&lobby, 1_000, &mut rng).unwrap()
    }

    #[test]
    fn deck_is_fixed_size_per_player() {
        let state = started_state();
        assert_eq!(state.deck_initial_count, 72);
        assert_eq!(state.players.len(), 2);
        for player in &state.players {
            assert_eq!(player.hand.len(), 8);
            assert_eq!(player.coins, 3);
        }
        assert_eq!(state.deck.len(), 72 - 16);
        assert_eq!(state.phase, Phase::Active);
        assert_eq!(state.active_seat, 0);
    }

    #[test]
    fn lobby_rejects_fifth_player() {
        let mut state = create_lobby_state("a");
        for name in ["b", "c", "d"] {
            state = add_lobby_player(&state, name, 0).unwrap();
        }
        assert!(add_lobby_player(&state, "e", 0).is_err());
    }

    #[test]
    fn start_requires_two_players() {
        let state = create_lobby_state("a");
        let mut rng = seq_rng(vec![0.0; 8]);
        let err = start_game(&state, 0, &mut rng).unwrap_err();
        assert_eq!(err, "開始には2人以上の参加者が必要です。");
    }

    #[test]
    fn legal_submission_detection() {
        let plan = make_project(
            "テスト",
            1,
            req(&[(MaterialKind::Wood, 2)]),
            EffectType::Coins,
            1,
            "label",
            false,
            None,
        );
        let wood = make_material("m1".into(), MaterialKind::Wood);
        let steel = make_material("m2".into(), MaterialKind::Steel);
        assert!(!is_legal_submission(&plan, std::slice::from_ref(&wood)));
        assert!(is_legal_submission(&plan, &[wood.clone(), wood.clone()]));
        assert!(!is_legal_submission(&plan, &[steel]));
    }

    #[test]
    fn snapshot_hides_other_hands() {
        let state = started_state();
        let view = snapshot_for(&state, 0);
        let players = view["players"].as_array().unwrap();
        assert_eq!(players[0]["hand"].as_array().unwrap().len(), 8);
        assert_eq!(players[1]["hand"].as_array().unwrap().len(), 0);
        assert_eq!(players[1]["handCount"], json!(8));
    }

    #[test]
    fn buy_material_spends_coins() {
        let state = started_state();
        let mut rng = seq_rng(vec![0.0; 8]);
        let next = apply_action(
            &state,
            0,
            &GameAction::BuyMaterial {
                material: MaterialKind::Garbage,
            },
            2_000,
            &mut rng,
        )
        .unwrap();
        assert_eq!(next.players[0].coins, 2);
        assert_eq!(next.players[0].hand.len(), 9);
    }

    #[test]
    fn out_of_turn_action_is_rejected() {
        let state = started_state();
        let mut rng = seq_rng(vec![0.0; 8]);
        let err = apply_action(&state, 1, &GameAction::EndTurn, 2_000, &mut rng).unwrap_err();
        assert_eq!(err, "いまはあなたの施工ターンではありません。");
    }

    #[test]
    fn bulk_call_on_illegal_submission_seizes_cards() {
        let mut state = started_state();
        // プレイヤー1に違法な伏せ提出を作る（素材なしで木材3を要求する企画）。
        let project = make_project(
            "偽装企画",
            3,
            req(&[(MaterialKind::Wood, 3)]),
            EffectType::Coins,
            1,
            "label",
            false,
            None,
        );
        state.players[1].hand = vec![GameCard::Project(project.clone())];
        state.players[1].submitted = vec![Submission {
            id: "sub-x".into(),
            project,
            materials: vec![],
            face_up: false,
            legal: false,
            effect_activated: false,
            effect_target_seat: None,
        }];
        let mut rng = seq_rng(vec![0.0; 8]);
        let next = apply_action(
            &state,
            0,
            &GameAction::BulkCall {
                target_seat: 1,
                submission_id: "sub-x".into(),
            },
            3_000,
            &mut rng,
        )
        .unwrap();
        assert!(next.players[1].submitted.is_empty());
        assert!(next.players[0]
            .hand
            .iter()
            .any(|c| c.as_project().is_some_and(|p| p.name == "偽装企画")));
    }

    #[test]
    fn parse_action_variants() {
        assert!(matches!(
            parse_action(&json!({"type": "endTurn"})),
            Some(GameAction::EndTurn)
        ));
        assert!(matches!(
            parse_action(&json!({"type": "buyMaterial", "material": "木材"})),
            Some(GameAction::BuyMaterial {
                material: MaterialKind::Wood
            })
        ));
        assert!(parse_action(&json!({"type": "unknown"})).is_none());
        assert!(parse_action(&json!({"type": "bid", "amount": "x"})).is_none());
    }

    #[test]
    fn market_prices_match_original() {
        assert_eq!(get_market_price(MaterialKind::Wood), 5);
        assert_eq!(get_market_price(MaterialKind::Alloy), 7);
        assert_eq!(get_market_price(MaterialKind::Superconductor), 10);
        assert_eq!(get_market_price(MaterialKind::Garbage), 1);
    }
}
