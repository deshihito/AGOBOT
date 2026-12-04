//! LLL の 3v3 ターン制バトルエンジン（仕様 §4）。
//!
//! 原本: deshihito/BOT web/lib/lll/lll-battle.ts
//! 戦術カード定義は原本 lib/lll/lll-tactics.ts、逐次再生
//! （lib/lll/lll-playback.ts）はクライアント専用の表示ロジックのため
//! サーバー側では扱わない（イベント列の表示用メタはこちらで付ける）。
//! seeded PRNG で決定的に進行する純粋ロジック。

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::lll_game::{
    affinity_multiplier, battle_field, detect_elemental_reaction, effective_stats,
    evaluate_party_resonance, resonance_burst_info, BattleFieldId, ElementalReactionId, LllCard,
    LllElement, LllSkillKind, LllTier, LllTraitKind, PartyResonance,
};

/* --- 基本型 --- */

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BattleStatusKind {
    Burn,
    Stun,
    GuardBreak,
    Overdrive,
}

impl BattleStatusKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            BattleStatusKind::Burn => "burn",
            BattleStatusKind::Stun => "stun",
            BattleStatusKind::GuardBreak => "guard_break",
            BattleStatusKind::Overdrive => "overdrive",
        }
    }
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "burn" => Some(BattleStatusKind::Burn),
            "stun" => Some(BattleStatusKind::Stun),
            "guard_break" => Some(BattleStatusKind::GuardBreak),
            "overdrive" => Some(BattleStatusKind::Overdrive),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Player,
    Cpu,
}

impl Side {
    pub fn as_str(&self) -> &'static str {
        match self {
            Side::Player => "player",
            Side::Cpu => "cpu",
        }
    }
    pub fn other(&self) -> Side {
        match self {
            Side::Player => Side::Cpu,
            Side::Cpu => Side::Player,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BattleStatus {
    pub kind: BattleStatusKind,
    pub turns: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BattleActor {
    pub key: String,
    pub side: Side,
    pub card_id: String,
    pub name: String,
    pub element: LllElement,
    pub tier: LllTier,
    pub level: i64,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub glyph: Option<String>,
    #[serde(
        rename = "imageDataUrl",
        skip_serializing_if = "Option::is_none",
        default
    )]
    pub image_data_url: Option<String>,
    pub max_hp: i64,
    pub hp: i64,
    pub atk: i64,
    pub def: i64,
    pub spd: i64,
    pub skills: Vec<super::lll_game::LllSkill>,
    #[serde(rename = "trait")]
    pub trait_: super::lll_game::LllTrait,
    pub cooldowns: [i64; 2],
    pub statuses: Vec<BattleStatus>,
    pub shield: i64,
    pub defending: bool,
    pub alive: bool,
    #[serde(
        rename = "limitBreak",
        skip_serializing_if = "Option::is_none",
        default
    )]
    pub limit_break: Option<i64>,
    #[serde(rename = "buffTurns", skip_serializing_if = "Option::is_none", default)]
    pub buff_turns: Option<i64>,
    #[serde(rename = "buffMult", skip_serializing_if = "Option::is_none", default)]
    pub buff_mult: Option<f64>,
    #[serde(
        rename = "counterStance",
        skip_serializing_if = "Option::is_none",
        default
    )]
    pub counter_stance: Option<i64>,
}

/// 戦術カード効果プリミティブ（原本 TacticEffect。k が判別子の JSON 値）。
pub type TacticEffect = Value;
/// 連鎖条件・プレイ条件（原本 TacticCond。k が判別子の JSON 値）。
pub type TacticCond = Value;

#[derive(Debug, Clone, PartialEq)]
pub struct TacticReserve {
    pub trigger: String,
    pub min_power: Option<i64>,
    pub amount: Option<i64>,
    pub effects: Vec<TacticEffect>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TacticChain {
    pub cond: TacticCond,
    pub effects: Vec<TacticEffect>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TacticCardDef {
    pub id: String,
    pub set_id: String,
    pub name: String,
    pub cost: i64,
    pub tags: Vec<String>,
    pub requires: Option<TacticCond>,
    pub effects: Vec<TacticEffect>,
    pub chain: Option<TacticChain>,
    pub reserve: Option<TacticReserve>,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TacticSideState {
    pub deck: Vec<String>,
    pub hand: Vec<String>,
    pub discard: Vec<String>,
    pub tp: i64,
    pub reserves: Vec<String>,
    pub last_played_effects: Option<Vec<TacticEffect>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TacticTurnEvents {
    pub actor_key: String,
    pub side: Side,
    pub dmg_count: i64,
    pub statuses_applied: Vec<BattleStatusKind>,
    pub tags_played: Vec<String>,
    pub cards_played: i64,
    pub tp_used: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TacticStackItem {
    pub depth: i64,
    pub side: Side,
    pub linked_key: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub attacker_key: Option<String>,
    pub label: String,
    pub effects: Vec<TacticEffect>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TacticsState {
    pub player: TacticSideState,
    pub cpu: TacticSideState,
    pub turn: TacticTurnEvents,
    pub stack: Vec<TacticStackItem>,
    pub effect_depth: i64,
}

impl TacticsState {
    pub fn side_mut(&mut self, side: Side) -> &mut TacticSideState {
        match side {
            Side::Player => &mut self.player,
            Side::Cpu => &mut self.cpu,
        }
    }
    pub fn side_ref(&self, side: Side) -> &TacticSideState {
        match side {
            Side::Player => &self.player,
            Side::Cpu => &self.cpu,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BattleEvent {
    #[serde(rename = "type")]
    pub type_: String,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub actor_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub target_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub amount: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub hp_after: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub shield_after: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub affinity: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub status_kind: Option<BattleStatusKind>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub remove_status_kind: Option<BattleStatusKind>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub reaction_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub burst: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub element: Option<LllElement>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub skill_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub skill_power: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub cut_in: Option<bool>,
}

impl BattleEvent {
    pub fn new(type_: &str, text: String) -> Self {
        Self {
            type_: type_.to_string(),
            text,
            actor_key: None,
            target_key: None,
            amount: None,
            hp_after: None,
            shield_after: None,
            affinity: None,
            status_kind: None,
            remove_status_kind: None,
            reaction_name: None,
            burst: None,
            element: None,
            skill_name: None,
            skill_power: None,
            cut_in: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SidePair<T> {
    pub player: T,
    pub cpu: T,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BattleState {
    pub id: String,
    pub tier_index: i64,
    pub round: i64,
    pub actors: Vec<BattleActor>,
    pub queue: Vec<String>,
    pub queue_pos: usize,
    pub phase: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub winner: Option<String>,
    pub log: Vec<BattleEvent>,
    pub seed: u32,
    pub rng_state: u32,
    pub turn_count: i64,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub tactics: Option<TacticsState>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub mode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub floor: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub rival_name: Option<String>,
    #[serde(rename = "fieldId", skip_serializing_if = "Option::is_none", default)]
    pub field_id: Option<BattleFieldId>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub resonance: Option<SidePair<PartyResonance>>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub relics: Option<SidePair<Vec<String>>>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub burst: Option<SidePair<i64>>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ActionSkill {
    Skill(usize),
    Basic,
    Defend,
    Burst,
}

impl Serialize for ActionSkill {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            ActionSkill::Skill(i) => serializer.serialize_i64(*i as i64),
            ActionSkill::Basic => serializer.serialize_str("basic"),
            ActionSkill::Defend => serializer.serialize_str("defend"),
            ActionSkill::Burst => serializer.serialize_str("burst"),
        }
    }
}

impl<'de> Deserialize<'de> for ActionSkill {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let v = Value::deserialize(deserializer)?;
        match &v {
            Value::Number(n) if n.as_i64() == Some(0) => Ok(ActionSkill::Skill(0)),
            Value::Number(n) if n.as_i64() == Some(1) => Ok(ActionSkill::Skill(1)),
            Value::String(s) if s == "basic" => Ok(ActionSkill::Basic),
            Value::String(s) if s == "defend" => Ok(ActionSkill::Defend),
            Value::String(s) if s == "burst" => Ok(ActionSkill::Burst),
            _ => Err(serde::de::Error::custom("invalid skill")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerAction {
    pub skill: ActionSkill,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub target_key: Option<String>,
}

/** 通常攻撃の威力（仕様 §4）。 */
pub const BASIC_POWER: i64 = 40;
/** ラウンド上限。到達したら残HP割合で判定する。 */
pub const MAX_ROUNDS: i64 = 30;

pub const TACTIC_INITIAL_HAND: usize = 4;
pub const TACTIC_DRAW_PER_ROUND: usize = 2;
pub const TACTIC_HAND_LIMIT: usize = 8;
pub const TACTIC_TP_PER_ROUND: i64 = 5;
pub const TACTIC_RESERVE_LIMIT: usize = 2;
pub const TACTIC_CHAIN_DEPTH_CAP: i64 = 3;

/* --- seeded PRNG（状態に rngState を持たせて直列化可能にする） --- */

fn next_random(state: &mut BattleState) -> f64 {
    state.rng_state = state.rng_state.wrapping_add(0x6d2b79f5);
    let mut t = state.rng_state;
    t = (t ^ (t >> 15)).wrapping_mul(t | 1);
    t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
    ((t ^ (t >> 14)) as f64) / 4294967296.0
}

/* --- 効果 Value のアクセサ --- */

pub fn eff_k(effect: &TacticEffect) -> &str {
    effect.get("k").and_then(|v| v.as_str()).unwrap_or("")
}

fn eff_i64(effect: &TacticEffect, key: &str) -> i64 {
    effect.get(key).and_then(|v| v.as_i64()).unwrap_or(0)
}

fn eff_f64(effect: &TacticEffect, key: &str) -> f64 {
    effect.get(key).and_then(|v| v.as_f64()).unwrap_or(0.0)
}

fn eff_str<'a>(effect: &'a TacticEffect, key: &str) -> Option<&'a str> {
    effect.get(key).and_then(|v| v.as_str())
}

#[allow(dead_code)]
fn eff_effects(effect: &TacticEffect, key: &str) -> Vec<TacticEffect> {
    effect
        .get(key)
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default()
}

/* --- 戦術カード定義（原本 lib/lll/lll-tactics.ts） --- */

const TACTIC_CARDS_JSON: &str = r##"[
{"id":"A1","setId":"A","name":"追い風の小太刀","cost":0,"tags":["連鎖","攻撃"],"requires":{"k":"dmgThisTurn","n":1},"effects":[{"k":"dmg","power":25}],"chain":{"cond":{"k":"cardsThisTurn","n":2},"effects":[{"k":"draw","n":1}]},"text":"このターンにダメージを与えている場合のみ使用可。威力25。連鎖：このターン2枚目以降なら1枚引く。"},
{"id":"A2","setId":"A","name":"連鎖の火種","cost":1,"tags":["連鎖","状態"],"effects":[{"k":"status","status":"burn"}],"chain":{"cond":{"k":"cardsThisTurn","n":2},"effects":[{"k":"dmg","power":20}]},"text":"敵1体にやけどを付与。連鎖：このターン2枚目以降なら威力20。"},
{"id":"A3","setId":"A","name":"歯車の回転","cost":0,"tags":["連鎖","ドロー"],"requires":{"k":"cardsThisTurn","n":1},"effects":[{"k":"draw","n":1}],"text":"このターンに1枚以上プレイしている場合のみ使用可。1枚引く。"},
{"id":"A4","setId":"A","name":"二度打ち","cost":2,"tags":["連鎖","攻撃"],"effects":[{"k":"dmg","power":30},{"k":"dmg","power":30}],"text":"威力30のダメージを2回。"},
{"id":"A5","setId":"A","name":"勢いの継承","cost":1,"tags":["連鎖","TP"],"effects":[{"k":"tp","n":1}],"chain":{"cond":{"k":"cardsThisTurn","n":3},"effects":[{"k":"tp","n":1}]},"text":"TP+1（同名は1ターン1回まで）。連鎖：このターン3枚目以降ならさらにTP+1。"},
{"id":"A6","setId":"A","name":"連鎖防御網","cost":1,"tags":["連鎖","防御"],"effects":[{"k":"shield","n":40,"target":"linked"}],"chain":{"cond":{"k":"dmgThisTurn","n":1},"effects":[{"k":"shield","n":20,"target":"linked"}]},"text":"行動中の味方にシールド40。連鎖：このターンにダメージを与えていれば追加でシールド20。"},
{"id":"A7","setId":"A","name":"火花の連弾","cost":2,"tags":["連鎖","攻撃"],"requires":{"k":"dmgThisTurn","n":1},"effects":[{"k":"dmg","power":35}],"chain":{"cond":{"k":"cardsThisTurn","n":3},"effects":[{"k":"dmg","power":35}]},"text":"このターンにダメージを与えている場合のみ使用可。威力35。連鎖：このターン3枚目以降ならもう一度威力35。"},
{"id":"A8","setId":"A","name":"小さな歯車","cost":0,"tags":["連鎖","攻撃"],"effects":[{"k":"dmg","power":15}],"chain":{"cond":{"k":"cardsThisTurn","n":1},"effects":[{"k":"draw","n":1}]},"text":"威力15。連鎖：このターン1枚以上プレイしていれば1枚引く。"},
{"id":"A9","setId":"A","name":"増幅歯車","cost":1,"tags":["連鎖","強化"],"effects":[{"k":"buff","mult":1.2,"turns":2}],"chain":{"cond":{"k":"tagThisTurn","tag":"連鎖"},"effects":[{"k":"draw","n":1}]},"text":"行動中の味方のATK×1.2（2ターン）。連鎖：このターン「連鎖」タグを使っていれば1枚引く。"},
{"id":"A10","setId":"A","name":"連鎖の楔","cost":1,"tags":["連鎖","状態"],"effects":[{"k":"status","status":"guard_break"}],"chain":{"cond":{"k":"statusThisTurn","status":"guard_break"},"effects":[{"k":"dmg","power":25}]},"text":"敵1体に防御崩しを付与。連鎖：このターン防御崩しを付与していれば威力25。"},
{"id":"A11","setId":"A","name":"回転加速","cost":2,"tags":["連鎖","ドロー"],"effects":[{"k":"draw","n":2}],"chain":{"cond":{"k":"cardsThisTurn","n":2},"effects":[{"k":"tp","n":1}]},"text":"2枚引く。連鎖：このターン2枚目以降ならTP+1。"},
{"id":"A12","setId":"A","name":"大歯車の噛み合い","cost":2,"tags":["連鎖","攻撃"],"requires":{"k":"cardsThisTurn","n":2},"effects":[{"k":"dmgAll","power":20}],"chain":{"cond":{"k":"cardsThisTurn","n":4},"effects":[{"k":"dmgAll","power":20}]},"text":"このターン2枚以上プレイしている場合のみ使用可。敵全体に威力20。連鎖：4枚目以降ならもう一度全体に威力20。"},
{"id":"B1","setId":"B","name":"残響の一撃","cost":1,"tags":["残響","攻撃"],"effects":[{"k":"dmgEcho","base":15,"per":5,"cap":40}],"text":"威力 = 15＋自分の捨札1枚につき5（上限40）。"},
{"id":"B2","setId":"B","name":"墓標の参照","cost":1,"tags":["残響","ドロー"],"effects":[{"k":"drawEcho","base":1,"bonusAt":5,"bonus":1}],"text":"1枚引く。自分の捨札が5枚以上なら追加で1枚引く。"},
{"id":"B3","setId":"B","name":"残響回復","cost":2,"tags":["残響","回復"],"effects":[{"k":"heal","power":45}],"chain":{"cond":{"k":"discardAtLeast","n":8},"effects":[{"k":"heal","power":30}]},"text":"最も傷ついた味方を回復45。連鎖：自分の捨札8枚以上なら追加で回復30。"},
{"id":"B4","setId":"B","name":"過去の炎","cost":1,"tags":["残響","状態"],"effects":[{"k":"dmgIfStatus","status":"burn","power":40,"elseStatus":"burn"}],"text":"対象がやけど状態なら威力40。そうでなければやけどを付与。"},
{"id":"B5","setId":"B","name":"静かな観測","cost":1,"tags":["残響","ドロー"],"effects":[{"k":"draw","n":1}],"text":"1枚引く。"},
{"id":"B6","setId":"B","name":"手札の残響","cost":0,"tags":["残響","TP"],"requires":{"k":"handAtLeast","n":5},"effects":[{"k":"draw","n":2},{"k":"discardRandom","n":1},{"k":"tp","n":1}],"text":"手札5枚以上の場合のみ使用可。2枚引いて1枚捨て、TP+1（同名は1ターン1回まで）。"},
{"id":"B7","setId":"B","name":"残響の盾","cost":1,"tags":["残響","防御"],"effects":[{"k":"shieldEcho","base":20,"per":5,"cap":60}],"text":"最も傷ついた味方にシールド = 20＋自分の捨札1枚につき5（上限60）。"},
{"id":"B8","setId":"B","name":"血の残響","cost":1,"tags":["残響","攻撃"],"effects":[{"k":"dmgWounded","wounded":45,"normal":20,"pct":0.5}],"text":"味方のいずれかがHP50%未満なら威力45、そうでなければ威力20。"},
{"id":"B9","setId":"B","name":"呼び戻し","cost":2,"tags":["残響","回収"],"effects":[{"k":"recall"}],"chain":{"cond":{"k":"discardAtLeast","n":6},"effects":[{"k":"tp","n":1}]},"text":"自分の捨札から戦術カード1枚（このカード以外）を手札に戻す。連鎖：捨札6枚以上ならTP+1。"},
{"id":"B10","setId":"B","name":"残響連鎖","cost":1,"tags":["残響","複写"],"effects":[{"k":"echoLast"}],"text":"このターン最後に使った自分の戦術カードの攻撃・状態効果を、威力半分で再実行する。前例がなければ1枚引く。"},
{"id":"B11","setId":"B","name":"深い残響","cost":2,"tags":["残響","攻撃"],"requires":{"k":"discardAtLeast","n":4},"effects":[{"k":"dmgAll","power":25}],"text":"自分の捨札4枚以上の場合のみ使用可。敵全体に威力25。"},
{"id":"B12","setId":"B","name":"終末の残響","cost":2,"tags":["残響","攻撃"],"effects":[{"k":"dmg","power":30}],"chain":{"cond":{"k":"discardAtLeast","n":10},"effects":[{"k":"dmg","power":30}]},"text":"威力30。連鎖：自分の捨札10枚以上ならもう一度威力30。"},
{"id":"C1","setId":"C","name":"追撃の矢","cost":0,"tags":["追撃","攻撃"],"requires":{"k":"enemyAnyStatus"},"effects":[{"k":"dmg","power":30,"target":"enemyStatused"}],"text":"状態異常の敵がいる場合のみ使用可。状態異常の敵のうち最もHPが低い相手に威力30。"},
{"id":"C2","setId":"C","name":"痛手への追撃","cost":1,"tags":["追撃","攻撃"],"effects":[{"k":"dmgExecute","power":25,"bonus":25,"pct":0.5}],"text":"威力25。対象のHPが50%未満なら威力が+25。"},
{"id":"C3","setId":"C","name":"反撃の構え","cost":1,"tags":["設置"],"effects":[],"reserve":{"trigger":"allyDamaged","effects":[{"k":"dmgToAttacker","power":30}]},"text":"設置：味方がダメージを受けたら、攻撃者に威力30で反撃する。"},
{"id":"C4","setId":"C","name":"庇う盾","cost":1,"tags":["設置"],"effects":[],"reserve":{"trigger":"allyDamagedReduce","amount":30,"effects":[]},"text":"設置：味方が受ける次のダメージを30軽減する。"},
{"id":"C5","setId":"C","name":"追撃命令","cost":1,"tags":["追撃","攻撃"],"effects":[{"k":"extraAttack","power":40,"killDraw":2}],"text":"行動中の味方が即座に威力40で追加攻撃する。これで敵を倒したら2枚引く。"},
{"id":"C6","setId":"C","name":"状態追撃","cost":1,"tags":["追撃","攻撃"],"effects":[{"k":"dmgPerStatus","base":20,"per":15,"cap":65}],"text":"威力 = 20＋対象の状態異常1種につき15（上限65）。"},
{"id":"C7","setId":"C","name":"逆襲の牙","cost":2,"tags":["設置"],"effects":[],"reserve":{"trigger":"allyDamagedBySkill","minPower":55,"effects":[{"k":"dmgToAttacker","power":50}]},"text":"設置：味方が威力55以上の技でダメージを受けたら、攻撃者に威力50で反撃する。"},
{"id":"C8","setId":"C","name":"追撃の連鎖","cost":0,"tags":["追撃","連鎖","攻撃"],"requires":{"k":"dmgThisTurn","n":2},"effects":[{"k":"dmg","power":25}],"text":"このターンに2回以上ダメージを与えている場合のみ使用可。威力25。"},
{"id":"C9","setId":"C","name":"止めの宣告","cost":2,"tags":["追撃","攻撃"],"effects":[{"k":"dmg","power":35,"onKill":[{"k":"tp","n":2,"exemptTpLimit":true},{"k":"draw","n":1}]}],"text":"威力35。これで敵を倒したらTP+2、1枚引く。"},
{"id":"C10","setId":"C","name":"反撃準備","cost":1,"tags":["追撃","防御"],"effects":[{"k":"draw","n":1},{"k":"stance","reflect":20}],"text":"1枚引く。行動中の味方は、次の被弾1回につき威力20を反射する構えを得る（被弾で消費）。"},
{"id":"C11","setId":"C","name":"追い討ちの雨","cost":2,"tags":["追撃","攻撃"],"effects":[{"k":"dmgAll","power":15},{"k":"dmg","power":25}],"text":"敵全体に威力15、その後で敵1体に威力25。"},
{"id":"C12","setId":"C","name":"最後の反撃","cost":2,"tags":["設置"],"effects":[],"reserve":{"trigger":"allyDeath","effects":[{"k":"dmgAll","power":30},{"k":"draw","n":2}]},"text":"設置：味方が倒れたら、敵全体に威力30、自分は2枚引く。"}
]"##;

fn parse_tactic_cards() -> Vec<TacticCardDef> {
    let raw: Vec<Value> = serde_json::from_str(TACTIC_CARDS_JSON).expect("tactic cards json");
    raw.iter()
        .map(|v| {
            let get_str = |key: &str| {
                v.get(key)
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string()
            };
            TacticCardDef {
                id: get_str("id"),
                set_id: get_str("setId"),
                name: get_str("name"),
                cost: v.get("cost").and_then(|x| x.as_i64()).unwrap_or(0),
                tags: v
                    .get("tags")
                    .and_then(|x| x.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|t| t.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default(),
                requires: v.get("requires").cloned(),
                effects: v
                    .get("effects")
                    .and_then(|x| x.as_array())
                    .cloned()
                    .unwrap_or_default(),
                chain: v.get("chain").map(|c| TacticChain {
                    cond: c.get("cond").cloned().unwrap_or(Value::Null),
                    effects: c
                        .get("effects")
                        .and_then(|x| x.as_array())
                        .cloned()
                        .unwrap_or_default(),
                }),
                reserve: v.get("reserve").map(|r| TacticReserve {
                    trigger: r
                        .get("trigger")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_string(),
                    min_power: r.get("minPower").and_then(|x| x.as_i64()),
                    amount: r.get("amount").and_then(|x| x.as_i64()),
                    effects: r
                        .get("effects")
                        .and_then(|x| x.as_array())
                        .cloned()
                        .unwrap_or_default(),
                }),
                text: get_str("text"),
            }
        })
        .collect()
}

pub fn tactic_cards() -> &'static Vec<TacticCardDef> {
    static CARDS: std::sync::OnceLock<Vec<TacticCardDef>> = std::sync::OnceLock::new();
    CARDS.get_or_init(parse_tactic_cards)
}

pub fn tactic_card_by_id(id: &str) -> Option<&'static TacticCardDef> {
    tactic_cards().iter().find(|c| c.id == id)
}

/// プリセットデッキ定義（原本 TACTIC_DECKS）。(名前, 説明, 枚数表)
pub type TacticDeckDef = (&'static str, &'static str, &'static [(&'static str, i64)]);

pub fn tactic_deck_def(deck_id: &str) -> Option<TacticDeckDef> {
    match deck_id {
        "chain" => Some((
            "連鎖の歯車",
            "切った枚数がそのまま火力に返る連鎖型。まず触るならこれ。",
            &[
                ("A1", 1),
                ("A2", 2),
                ("A3", 3),
                ("A4", 2),
                ("A5", 2),
                ("A6", 1),
                ("A7", 2),
                ("A8", 2),
                ("A9", 2),
                ("A10", 3),
                ("A11", 2),
                ("A12", 1),
                ("B5", 5),
                ("C8", 2),
            ],
        )),
        "echo" => Some((
            "残響",
            "捨札が貯まるほど伸びる蓄積型。後半の伸びで押し返す。",
            &[
                ("B1", 2),
                ("B2", 3),
                ("B3", 1),
                ("B4", 3),
                ("B5", 3),
                ("B6", 2),
                ("B7", 2),
                ("B8", 3),
                ("B9", 2),
                ("B10", 2),
                ("B11", 3),
                ("B12", 1),
                ("A3", 2),
                ("A8", 1),
            ],
        )),
        "pursuit" => Some((
            "追撃と反撃",
            "状態異常への追撃と設置の自動反撃で相手の行動に食らいつく。",
            &[
                ("C1", 1),
                ("C2", 2),
                ("C3", 2),
                ("C4", 2),
                ("C5", 1),
                ("C6", 2),
                ("C7", 1),
                ("C8", 3),
                ("C9", 3),
                ("C10", 3),
                ("C11", 1),
                ("C12", 1),
                ("A1", 2),
                ("B5", 6),
            ],
        )),
        _ => None,
    }
}

pub fn tactic_deck_ids() -> [&'static str; 3] {
    ["chain", "echo", "pursuit"]
}

pub fn tactic_deck_list(deck_id: &str) -> Option<Vec<String>> {
    let (_, _, counts) = tactic_deck_def(deck_id)?;
    let mut out = Vec::new();
    for (card_id, count) in counts {
        for _ in 0..*count {
            out.push(card_id.to_string());
        }
    }
    Some(out)
}

/// ラダー敵の戦術デッキ（仕様 §9 の既定: Tier0〜3は無し、Tier4以上が持つ）。
pub fn enemy_tactic_deck_by_tier(tier_index: i64) -> Option<&'static str> {
    match tier_index {
        4 => Some("chain"),
        5 => Some("echo"),
        6 => Some("pursuit"),
        7 => Some("echo"),
        _ => None,
    }
}

/* --- 地脈・共鳴・遺物・バースト参照ヘルパー --- */

fn battle_field_def(state: &BattleState) -> super::lll_game::BattleFieldDef {
    battle_field(state.field_id.unwrap_or(BattleFieldId::Neutral))
}

fn side_resonance(state: &BattleState, side: Side) -> Option<&PartyResonance> {
    state.resonance.as_ref().map(|r| match side {
        Side::Player => &r.player,
        Side::Cpu => &r.cpu,
    })
}

fn has_relic(state: &BattleState, side: Side, relic_id: &str) -> bool {
    state
        .relics
        .as_ref()
        .map(|r| match side {
            Side::Player => &r.player,
            Side::Cpu => &r.cpu,
        })
        .map(|list| list.iter().any(|id| id == relic_id))
        .unwrap_or(false)
}

fn add_burst(state: &mut BattleState, side: Side, base_delta: i64) {
    if state.burst.is_none() {
        state.burst = Some(SidePair { player: 0, cpu: 0 });
    }
    if base_delta <= 0 {
        return;
    }
    let mut mult = 1.0f64;
    if battle_field_def(state).id == BattleFieldId::GaleCorridor {
        mult *= 1.25;
    }
    if has_relic(state, side, "relic_resonance_bell") {
        mult *= 1.2;
    }
    let burst = state.burst.as_mut().unwrap();
    let slot = match side {
        Side::Player => &mut burst.player,
        Side::Cpu => &mut burst.cpu,
    };
    *slot = (*slot + super::lll_game::js_round(base_delta as f64 * mult)).min(100);
}

/* --- アクター参照・派生ステータス --- */

fn actor_index(state: &BattleState, key: &str) -> Option<usize> {
    state.actors.iter().position(|a| a.key == key)
}

pub fn current_actor(state: &BattleState) -> Option<&BattleActor> {
    if state.phase != "battle" {
        return None;
    }
    let key = state.queue.get(state.queue_pos)?;
    state.actors.iter().find(|a| &a.key == key)
}

fn has_status(actor: &BattleActor, kind: BattleStatusKind) -> bool {
    actor.statuses.iter().any(|s| s.kind == kind)
}

fn add_status(actor: &mut BattleActor, kind: BattleStatusKind, turns: i64) {
    if let Some(existing) = actor.statuses.iter_mut().find(|s| s.kind == kind) {
        existing.turns = existing.turns.max(turns);
    } else {
        actor.statuses.push(BattleStatus { kind, turns });
    }
}

fn remove_status(actor: &mut BattleActor, kind: BattleStatusKind) {
    actor.statuses.retain(|s| s.kind != kind);
}

/// 特性 haste・共鳴・遺物を含めた行動順用の実効 SPD。
fn queue_speed(state: &BattleState, actor: &BattleActor) -> f64 {
    let mut spd = actor.spd as f64;
    if actor.trait_.kind == LllTraitKind::Haste {
        spd *= 1.1;
    }
    spd *= side_resonance(state, actor.side)
        .map(|r| r.spd_mult)
        .unwrap_or(1.0);
    if has_relic(state, actor.side, "relic_gale_feather") {
        spd *= 1.12;
    }
    spd
}

/// 特性 focus と overdrive、戦術カードの強化、共鳴を含めた実効 ATK。
fn effective_atk(state: &BattleState, actor: &BattleActor) -> f64 {
    let mut atk = actor.atk as f64;
    if actor.trait_.kind == LllTraitKind::Focus {
        atk *= 1.1;
    }
    if has_status(actor, BattleStatusKind::Overdrive) {
        atk *= 1.3;
    }
    if actor.buff_turns.unwrap_or(0) > 0 {
        atk *= actor.buff_mult.unwrap_or(1.0);
    }
    atk *= side_resonance(state, actor.side)
        .map(|r| r.atk_mult)
        .unwrap_or(1.0);
    atk
}

/// guard_break・共鳴を含めた実効 DEF。
fn effective_def(state: &BattleState, actor: &BattleActor) -> f64 {
    let mut def = actor.def as f64
        * if has_status(actor, BattleStatusKind::GuardBreak) {
            0.6
        } else {
            1.0
        };
    def *= side_resonance(state, actor.side)
        .map(|r| r.def_mult)
        .unwrap_or(1.0);
    def
}

fn push_log(state: &mut BattleState, event: BattleEvent) {
    state.log.push(event);
}

fn ev(type_: &str, text: String) -> BattleEvent {
    BattleEvent::new(type_, text)
}

/* --- 勝敗 --- */

fn side_alive(state: &BattleState, side: Side) -> bool {
    state.actors.iter().any(|a| a.side == side && a.alive)
}

fn finish_battle(state: &mut BattleState, winner: &str) {
    if state.phase == "finished" {
        return;
    }
    state.phase = "finished".to_string();
    state.winner = Some(winner.to_string());
    let text = if winner == "draw" {
        "引き分けで対戦終了。"
    } else if winner == "player" {
        "敵チームを全滅させた。勝利！"
    } else {
        "自チームが全滅した。敗北。"
    };
    push_log(state, ev("win", text.to_string()));
}

fn check_finish(state: &mut BattleState) -> bool {
    if state.phase == "finished" {
        return true;
    }
    let player_alive = side_alive(state, Side::Player);
    let cpu_alive = side_alive(state, Side::Cpu);
    if !player_alive && !cpu_alive {
        finish_battle(state, "draw");
        return true;
    }
    if !cpu_alive {
        finish_battle(state, "player");
        return true;
    }
    if !player_alive {
        finish_battle(state, "cpu");
        return true;
    }
    false
}

fn finish_by_hp_fraction(state: &mut BattleState) {
    let fraction = |side: Side| -> f64 {
        let mut max = 0i64;
        let mut hp = 0i64;
        for a in state.actors.iter().filter(|a| a.side == side) {
            max += a.max_hp;
            hp += a.hp.max(0);
        }
        if max > 0 {
            hp as f64 / max as f64
        } else {
            0.0
        }
    };
    let player = fraction(Side::Player);
    let cpu = fraction(Side::Cpu);
    push_log(
        state,
        ev(
            "info",
            format!("{MAX_ROUNDS}ラウンド到達。残HP割合で判定する。"),
        ),
    );
    let winner = if player > cpu {
        "player"
    } else if cpu > player {
        "cpu"
    } else {
        "draw"
    };
    finish_battle(state, winner);
}

/* --- 戦術カード: スタックと誘発（高密度化） --- */

struct TriggerItem {
    from_depth: i64,
    side: Side,
    linked_key: String,
    attacker_key: Option<String>,
    label: String,
    effects: Vec<TacticEffect>,
}

fn push_trigger(state: &mut BattleState, item: TriggerItem) {
    if state.tactics.is_none() {
        return;
    }
    let depth = item.from_depth + 1;
    if depth > TACTIC_CHAIN_DEPTH_CAP {
        push_log(
            state,
            ev(
                "info",
                format!("連鎖の上限に達したため「{}」は発動しない。", item.label),
            ),
        );
        return;
    }
    state.tactics.as_mut().unwrap().stack.push(TacticStackItem {
        depth,
        side: item.side,
        linked_key: item.linked_key,
        attacker_key: item.attacker_key,
        label: item.label,
        effects: item.effects,
    });
}

fn drain_stack(state: &mut BattleState) {
    if state.tactics.is_none() {
        return;
    }
    let mut guard = 0;
    loop {
        let item = {
            let tactics = state.tactics.as_mut().unwrap();
            if tactics.stack.is_empty() || guard >= 200 {
                break;
            }
            guard += 1;
            let item = tactics.stack.pop().unwrap();
            tactics.effect_depth = item.depth;
            item
        };
        let mut event = ev("info", format!("{}が発動。", item.label));
        event.actor_key = Some(item.linked_key.clone());
        event.target_key = item.attacker_key.clone();
        push_log(state, event);
        let linked_key = if actor_index(state, &item.linked_key)
            .map(|i| state.actors[i].alive || true)
            .unwrap_or(false)
            && actor_index(state, &item.linked_key).is_some()
        {
            Some(item.linked_key.clone())
        } else {
            // 原本: linked が見つからなければ最もHPの低い生存味方で代替する
            // （actorByKey は死亡者も返すため、通常は linked そのもの）。
            state
                .actors
                .iter()
                .filter(|a| a.side == item.side && a.alive)
                .min_by(|a, b| a.hp.cmp(&b.hp))
                .map(|a| a.key.clone())
        };
        if let Some(linked_key) = linked_key {
            let ctx = TacticCtx {
                side: item.side,
                linked_key,
                attacker_key: item.attacker_key.clone(),
                card_id: None,
            };
            resolve_tactic_effects(state, &item.effects, &ctx);
        }
        if let Some(tactics) = state.tactics.as_mut() {
            tactics.effect_depth = 0;
        }
        if state.phase == "finished" {
            if let Some(tactics) = state.tactics.as_mut() {
                tactics.stack.clear();
            }
            return;
        }
        if check_finish(state) {
            if let Some(tactics) = state.tactics.as_mut() {
                tactics.stack.clear();
            }
            return;
        }
    }
}

/// 設置カードのうち trigger が一致するものを消費し、スタックへ積む。
fn fire_reserves(
    state: &mut BattleState,
    owner_side: Side,
    trigger: &str,
    attacker_key: &str,
    source_power: Option<i64>,
    linked_key: &str,
) {
    if state.tactics.is_none() {
        return;
    }
    let effect_depth = state.tactics.as_ref().unwrap().effect_depth;
    let mut i = state
        .tactics
        .as_ref()
        .unwrap()
        .side_ref(owner_side)
        .reserves
        .len();
    while i > 0 {
        i -= 1;
        let card_id = state
            .tactics
            .as_ref()
            .unwrap()
            .side_ref(owner_side)
            .reserves[i]
            .clone();
        let def = match tactic_card_by_id(&card_id) {
            Some(d) => d,
            None => continue,
        };
        let reserve = match &def.reserve {
            Some(r) => r,
            None => continue,
        };
        if reserve.trigger != trigger {
            continue;
        }
        if trigger == "allyDamagedBySkill"
            && source_power.unwrap_or(0) < reserve.min_power.unwrap_or(55)
        {
            continue;
        }
        let effects: Vec<TacticEffect> = reserve
            .effects
            .iter()
            .map(|effect| {
                if eff_k(effect) == "dmgToAttacker" {
                    let mut e = effect.clone();
                    e["targetKey"] = json!(attacker_key);
                    e
                } else {
                    effect.clone()
                }
            })
            .collect();
        let label = format!("設置「{}」", def.name);
        {
            let side_state = state.tactics.as_mut().unwrap().side_mut(owner_side);
            side_state.reserves.remove(i);
            side_state.discard.push(card_id);
        }
        push_trigger(
            state,
            TriggerItem {
                from_depth: effect_depth,
                side: owner_side,
                linked_key: linked_key.to_string(),
                attacker_key: Some(attacker_key.to_string()),
                label,
                effects,
            },
        );
    }
}

/* --- ダメージ・回復 --- */

fn mark_dead(state: &mut BattleState, target_key: &str) {
    let (already, side) = match actor_index(state, target_key) {
        Some(i) => {
            let a = &state.actors[i];
            if a.hp > 0 || !a.alive {
                return;
            }
            (false, a.side)
        }
        None => return,
    };
    let _ = already;
    let name = {
        let i = actor_index(state, target_key).unwrap();
        let a = &mut state.actors[i];
        a.hp = 0;
        a.alive = false;
        a.shield = 0;
        a.statuses.clear();
        a.defending = false;
        a.counter_stance = Some(0);
        a.name.clone()
    };
    let mut event = ev("death", format!("{name}は倒れた。"));
    event.target_key = Some(target_key.to_string());
    push_log(state, event);
    // 設置 C12（最後の反撃）: 味方の死亡で発動する
    if state.tactics.is_some() {
        let effect_depth = state.tactics.as_ref().unwrap().effect_depth;
        let found = {
            let side_state = state.tactics.as_ref().unwrap().side_ref(side);
            side_state.reserves.iter().position(|card_id| {
                tactic_card_by_id(card_id)
                    .and_then(|d| d.reserve.as_ref())
                    .map(|r| r.trigger == "allyDeath")
                    .unwrap_or(false)
            })
        };
        if let Some(index) = found {
            let card_id = {
                let side_state = state.tactics.as_mut().unwrap().side_mut(side);
                let card_id = side_state.reserves.remove(index);
                side_state.discard.push(card_id.clone());
                card_id
            };
            if let Some(def) = tactic_card_by_id(&card_id) {
                if let Some(reserve) = &def.reserve {
                    let label = format!("設置「{}」", def.name);
                    let effects = reserve.effects.clone();
                    push_trigger(
                        state,
                        TriggerItem {
                            from_depth: effect_depth,
                            side,
                            linked_key: target_key.to_string(),
                            attacker_key: None,
                            label,
                            effects,
                        },
                    );
                }
            }
        }
    }
}

#[derive(Default, Clone, Copy)]
struct DamageOptions {
    allow_reaction: bool,
    allow_vampire: bool,
    no_burst_charge: bool,
}

impl DamageOptions {
    fn normal() -> Self {
        Self {
            allow_reaction: true,
            allow_vampire: true,
            no_burst_charge: false,
        }
    }
    fn no_burst() -> Self {
        Self {
            allow_reaction: true,
            allow_vampire: true,
            no_burst_charge: true,
        }
    }
}

/// ダメージ計算（仕様 §4 + 拡張）。シールドが先に吸収する。
fn deal_damage(
    state: &mut BattleState,
    attacker_key: &str,
    target_key: &str,
    power: i64,
    source_power: Option<i64>,
    options: DamageOptions,
) -> i64 {
    let (ai, ti) = match (
        actor_index(state, attacker_key),
        actor_index(state, target_key),
    ) {
        (Some(a), Some(t)) => (a, t),
        _ => return 0,
    };
    let attacker_element = state.actors[ai].element;
    let attacker_side = state.actors[ai].side;
    let atk = effective_atk(state, &state.actors[ai].clone());
    let def = effective_def(state, &state.actors[ti].clone());
    let random_factor = 0.8 + next_random(state) * 0.4;
    let affinity = affinity_multiplier(attacker_element, state.actors[ti].element);
    let field = battle_field_def(state);
    let field_el_mult = field.element_boost(attacker_element);
    let guard_mult = if state.actors[ti].defending {
        field.guard_mult.unwrap_or(0.5)
    } else {
        1.0
    };
    let mut weak_extra = 1.0f64;
    if affinity > 1.0 {
        weak_extra *= side_resonance(state, attacker_side)
            .map(|r| r.weak_bonus_mult)
            .unwrap_or(1.0);
        weak_extra *= field.weak_bonus_mult.unwrap_or(1.0);
        if has_relic(state, attacker_side, "relic_prism_lens") {
            weak_extra *= 1.15;
        }
    }
    let relic_atk_mult = if has_relic(state, attacker_side, "relic_ember_core") {
        1.08
    } else {
        1.0
    };
    let target_trait_guard = state.actors[ti].trait_.kind == LllTraitKind::Guard;
    let mut damage = (power as f64
        * (atk / (atk + def))
        * random_factor
        * affinity
        * weak_extra
        * field_el_mult
        * relic_atk_mult
        * guard_mult
        * if target_trait_guard { 0.9 } else { 1.0 })
    .floor() as i64;
    damage = damage.max(1);
    // 設置 C4（庇う盾）はダメージ確定前に割り込む唯一の例外。
    if state.tactics.is_some() && state.tactics.as_ref().unwrap().effect_depth == 0 {
        let target_side = state.actors[ti].side;
        let found = {
            let side_state = state.tactics.as_ref().unwrap().side_ref(target_side);
            side_state.reserves.iter().position(|card_id| {
                tactic_card_by_id(card_id)
                    .and_then(|d| d.reserve.as_ref())
                    .map(|r| r.trigger == "allyDamagedReduce")
                    .unwrap_or(false)
            })
        };
        if let Some(index) = found {
            let (card_id, amount, reserve_name) = {
                let def = tactic_card_by_id(
                    &state
                        .tactics
                        .as_ref()
                        .unwrap()
                        .side_ref(target_side)
                        .reserves[index]
                        .clone(),
                )
                .unwrap();
                (
                    state
                        .tactics
                        .as_ref()
                        .unwrap()
                        .side_ref(target_side)
                        .reserves[index]
                        .clone(),
                    def.reserve
                        .as_ref()
                        .map(|r| r.amount.unwrap_or(0))
                        .unwrap_or(0),
                    def.name.clone(),
                )
            };
            {
                let side_state = state.tactics.as_mut().unwrap().side_mut(target_side);
                side_state.reserves.remove(index);
                side_state.discard.push(card_id);
            }
            let reduced = amount.min(damage);
            damage -= reduced;
            let target_name = state.actors[ti].name.clone();
            let mut event = ev(
                "info",
                format!("設置「{reserve_name}」が {target_name}へのダメージを {reduced} 軽減。"),
            );
            event.target_key = Some(target_key.to_string());
            push_log(state, event);
            if damage <= 0 {
                return 0;
            }
        }
    }
    let absorbed = state.actors[ti].shield.min(damage);
    if absorbed > 0 {
        state.actors[ti].shield -= absorbed;
        let shield_after = state.actors[ti].shield;
        let target_name = state.actors[ti].name.clone();
        let mut event = ev(
            "shield",
            format!("{target_name}のシールドが {absorbed} を吸収。"),
        );
        event.actor_key = Some(attacker_key.to_string());
        event.target_key = Some(target_key.to_string());
        event.amount = Some(absorbed);
        event.shield_after = Some(shield_after);
        push_log(state, event);
    }
    let dealt = damage - absorbed;
    state.actors[ti].hp -= dealt;
    {
        let attacker_name = state.actors[ai].name.clone();
        let target_name = state.actors[ti].name.clone();
        let hp_after = state.actors[ti].hp.max(0);
        let mut event = ev(
            "damage",
            format!("{attacker_name}の攻撃。{target_name}に {dealt} ダメージ。"),
        );
        event.actor_key = Some(attacker_key.to_string());
        event.target_key = Some(target_key.to_string());
        event.amount = Some(dealt);
        event.hp_after = Some(hp_after);
        event.affinity = Some(affinity);
        event.element = Some(attacker_element);
        event.skill_power = source_power;
        push_log(state, event);
    }
    if !options.no_burst_charge {
        add_burst(state, attacker_side, if affinity > 1.0 { 18 } else { 10 });
    }
    if dealt > 0 {
        let target_side = state.actors[ti].side;
        add_burst(state, target_side, 7);
    }
    let tactics_hit = match state.tactics.as_ref() {
        Some(t) => t.effect_depth == 0 && attacker_side == t.turn.side && dealt > 0,
        None => false,
    };
    if tactics_hit {
        if let Some(t) = state.tactics.as_mut() {
            t.turn.dmg_count += 1;
        }
    }
    mark_dead(state, target_key);

    // 遺物「紅玉の吸血牙」: 直接攻撃の与ダメ12%吸収
    {
        let a = &state.actors[ai];
        if options.allow_vampire
            && dealt > 0
            && a.alive
            && a.hp < a.max_hp
            && has_relic(state, attacker_side, "relic_vampire_fang")
            && state
                .tactics
                .as_ref()
                .map(|t| t.effect_depth == 0)
                .unwrap_or(true)
        {
            let amount = ((dealt as f64 * 0.12).floor() as i64).max(1);
            heal_actor(
                state,
                attacker_key,
                attacker_key,
                amount,
                Some("紅玉の吸血牙"),
            );
        }
    }

    // 属性反応
    if options.allow_reaction && dealt > 0 {
        let (target_alive, attacker_alive) = (state.actors[ti].alive, state.actors[ai].alive);
        if target_alive && attacker_alive {
            let status_kinds: Vec<&str> = state.actors[ti]
                .statuses
                .iter()
                .map(|s| s.kind.as_str())
                .collect();
            if let Some(reaction) = detect_elemental_reaction(attacker_element, &status_kinds) {
                let reaction = *reaction;
                let mut r_mult = 1.0f64;
                if field.id == BattleFieldId::AbyssMiasma {
                    r_mult *= 1.2;
                }
                if has_relic(state, attacker_side, "relic_prism_lens") {
                    r_mult *= 1.25;
                }
                let raw_bonus = reaction
                    .min_bonus
                    .max((dealt as f64 * reaction.bonus_ratio * r_mult).floor() as i64);
                let required = BattleStatusKind::from_str(reaction.required_status).unwrap();
                if reaction.consumes_status {
                    remove_status(&mut state.actors[ti], required);
                }
                let r_absorbed = state.actors[ti].shield.min(raw_bonus);
                if r_absorbed > 0 {
                    state.actors[ti].shield -= r_absorbed;
                    let shield_after = state.actors[ti].shield;
                    let target_name = state.actors[ti].name.clone();
                    let mut event = ev(
                        "shield",
                        format!("{target_name}のシールドが反応ダメージ {r_absorbed} を吸収。"),
                    );
                    event.actor_key = Some(attacker_key.to_string());
                    event.target_key = Some(target_key.to_string());
                    event.amount = Some(r_absorbed);
                    event.shield_after = Some(shield_after);
                    push_log(state, event);
                }
                let r_dealt = raw_bonus - r_absorbed;
                state.actors[ti].hp -= r_dealt;
                {
                    let target_name = state.actors[ti].name.clone();
                    let hp_after = state.actors[ti].hp.max(0);
                    let mut event = ev(
                        "damage",
                        format!(
                            "属性反応\u{3010}{}\u{3011}！{target_name}に {r_dealt} 追加ダメージ。",
                            reaction.name
                        ),
                    );
                    event.actor_key = Some(attacker_key.to_string());
                    event.target_key = Some(target_key.to_string());
                    event.amount = Some(r_dealt);
                    event.hp_after = Some(hp_after);
                    event.affinity = Some(1.0);
                    event.element = Some(attacker_element);
                    event.reaction_name = Some(reaction.name.to_string());
                    if reaction.consumes_status {
                        event.remove_status_kind = Some(required);
                    }
                    push_log(state, event);
                }
                if !options.no_burst_charge {
                    add_burst(state, attacker_side, 14);
                }
                mark_dead(state, target_key);
                match reaction.id {
                    ElementalReactionId::Spread => {
                        let target_side = state.actors[ti].side;
                        let others: Vec<String> = state
                            .actors
                            .iter()
                            .filter(|a| a.side == target_side && a.key != target_key && a.alive)
                            .map(|a| a.key.clone())
                            .collect();
                        for other_key in others {
                            let oi = actor_index(state, &other_key).unwrap();
                            add_status(&mut state.actors[oi], BattleStatusKind::Burn, 2);
                            let other_name = state.actors[oi].name.clone();
                            let mut event = ev(
                                "status",
                                format!("熱風が拡散し、{other_name}はやけどを負った。"),
                            );
                            event.actor_key = Some(attacker_key.to_string());
                            event.target_key = Some(other_key);
                            event.status_kind = Some(BattleStatusKind::Burn);
                            push_log(state, event);
                        }
                    }
                    ElementalReactionId::Shatter => {
                        if state.actors[ai].alive {
                            let attacker_name = state.actors[ai].name.clone();
                            grant_shield(
                                state,
                                attacker_key,
                                attacker_key,
                                24,
                                Some(format!(
                                    "岩盤粉砕の余波で {attacker_name}にシールドを付与。"
                                )),
                                None,
                            );
                        }
                    }
                    ElementalReactionId::Judgment => {
                        if state.actors[ti].alive {
                            add_status(&mut state.actors[ti], BattleStatusKind::GuardBreak, 2);
                            let target_name = state.actors[ti].name.clone();
                            let mut event = ev(
                                "status",
                                format!("断罪の余波で {target_name}の防御が崩れた。"),
                            );
                            event.actor_key = Some(attacker_key.to_string());
                            event.target_key = Some(target_key.to_string());
                            event.status_kind = Some(BattleStatusKind::GuardBreak);
                            push_log(state, event);
                        }
                    }
                    ElementalReactionId::Overload => {
                        add_burst(state, attacker_side, 18);
                    }
                    ElementalReactionId::Vaporize => {}
                }
            }
        }
    }

    if state.tactics.is_some() {
        if dealt > 0 {
            let (target_alive, attacker_alive) = (state.actors[ti].alive, state.actors[ai].alive);
            if target_alive && attacker_alive {
                let effect_depth = state.tactics.as_ref().unwrap().effect_depth;
                let target_side = state.actors[ti].side;
                if state.actors[ti].trait_.kind == LllTraitKind::Thorns {
                    let trait_name = state.actors[ti].trait_.name.clone();
                    push_trigger(
                        state,
                        TriggerItem {
                            from_depth: effect_depth,
                            side: target_side,
                            linked_key: target_key.to_string(),
                            attacker_key: Some(attacker_key.to_string()),
                            label: format!("{}の特性「{}」", state.actors[ti].name, trait_name),
                            effects: vec![
                                json!({ "k": "dmgDirect", "power": ((dealt as f64 * 0.2).floor() as i64).max(1) }),
                            ],
                        },
                    );
                }
                if state.actors[ti].counter_stance.unwrap_or(0) > 0 {
                    let amount = state.actors[ti].counter_stance.unwrap_or(0);
                    state.actors[ti].counter_stance = Some(0);
                    let target_name = state.actors[ti].name.clone();
                    push_trigger(
                        state,
                        TriggerItem {
                            from_depth: effect_depth,
                            side: target_side,
                            linked_key: target_key.to_string(),
                            attacker_key: Some(attacker_key.to_string()),
                            label: format!("{target_name}の反撃準備"),
                            effects: vec![json!({ "k": "dmgDirect", "power": amount})],
                        },
                    );
                }
                fire_reserves(
                    state,
                    target_side,
                    "allyDamaged",
                    attacker_key,
                    source_power,
                    target_key,
                );
                fire_reserves(
                    state,
                    target_side,
                    "allyDamagedBySkill",
                    attacker_key,
                    source_power,
                    target_key,
                );
            }
        }
        return dealt;
    }
    // 特性 thorns: 生き残った被弾者が与ダメの20%を返す
    if dealt > 0 {
        let (target_alive, target_thorns, attacker_alive) = (
            state.actors[ti].alive,
            state.actors[ti].trait_.kind == LllTraitKind::Thorns,
            state.actors[ai].alive,
        );
        if target_alive && target_thorns && attacker_alive {
            let reflected = ((dealt as f64 * 0.2).floor() as i64).max(1);
            state.actors[ai].hp -= reflected;
            let target_name = state.actors[ti].name.clone();
            let attacker_name = state.actors[ai].name.clone();
            let hp_after = state.actors[ai].hp.max(0);
            let mut event = ev(
                "trait",
                format!("{target_name}の特性で {attacker_name}に {reflected} 反射。"),
            );
            event.actor_key = Some(target_key.to_string());
            event.target_key = Some(attacker_key.to_string());
            event.amount = Some(reflected);
            event.hp_after = Some(hp_after);
            push_log(state, event);
            mark_dead(state, attacker_key);
        }
    }
    dealt
}

fn heal_actor(
    state: &mut BattleState,
    source_key: &str,
    target_key: &str,
    raw_amount: i64,
    label: Option<&str>,
) -> i64 {
    let (si, ti) = match (
        actor_index(state, source_key),
        actor_index(state, target_key),
    ) {
        (Some(s), Some(t)) => (s, t),
        _ => return 0,
    };
    let mult = side_resonance(state, state.actors[si].side)
        .map(|r| r.heal_shield_mult)
        .unwrap_or(1.0)
        * battle_field_def(state).heal_shield_mult.unwrap_or(1.0);
    let amount = ((raw_amount as f64 * mult).floor() as i64).max(1);
    let healed = amount
        .min(state.actors[ti].max_hp - state.actors[ti].hp)
        .max(0);
    state.actors[ti].hp += healed;
    let target_name = state.actors[ti].name.clone();
    let hp_after = state.actors[ti].hp;
    let text = match label {
        Some(label) => format!("{label}により {target_name}のHPが {healed} 回復。"),
        None => format!("{target_name}のHPが {healed} 回復。"),
    };
    let mut event = ev("heal", text);
    event.actor_key = Some(source_key.to_string());
    event.target_key = Some(target_key.to_string());
    event.amount = Some(healed);
    event.hp_after = Some(hp_after);
    push_log(state, event);
    healed
}

fn grant_shield(
    state: &mut BattleState,
    source_key: &str,
    target_key: &str,
    raw_amount: i64,
    text_override: Option<String>,
    extra_element: Option<LllElement>,
) -> i64 {
    let (si, ti) = match (
        actor_index(state, source_key),
        actor_index(state, target_key),
    ) {
        (Some(s), Some(t)) => (s, t),
        _ => return 0,
    };
    let mult = side_resonance(state, state.actors[si].side)
        .map(|r| r.heal_shield_mult)
        .unwrap_or(1.0)
        * battle_field_def(state).heal_shield_mult.unwrap_or(1.0);
    let amount = ((raw_amount as f64 * mult).floor() as i64).max(1);
    state.actors[ti].shield += amount;
    let shield_after = state.actors[ti].shield;
    let target_name = state.actors[ti].name.clone();
    let mut event = ev(
        "shield",
        text_override.unwrap_or_else(|| format!("{target_name}にシールド {amount}。")),
    );
    event.actor_key = Some(source_key.to_string());
    event.target_key = Some(target_key.to_string());
    event.amount = Some(amount);
    event.shield_after = Some(shield_after);
    event.element = extra_element;
    push_log(state, event);
    amount
}

/* --- 行動の実行 --- */

const OFFENSIVE_KINDS: [LllSkillKind; 5] = [
    LllSkillKind::Damage,
    LllSkillKind::Burn,
    LllSkillKind::Stun,
    LllSkillKind::GuardBreak,
    LllSkillKind::Drain,
];

fn default_enemy_target(state: &BattleState, actor_key: &str) -> Option<String> {
    let actor = &state.actors[actor_index(state, actor_key)?];
    let mut candidates: Vec<&BattleActor> = state
        .actors
        .iter()
        .filter(|c| c.side != actor.side && c.alive)
        .collect();
    candidates.sort_by(|a, b| a.hp.cmp(&b.hp).then_with(|| a.key.cmp(&b.key)));
    candidates.first().map(|c| c.key.clone())
}

fn default_ally_target(state: &BattleState, actor_key: &str) -> Option<String> {
    let actor = &state.actors[actor_index(state, actor_key)?];
    let mut candidates: Vec<&BattleActor> = state
        .actors
        .iter()
        .filter(|c| c.side == actor.side && c.alive)
        .collect();
    candidates.sort_by(|a, b| {
        (a.hp as f64 / a.max_hp as f64)
            .partial_cmp(&(b.hp as f64 / b.max_hp as f64))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.key.cmp(&b.key))
    });
    candidates
        .first()
        .map(|c| c.key.clone())
        .or_else(|| Some(actor_key.to_string()))
}

fn resolve_target(
    state: &BattleState,
    actor_key: &str,
    target_key: Option<&str>,
    side: &str,
) -> Result<String, String> {
    let ai = actor_index(state, actor_key).ok_or("対象が見つかりません。")?;
    if let Some(target_key) = target_key {
        let ti = actor_index(state, target_key).ok_or("対象が見つかりません。")?;
        let target = &state.actors[ti];
        if !target.alive {
            return Err("対象が見つかりません。".to_string());
        }
        if side == "enemy" && target.side == state.actors[ai].side {
            return Err("敵を対象にしてください。".to_string());
        }
        if side == "ally" && target.side != state.actors[ai].side {
            return Err("味方を対象にしてください。".to_string());
        }
        return Ok(target_key.to_string());
    }
    let fallback = if side == "enemy" {
        default_enemy_target(state, actor_key)
    } else {
        default_ally_target(state, actor_key)
    };
    fallback.ok_or_else(|| "対象が見つかりません。".to_string())
}

/// 1回の行動（技・通常攻撃・防御・共鳴バースト）を実行する。手番の進行はしない。
fn execute_action(
    state: &mut BattleState,
    actor_key: &str,
    action: &PlayerAction,
) -> Result<(), String> {
    let ai = actor_index(state, actor_key).ok_or("行動できるアクターがいません。")?;
    match &action.skill {
        ActionSkill::Defend => {
            state.actors[ai].defending = true;
            let side = state.actors[ai].side;
            add_burst(state, side, 18);
            let guard_pct = if battle_field_def(state).guard_mult == Some(0.4) {
                "60%軽減"
            } else {
                "半減"
            };
            let name = state.actors[ai].name.clone();
            let mut event = ev(
                "info",
                format!("{name}は防御した。次の自分のターンまで被ダメージ{guard_pct}。"),
            );
            event.actor_key = Some(actor_key.to_string());
            push_log(state, event);
            if has_relic(state, side, "relic_iron_vow") {
                let name = state.actors[ai].name.clone();
                grant_shield(
                    state,
                    actor_key,
                    actor_key,
                    24,
                    Some(format!("黒鉄の誓約印により {name}にシールド付与。")),
                    None,
                );
                add_burst(state, side, 10);
            }
            return Ok(());
        }
        ActionSkill::Burst => {
            let side = state.actors[ai].side;
            let gauge = state
                .burst
                .as_ref()
                .map(|b| match side {
                    Side::Player => b.player,
                    Side::Cpu => b.cpu,
                })
                .unwrap_or(0);
            if gauge < 100 {
                return Err("共鳴バーストがまだ溜まっていません。".to_string());
            }
            if state.burst.is_none() {
                state.burst = Some(SidePair { player: 0, cpu: 0 });
            }
            match side {
                Side::Player => state.burst.as_mut().unwrap().player = 0,
                Side::Cpu => state.burst.as_mut().unwrap().cpu = 0,
            }
            let element = state.actors[ai].element;
            let (burst_name, _) = resonance_burst_info(element);
            let actor_name = state.actors[ai].name.clone();
            let mut event = ev(
                "info",
                format!("{actor_name}の共鳴バースト\u{3010}{burst_name}\u{3011}！"),
            );
            event.actor_key = Some(actor_key.to_string());
            event.element = Some(element);
            event.skill_name = Some(burst_name.to_string());
            event.skill_power = Some(100);
            event.cut_in = Some(true);
            event.burst = Some(true);
            push_log(state, event);
            let enemies: Vec<String> = state
                .actors
                .iter()
                .filter(|a| a.side != side && a.alive)
                .map(|a| a.key.clone())
                .collect();
            let allies: Vec<String> = state
                .actors
                .iter()
                .filter(|a| a.side == side && a.alive)
                .map(|a| a.key.clone())
                .collect();
            match element {
                LllElement::Fire => {
                    for enemy_key in enemies {
                        let ei = actor_index(state, &enemy_key).unwrap();
                        if !state.actors[ei].alive {
                            continue;
                        }
                        deal_damage(
                            state,
                            actor_key,
                            &enemy_key,
                            68,
                            Some(68),
                            DamageOptions::no_burst(),
                        );
                        let ei = actor_index(state, &enemy_key).unwrap();
                        if state.actors[ei].alive {
                            add_status(&mut state.actors[ei], BattleStatusKind::Burn, 2);
                            let name = state.actors[ei].name.clone();
                            let mut event = ev("status", format!("{name}はやけどを負った。"));
                            event.actor_key = Some(actor_key.to_string());
                            event.target_key = Some(enemy_key);
                            event.status_kind = Some(BattleStatusKind::Burn);
                            push_log(state, event);
                        }
                    }
                }
                LllElement::Water => {
                    for enemy_key in &enemies {
                        let ei = actor_index(state, enemy_key).unwrap();
                        if !state.actors[ei].alive {
                            continue;
                        }
                        deal_damage(
                            state,
                            actor_key,
                            enemy_key,
                            52,
                            Some(52),
                            DamageOptions::no_burst(),
                        );
                    }
                    for ally_key in &allies {
                        let ali = actor_index(state, ally_key).unwrap();
                        if !state.actors[ali].alive {
                            continue;
                        }
                        let amount = (state.actors[ali].max_hp as f64 * 0.22).floor() as i64;
                        heal_actor(state, actor_key, ally_key, amount.max(16), None);
                        grant_shield(state, actor_key, ally_key, 20, None, None);
                    }
                }
                LllElement::Wind => {
                    for enemy_key in &enemies {
                        let ei = actor_index(state, enemy_key).unwrap();
                        if !state.actors[ei].alive {
                            continue;
                        }
                        deal_damage(
                            state,
                            actor_key,
                            enemy_key,
                            58,
                            Some(58),
                            DamageOptions::no_burst(),
                        );
                    }
                    if state.tactics.is_some() {
                        draw_tactic_cards(state, side, 2);
                        let mut event =
                            ev("info", "烈風の追い風で戦術カードを2枚引いた。".to_string());
                        event.actor_key = Some(actor_key.to_string());
                        push_log(state, event);
                    }
                }
                LllElement::Earth => {
                    for ally_key in &allies {
                        let ali = actor_index(state, ally_key).unwrap();
                        if !state.actors[ali].alive {
                            continue;
                        }
                        grant_shield(state, actor_key, ally_key, 45, None, None);
                    }
                    for enemy_key in &enemies {
                        let ei = actor_index(state, enemy_key).unwrap();
                        if !state.actors[ei].alive {
                            continue;
                        }
                        deal_damage(
                            state,
                            actor_key,
                            enemy_key,
                            42,
                            Some(42),
                            DamageOptions::no_burst(),
                        );
                    }
                }
                LllElement::Light => {
                    let target =
                        resolve_target(state, actor_key, action.target_key.as_deref(), "enemy")?;
                    deal_damage(
                        state,
                        actor_key,
                        &target,
                        115,
                        Some(115),
                        DamageOptions::no_burst(),
                    );
                    for ally_key in &allies {
                        let ali = actor_index(state, ally_key).unwrap();
                        if !state.actors[ali].alive {
                            continue;
                        }
                        grant_shield(state, actor_key, ally_key, 20, None, None);
                    }
                }
                LllElement::Dark => {
                    let mut total_dealt = 0i64;
                    for enemy_key in &enemies {
                        let ei = actor_index(state, enemy_key).unwrap();
                        if !state.actors[ei].alive {
                            continue;
                        }
                        total_dealt += deal_damage(
                            state,
                            actor_key,
                            enemy_key,
                            64,
                            Some(64),
                            DamageOptions::no_burst(),
                        );
                        let ei = actor_index(state, enemy_key).unwrap();
                        if state.actors[ei].alive {
                            add_status(&mut state.actors[ei], BattleStatusKind::GuardBreak, 2);
                            let name = state.actors[ei].name.clone();
                            let mut event = ev("status", format!("{name}の防御が崩れた。"));
                            event.actor_key = Some(actor_key.to_string());
                            event.target_key = Some(enemy_key.clone());
                            event.status_kind = Some(BattleStatusKind::GuardBreak);
                            push_log(state, event);
                        }
                    }
                    if total_dealt > 0 && state.actors[ai].alive {
                        let amount = (total_dealt as f64 * 0.25).floor() as i64;
                        heal_actor(state, actor_key, actor_key, amount.max(10), None);
                    }
                }
            }
            if state.tactics.is_some() {
                drain_stack(state);
            }
            return Ok(());
        }
        ActionSkill::Basic => {
            let target = resolve_target(state, actor_key, action.target_key.as_deref(), "enemy")?;
            let name = state.actors[ai].name.clone();
            let mut event = ev("info", format!("{name}の通常攻撃。"));
            event.actor_key = Some(actor_key.to_string());
            event.target_key = Some(target.clone());
            push_log(state, event);
            deal_damage(
                state,
                actor_key,
                &target,
                BASIC_POWER,
                Some(BASIC_POWER),
                DamageOptions::normal(),
            );
            if state.tactics.is_some() {
                drain_stack(state);
            }
            return Ok(());
        }
        ActionSkill::Skill(_) => {}
    }
    let skill_index = match action.skill {
        ActionSkill::Skill(i) => i,
        _ => unreachable!(),
    };
    let skill = state.actors[ai]
        .skills
        .get(skill_index)
        .cloned()
        .ok_or("技が見つかりません。")?;
    if state.actors[ai].cooldowns[skill_index] > 0 {
        return Err("この技はクールダウン中です。".to_string());
    }
    state.actors[ai].cooldowns[skill_index] = skill.cooldown;
    let is_cut_in = skill_index == 1 || state.actors[ai].tier == LllTier::Legend;
    let actor_element = state.actors[ai].element;
    let actor_name = state.actors[ai].name.clone();
    let side = state.actors[ai].side;

    match skill.kind {
        LllSkillKind::Heal => {
            let target = resolve_target(state, actor_key, action.target_key.as_deref(), "ally")?;
            let ti = actor_index(state, &target).unwrap();
            let atk = effective_atk(state, &state.actors[ai].clone());
            let def = effective_def(state, &state.actors[ti].clone());
            let amount =
                ((skill.power as f64 * (atk / (atk + def)) * (0.8 + next_random(state) * 0.4))
                    .floor() as i64)
                    .max(1);
            let mut event = ev("info", format!("{actor_name}の「{}」。", skill.name));
            event.actor_key = Some(actor_key.to_string());
            event.target_key = Some(target.clone());
            event.element = Some(actor_element);
            event.skill_name = Some(skill.name.clone());
            event.skill_power = Some(skill.power);
            event.cut_in = Some(is_cut_in);
            push_log(state, event);
            heal_actor(state, actor_key, &target, amount, None);
            add_burst(state, side, 12);
            return Ok(());
        }
        LllSkillKind::Shield => {
            let target = resolve_target(state, actor_key, action.target_key.as_deref(), "ally")?;
            let mult = side_resonance(state, side)
                .map(|r| r.heal_shield_mult)
                .unwrap_or(1.0)
                * battle_field_def(state).heal_shield_mult.unwrap_or(1.0);
            let amount = ((skill.power as f64 * mult).floor() as i64).max(1);
            let ti = actor_index(state, &target).unwrap();
            state.actors[ti].shield += amount;
            let shield_after = state.actors[ti].shield;
            let target_name = state.actors[ti].name.clone();
            let mut event = ev(
                "shield",
                format!(
                    "{actor_name}の「{}」。{target_name}にシールド {amount}。",
                    skill.name
                ),
            );
            event.actor_key = Some(actor_key.to_string());
            event.target_key = Some(target.clone());
            event.amount = Some(amount);
            event.shield_after = Some(shield_after);
            event.element = Some(actor_element);
            event.skill_name = Some(skill.name.clone());
            event.skill_power = Some(skill.power);
            event.cut_in = Some(is_cut_in);
            push_log(state, event);
            add_burst(state, side, 12);
            return Ok(());
        }
        LllSkillKind::Overdrive => {
            add_status(&mut state.actors[ai], BattleStatusKind::Overdrive, 2);
            let mut event = ev(
                "status",
                format!("{actor_name}の「{}」。攻撃力が上がった。", skill.name),
            );
            event.actor_key = Some(actor_key.to_string());
            event.target_key = Some(actor_key.to_string());
            event.status_kind = Some(BattleStatusKind::Overdrive);
            event.element = Some(actor_element);
            event.skill_name = Some(skill.name.clone());
            event.skill_power = Some(skill.power);
            event.cut_in = Some(is_cut_in);
            push_log(state, event);
            add_burst(state, side, 12);
            return Ok(());
        }
        _ => {}
    }
    // 攻撃系（damage / burn / stun / guard_break / drain）
    let target = resolve_target(state, actor_key, action.target_key.as_deref(), "enemy")?;
    let mut event = ev("info", format!("{actor_name}の「{}」。", skill.name));
    event.actor_key = Some(actor_key.to_string());
    event.target_key = Some(target.clone());
    event.element = Some(actor_element);
    event.skill_name = Some(skill.name.clone());
    event.skill_power = Some(skill.power);
    event.cut_in = Some(is_cut_in);
    push_log(state, event);
    let dealt = deal_damage(
        state,
        actor_key,
        &target,
        skill.power,
        Some(skill.power),
        DamageOptions::normal(),
    );
    let ti = actor_index(state, &target).unwrap();
    if state.actors[ti].alive {
        let status_to_add = match skill.kind {
            LllSkillKind::Burn => Some((
                BattleStatusKind::Burn,
                2,
                format!("{}はやけどを負った。", state.actors[ti].name),
            )),
            LllSkillKind::Stun => Some((
                BattleStatusKind::Stun,
                1,
                format!("{}はスタンした。", state.actors[ti].name),
            )),
            LllSkillKind::GuardBreak => Some((
                BattleStatusKind::GuardBreak,
                2,
                format!("{}の防御が崩れた。", state.actors[ti].name),
            )),
            _ => None,
        };
        if let Some((kind, turns, text)) = status_to_add {
            add_status(&mut state.actors[ti], kind, turns);
            let mut event = ev("status", text);
            event.actor_key = Some(actor_key.to_string());
            event.target_key = Some(target.clone());
            event.status_kind = Some(kind);
            push_log(state, event);
        }
    }
    if skill.kind == LllSkillKind::Drain && dealt > 0 && state.actors[ai].alive {
        heal_actor(state, actor_key, actor_key, dealt / 2, None);
    }
    if state.tactics.is_some() {
        drain_stack(state);
    }
    Ok(())
}

/* --- 戦術カード: 条件・効果の解決とプレイ --- */

#[derive(Clone)]
struct TacticCtx {
    side: Side,
    linked_key: String,
    attacker_key: Option<String>,
    card_id: Option<String>,
}

fn lowest_enemy_of(state: &BattleState, side: Side) -> Option<String> {
    let mut candidates: Vec<&BattleActor> = state
        .actors
        .iter()
        .filter(|a| a.side != side && a.alive)
        .collect();
    candidates.sort_by(|a, b| a.hp.cmp(&b.hp).then_with(|| a.key.cmp(&b.key)));
    candidates.first().map(|c| c.key.clone())
}

fn lowest_ally_of(state: &BattleState, side: Side) -> Option<String> {
    let mut candidates: Vec<&BattleActor> = state
        .actors
        .iter()
        .filter(|a| a.side == side && a.alive)
        .collect();
    candidates.sort_by(|a, b| {
        (a.hp as f64 / a.max_hp as f64)
            .partial_cmp(&(b.hp as f64 / b.max_hp as f64))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.key.cmp(&b.key))
    });
    candidates.first().map(|c| c.key.clone())
}

fn draw_tactic_cards(state: &mut BattleState, side: Side, count: usize) {
    if state.tactics.is_none() {
        return;
    }
    for _ in 0..count {
        let needs_shuffle = {
            let ss = state.tactics.as_ref().unwrap().side_ref(side);
            ss.deck.is_empty() && !ss.discard.is_empty()
        };
        if needs_shuffle {
            let mut shuffled = state
                .tactics
                .as_ref()
                .unwrap()
                .side_ref(side)
                .discard
                .clone();
            for j in (1..shuffled.len()).rev() {
                let k = (next_random(state) * (j + 1) as f64).floor() as usize;
                shuffled.swap(j, k);
            }
            let ss = state.tactics.as_mut().unwrap().side_mut(side);
            ss.deck = shuffled;
            ss.discard = Vec::new();
        }
        let card = state.tactics.as_mut().unwrap().side_mut(side).deck.pop();
        match card {
            Some(card) => state
                .tactics
                .as_mut()
                .unwrap()
                .side_mut(side)
                .hand
                .push(card),
            None => return,
        }
    }
    loop {
        let over = {
            let ss = state.tactics.as_ref().unwrap().side_ref(side);
            ss.hand.len() > TACTIC_HAND_LIMIT
        };
        if !over {
            break;
        }
        let card = state
            .tactics
            .as_mut()
            .unwrap()
            .side_mut(side)
            .hand
            .pop()
            .unwrap();
        state
            .tactics
            .as_mut()
            .unwrap()
            .side_mut(side)
            .discard
            .push(card);
    }
}

/// 連鎖条件・プレイ条件の評価。
pub fn eval_tactic_cond(state: &BattleState, side: Side, cond: &TacticCond) -> bool {
    let tactics = match &state.tactics {
        Some(t) => t,
        None => return false,
    };
    let side_state = tactics.side_ref(side);
    let turn = &tactics.turn;
    match eff_k(cond) {
        "dmgThisTurn" => turn.side == side && turn.dmg_count >= eff_i64(cond, "n"),
        "cardsThisTurn" => turn.side == side && turn.cards_played >= eff_i64(cond, "n"),
        "statusThisTurn" => {
            turn.side == side
                && eff_str(cond, "status")
                    .and_then(BattleStatusKind::from_str)
                    .map(|s| turn.statuses_applied.contains(&s))
                    .unwrap_or(false)
        }
        "tagThisTurn" => {
            turn.side == side
                && eff_str(cond, "tag")
                    .map(|t| turn.tags_played.iter().any(|x| x == t))
                    .unwrap_or(false)
        }
        "discardAtLeast" => side_state.discard.len() as i64 >= eff_i64(cond, "n"),
        "handAtLeast" => side_state.hand.len() as i64 >= eff_i64(cond, "n"),
        "enemyAnyStatus" => state
            .actors
            .iter()
            .any(|a| a.side != side && a.alive && !a.statuses.is_empty()),
        _ => false,
    }
}

/// 戦術カードを今プレイできるか（コスト・設置枠・プレイ条件）。
pub fn can_play_tactic(state: &BattleState, side: Side, card_id: &str) -> bool {
    let tactics = match &state.tactics {
        Some(t) => t,
        None => return false,
    };
    let def = match tactic_card_by_id(card_id) {
        Some(d) => d,
        None => return false,
    };
    let side_state = tactics.side_ref(side);
    if !side_state.hand.iter().any(|c| c == card_id) {
        return false;
    }
    if side_state.tp < def.cost {
        return false;
    }
    if def.reserve.is_some() && side_state.reserves.len() >= TACTIC_RESERVE_LIMIT {
        return false;
    }
    if let Some(requires) = &def.requires {
        if !eval_tactic_cond(state, side, requires) {
            return false;
        }
    }
    true
}

fn pick_tactic_target(
    state: &BattleState,
    ctx: &TacticCtx,
    effect: &TacticEffect,
) -> Option<String> {
    let target_kind: Option<&str> = match eff_k(effect) {
        "dmg" => eff_str(effect, "target"),
        "status" => eff_str(effect, "target"),
        _ => None,
    };
    match target_kind {
        Some("enemyStatused") => {
            let mut candidates: Vec<&BattleActor> = state
                .actors
                .iter()
                .filter(|a| a.side != ctx.side && a.alive && !a.statuses.is_empty())
                .collect();
            candidates.sort_by(|a, b| a.hp.cmp(&b.hp).then_with(|| a.key.cmp(&b.key)));
            candidates
                .first()
                .map(|c| c.key.clone())
                .or_else(|| lowest_enemy_of(state, ctx.side))
        }
        Some("linked") => Some(ctx.linked_key.clone()),
        Some("allyLowest") => lowest_ally_of(state, ctx.side),
        _ => lowest_enemy_of(state, ctx.side),
    }
}

fn resolve_tactic_effects(state: &mut BattleState, effects: &[TacticEffect], ctx: &TacticCtx) {
    for effect in effects {
        if state.phase == "finished" {
            return;
        }
        resolve_tactic_effect(state, effect, ctx);
    }
}

fn resolve_tactic_effect(state: &mut BattleState, effect: &TacticEffect, ctx: &TacticCtx) {
    if state.tactics.is_none() {
        return;
    }
    let linked_key = ctx.linked_key.clone();
    match eff_k(effect) {
        "dmg" => {
            if let Some(target) = pick_tactic_target(state, ctx, effect) {
                let ti = actor_index(state, &target).unwrap();
                if state.actors[ti].alive {
                    let power = eff_i64(effect, "power");
                    let dealt = deal_damage(
                        state,
                        &linked_key,
                        &target,
                        power,
                        Some(power),
                        DamageOptions::normal(),
                    );
                    let ti = actor_index(state, &target).unwrap();
                    if dealt > 0 && !state.actors[ti].alive {
                        if let Some(on_kill) = effect.get("onKill").and_then(|v| v.as_array()) {
                            let on_kill = on_kill.clone();
                            resolve_tactic_effects(state, &on_kill, ctx);
                        }
                    }
                }
            }
        }
        "dmgAll" => {
            let targets: Vec<String> = state
                .actors
                .iter()
                .filter(|a| a.side != ctx.side && a.alive)
                .map(|a| a.key.clone())
                .collect();
            let power = eff_i64(effect, "power");
            for target in targets {
                deal_damage(
                    state,
                    &linked_key,
                    &target,
                    power,
                    Some(power),
                    DamageOptions::normal(),
                );
                if state.phase == "finished" {
                    return;
                }
            }
        }
        "dmgEcho" => {
            if let Some(target) = lowest_enemy_of(state, ctx.side) {
                let discard_len = state
                    .tactics
                    .as_ref()
                    .unwrap()
                    .side_ref(ctx.side)
                    .discard
                    .len() as i64;
                let power = eff_i64(effect, "cap")
                    .min(eff_i64(effect, "base") + eff_i64(effect, "per") * discard_len);
                deal_damage(
                    state,
                    &linked_key,
                    &target,
                    power,
                    Some(power),
                    DamageOptions::normal(),
                );
            }
        }
        "dmgWounded" => {
            if let Some(target) = lowest_enemy_of(state, ctx.side) {
                let pct = eff_f64(effect, "pct");
                let wounded = state.actors.iter().any(|a| {
                    a.side == ctx.side && a.alive && (a.hp as f64 / a.max_hp as f64) < pct
                });
                let power = if wounded {
                    eff_i64(effect, "wounded")
                } else {
                    eff_i64(effect, "normal")
                };
                deal_damage(
                    state,
                    &linked_key,
                    &target,
                    power,
                    Some(power),
                    DamageOptions::normal(),
                );
            }
        }
        "dmgPerStatus" => {
            if let Some(target) = lowest_enemy_of(state, ctx.side) {
                let ti = actor_index(state, &target).unwrap();
                let n = state.actors[ti].statuses.len() as i64;
                let power = eff_i64(effect, "cap")
                    .min(eff_i64(effect, "base") + eff_i64(effect, "per") * n);
                deal_damage(
                    state,
                    &linked_key,
                    &target,
                    power,
                    Some(power),
                    DamageOptions::normal(),
                );
            }
        }
        "dmgExecute" => {
            if let Some(target) = lowest_enemy_of(state, ctx.side) {
                let ti = actor_index(state, &target).unwrap();
                let a = &state.actors[ti];
                let power = eff_i64(effect, "power")
                    + if (a.hp as f64 / a.max_hp as f64) < eff_f64(effect, "pct") {
                        eff_i64(effect, "bonus")
                    } else {
                        0
                    };
                deal_damage(
                    state,
                    &linked_key,
                    &target,
                    power,
                    Some(power),
                    DamageOptions::normal(),
                );
            }
        }
        "dmgIfStatus" => {
            if let Some(target) = lowest_enemy_of(state, ctx.side) {
                let status = eff_str(effect, "status")
                    .and_then(BattleStatusKind::from_str)
                    .unwrap();
                let ti = actor_index(state, &target).unwrap();
                if has_status(&state.actors[ti], status) {
                    let power = eff_i64(effect, "power");
                    deal_damage(
                        state,
                        &linked_key,
                        &target,
                        power,
                        Some(power),
                        DamageOptions::normal(),
                    );
                } else {
                    let else_status = eff_str(effect, "elseStatus")
                        .and_then(BattleStatusKind::from_str)
                        .unwrap();
                    add_status(&mut state.actors[ti], else_status, 2);
                    let target_name = state.actors[ti].name.clone();
                    let mut event = ev(
                        "status",
                        format!(
                            "{target_name}は{}。",
                            if else_status == BattleStatusKind::Burn {
                                "やけどを負った"
                            } else {
                                "状態異常を負った"
                            }
                        ),
                    );
                    event.actor_key = Some(linked_key.clone());
                    event.target_key = Some(target.clone());
                    event.status_kind = Some(else_status);
                    push_log(state, event);
                    if state.tactics.as_ref().unwrap().turn.side == ctx.side {
                        state
                            .tactics
                            .as_mut()
                            .unwrap()
                            .turn
                            .statuses_applied
                            .push(else_status);
                    }
                }
            }
        }
        "dmgToAttacker" => {
            let target_key = eff_str(effect, "targetKey")
                .map(str::to_string)
                .or_else(|| ctx.attacker_key.clone())
                .unwrap_or_default();
            if let Some(ti) = actor_index(state, &target_key) {
                let li = actor_index(state, &linked_key).unwrap();
                if state.actors[ti].alive && state.actors[li].alive {
                    let power = eff_i64(effect, "power");
                    deal_damage(
                        state,
                        &linked_key,
                        &target_key,
                        power,
                        Some(power),
                        DamageOptions::normal(),
                    );
                }
            }
        }
        "dmgDirect" => {
            let target_key = ctx.attacker_key.clone().unwrap_or_default();
            if let Some(ti) = actor_index(state, &target_key) {
                if state.actors[ti].alive {
                    let power = eff_i64(effect, "power");
                    state.actors[ti].hp -= power;
                    let hp_after = state.actors[ti].hp.max(0);
                    let target_name = state.actors[ti].name.clone();
                    let mut event =
                        ev("trait", format!("{target_name}に {power} の反射ダメージ。"));
                    event.actor_key = Some(linked_key.clone());
                    event.target_key = Some(target_key.clone());
                    event.amount = Some(power);
                    event.hp_after = Some(hp_after);
                    push_log(state, event);
                    mark_dead(state, &target_key);
                }
            }
        }
        "extraAttack" => {
            if let Some(target) = lowest_enemy_of(state, ctx.side) {
                let li = actor_index(state, &linked_key).unwrap();
                if state.actors[li].alive {
                    let linked_name = state.actors[li].name.clone();
                    let mut event = ev("info", format!("{linked_name}の追加攻撃。"));
                    event.actor_key = Some(linked_key.clone());
                    event.target_key = Some(target.clone());
                    push_log(state, event);
                    let power = eff_i64(effect, "power");
                    let dealt = deal_damage(
                        state,
                        &linked_key,
                        &target,
                        power,
                        Some(power),
                        DamageOptions::normal(),
                    );
                    let ti = actor_index(state, &target).unwrap();
                    if dealt > 0 && !state.actors[ti].alive && eff_i64(effect, "killDraw") > 0 {
                        draw_tactic_cards(state, ctx.side, eff_i64(effect, "killDraw") as usize);
                    }
                }
            }
        }
        "echoLast" => {
            let last = state
                .tactics
                .as_ref()
                .unwrap()
                .side_ref(ctx.side)
                .last_played_effects
                .clone();
            match last {
                None => draw_tactic_cards(state, ctx.side, 1),
                Some(last) => {
                    let halved: Vec<TacticEffect> = last
                        .iter()
                        .filter(|e| ["dmg", "dmgAll", "status"].contains(&eff_k(e)))
                        .map(|e| {
                            if eff_k(e) == "status" {
                                e.clone()
                            } else {
                                let mut e2 = e.clone();
                                let p = e.get("power").and_then(|v| v.as_i64()).unwrap_or(0);
                                e2["power"] = json!((p / 2).max(1));
                                e2
                            }
                        })
                        .collect();
                    if halved.is_empty() {
                        draw_tactic_cards(state, ctx.side, 1);
                    } else {
                        resolve_tactic_effects(state, &halved, ctx);
                    }
                }
            }
        }
        "draw" => draw_tactic_cards(state, ctx.side, eff_i64(effect, "n") as usize),
        "drawEcho" => {
            let discard_len = state
                .tactics
                .as_ref()
                .unwrap()
                .side_ref(ctx.side)
                .discard
                .len() as i64;
            let n = eff_i64(effect, "base")
                + if discard_len >= eff_i64(effect, "bonusAt") {
                    eff_i64(effect, "bonus")
                } else {
                    0
                };
            draw_tactic_cards(state, ctx.side, n as usize);
        }
        "discardRandom" => {
            for _ in 0..eff_i64(effect, "n") {
                let hand_len = state
                    .tactics
                    .as_ref()
                    .unwrap()
                    .side_ref(ctx.side)
                    .hand
                    .len();
                if hand_len == 0 {
                    break;
                }
                let index = (next_random(state) * hand_len as f64).floor() as usize;
                let card = state
                    .tactics
                    .as_mut()
                    .unwrap()
                    .side_mut(ctx.side)
                    .hand
                    .remove(index);
                state
                    .tactics
                    .as_mut()
                    .unwrap()
                    .side_mut(ctx.side)
                    .discard
                    .push(card);
            }
        }
        "tp" => {
            let exempt = effect
                .get("exemptTpLimit")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            if !exempt {
                let already = ctx
                    .card_id
                    .as_ref()
                    .map(|id| {
                        state
                            .tactics
                            .as_ref()
                            .unwrap()
                            .turn
                            .tp_used
                            .iter()
                            .any(|u| u == id)
                    })
                    .unwrap_or(false);
                if already {
                    let mut event = ev(
                        "info",
                        "TP獲得は同じカード名では1ターンに1回まで。".to_string(),
                    );
                    event.actor_key = Some(linked_key.clone());
                    push_log(state, event);
                    return;
                }
                if let Some(id) = &ctx.card_id {
                    state
                        .tactics
                        .as_mut()
                        .unwrap()
                        .turn
                        .tp_used
                        .push(id.clone());
                }
            }
            let n = eff_i64(effect, "n");
            let tp_after = {
                let ss = state.tactics.as_mut().unwrap().side_mut(ctx.side);
                ss.tp += n;
                ss.tp
            };
            let mut event = ev("info", format!("TPが {n} 増えた（残り {tp_after}）。"));
            event.actor_key = Some(linked_key.clone());
            push_log(state, event);
        }
        "status" => {
            if let Some(target) = pick_tactic_target(state, ctx, effect) {
                let ti = actor_index(state, &target).unwrap();
                if state.actors[ti].alive {
                    let status = eff_str(effect, "status")
                        .and_then(BattleStatusKind::from_str)
                        .unwrap();
                    add_status(
                        &mut state.actors[ti],
                        status,
                        if status == BattleStatusKind::Stun {
                            1
                        } else {
                            2
                        },
                    );
                    let target_name = state.actors[ti].name.clone();
                    let label = match status {
                        BattleStatusKind::Burn => "やけど",
                        BattleStatusKind::Stun => "スタン",
                        BattleStatusKind::GuardBreak => "防御崩し",
                        BattleStatusKind::Overdrive => "攻撃上昇",
                    };
                    let mut event = ev("status", format!("{target_name}に{label}を付与。"));
                    event.actor_key = Some(linked_key.clone());
                    event.target_key = Some(target.clone());
                    event.status_kind = Some(status);
                    push_log(state, event);
                    if state.tactics.as_ref().unwrap().turn.side == ctx.side {
                        state
                            .tactics
                            .as_mut()
                            .unwrap()
                            .turn
                            .statuses_applied
                            .push(status);
                    }
                }
            }
        }
        "shield" => {
            let target = match eff_str(effect, "target") {
                Some("linked") => Some(linked_key.clone()),
                _ => lowest_ally_of(state, ctx.side),
            };
            if let Some(target) = target {
                let ti = actor_index(state, &target).unwrap();
                if state.actors[ti].alive {
                    grant_shield(
                        state,
                        &linked_key,
                        &target,
                        eff_i64(effect, "n"),
                        None,
                        None,
                    );
                }
            }
        }
        "shieldEcho" => {
            if let Some(target) = lowest_ally_of(state, ctx.side) {
                let ti = actor_index(state, &target).unwrap();
                if state.actors[ti].alive {
                    let discard_len = state
                        .tactics
                        .as_ref()
                        .unwrap()
                        .side_ref(ctx.side)
                        .discard
                        .len() as i64;
                    let amount = eff_i64(effect, "cap")
                        .min(eff_i64(effect, "base") + eff_i64(effect, "per") * discard_len);
                    grant_shield(state, &linked_key, &target, amount, None, None);
                }
            }
        }
        "heal" => {
            if let Some(target) = lowest_ally_of(state, ctx.side) {
                let ti = actor_index(state, &target).unwrap();
                if state.actors[ti].alive {
                    let li = actor_index(state, &linked_key).unwrap();
                    let atk = effective_atk(state, &state.actors[li].clone());
                    let def = effective_def(state, &state.actors[ti].clone());
                    let amount = ((eff_i64(effect, "power") as f64
                        * (atk / (atk + def))
                        * (0.8 + next_random(state) * 0.4))
                        .floor() as i64)
                        .max(1);
                    heal_actor(state, &linked_key, &target, amount, None);
                }
            }
        }
        "buff" => {
            let li = actor_index(state, &linked_key).unwrap();
            let mult = eff_f64(effect, "mult");
            let turns = eff_i64(effect, "turns");
            state.actors[li].buff_mult = Some(mult);
            state.actors[li].buff_turns = Some(state.actors[li].buff_turns.unwrap_or(0).max(turns));
            let name = state.actors[li].name.clone();
            let mut event = ev(
                "info",
                format!("{name}の攻撃力が上がった（×{mult}、{turns}ターン）。"),
            );
            event.actor_key = Some(linked_key.clone());
            event.target_key = Some(linked_key.clone());
            push_log(state, event);
        }
        "stance" => {
            let li = actor_index(state, &linked_key).unwrap();
            let reflect = eff_i64(effect, "reflect");
            state.actors[li].counter_stance =
                Some(state.actors[li].counter_stance.unwrap_or(0).max(reflect));
            let name = state.actors[li].name.clone();
            let mut event = ev("info", format!("{name}は反撃の構えを取った。"));
            event.actor_key = Some(linked_key.clone());
            event.target_key = Some(linked_key.clone());
            push_log(state, event);
        }
        "recall" => {
            let found = {
                let ss = state.tactics.as_ref().unwrap().side_ref(ctx.side);
                ss.discard
                    .iter()
                    .position(|card_id| Some(card_id) != ctx.card_id.as_ref())
            };
            if let Some(index) = found {
                let card_id = state
                    .tactics
                    .as_mut()
                    .unwrap()
                    .side_mut(ctx.side)
                    .discard
                    .remove(index);
                let name = tactic_card_by_id(&card_id)
                    .map(|d| d.name.clone())
                    .unwrap_or_else(|| card_id.clone());
                state
                    .tactics
                    .as_mut()
                    .unwrap()
                    .side_mut(ctx.side)
                    .hand
                    .push(card_id);
                let mut event = ev("info", format!("捨札から「{name}」を手札に戻した。"));
                event.actor_key = Some(linked_key.clone());
                push_log(state, event);
            }
        }
        _ => {}
    }
}

/// 戦術カード1枚のプレイを解決する（検証は呼び出し側）。手番は進めない。
fn play_tactic_card(state: &mut BattleState, side: Side, linked_key: &str, card_id: &str) {
    if state.tactics.is_none() {
        return;
    }
    let def = match tactic_card_by_id(card_id) {
        Some(d) => d.clone(),
        None => return,
    };
    let hand_index = state
        .tactics
        .as_ref()
        .unwrap()
        .side_ref(side)
        .hand
        .iter()
        .position(|c| c == card_id);
    let hand_index = match hand_index {
        Some(i) => i,
        None => return,
    };
    {
        let ss = state.tactics.as_mut().unwrap().side_mut(side);
        ss.hand.remove(hand_index);
        ss.tp -= def.cost;
    }
    {
        let t = state.tactics.as_mut().unwrap();
        t.turn.cards_played += 1;
        t.turn.tags_played.extend(def.tags.iter().cloned());
    }
    let linked_name = state.actors[actor_index(state, linked_key).unwrap()]
        .name
        .clone();
    let mut event = ev(
        "info",
        format!("{linked_name}は戦術カード「{}」を使った。", def.name),
    );
    event.actor_key = Some(linked_key.to_string());
    push_log(state, event);
    if def.reserve.is_some() {
        state
            .tactics
            .as_mut()
            .unwrap()
            .side_mut(side)
            .reserves
            .push(card_id.to_string());
        let mut event = ev("info", format!("「{}」を設置した。", def.name));
        event.actor_key = Some(linked_key.to_string());
        push_log(state, event);
        return;
    }
    let ctx = TacticCtx {
        side,
        linked_key: linked_key.to_string(),
        attacker_key: None,
        card_id: Some(card_id.to_string()),
    };
    resolve_tactic_effects(state, &def.effects, &ctx);
    if let Some(chain) = &def.chain {
        if state.phase == "battle" && eval_tactic_cond(state, side, &chain.cond) {
            let mut event = ev("info", format!("「{}」の連鎖効果。", def.name));
            event.actor_key = Some(linked_key.to_string());
            push_log(state, event);
            let chain_effects = chain.effects.clone();
            resolve_tactic_effects(state, &chain_effects, &ctx);
        }
    }
    {
        let ss = state.tactics.as_mut().unwrap().side_mut(side);
        ss.last_played_effects = Some(def.effects.clone());
        ss.discard.push(card_id.to_string());
    }
    drain_stack(state);
}

/// プレイヤーの戦術カードプレイを適用する。
pub fn apply_tactic_play<'a>(
    state: &'a mut BattleState,
    card_id: &str,
) -> Result<&'a mut BattleState, String> {
    if state.phase != "battle" {
        return Err("この対戦は終了しています。".to_string());
    }
    if state.tactics.is_none() {
        return Err("この対戦では戦術カードは使えません。".to_string());
    }
    let actor = current_actor(state)
        .cloned()
        .ok_or("行動できるアクターがいません。")?;
    if actor.side != Side::Player {
        return Err("いまはプレイヤーの手番ではありません。".to_string());
    }
    let def = tactic_card_by_id(card_id).ok_or("戦術カードが見つかりません。")?;
    let (in_hand, tp, reserves_len) = {
        let ss = state.tactics.as_ref().unwrap().side_ref(Side::Player);
        (
            ss.hand.iter().any(|c| c == card_id),
            ss.tp,
            ss.reserves.len(),
        )
    };
    if !in_hand {
        return Err("そのカードは手札にありません。".to_string());
    }
    if tp < def.cost {
        return Err("TPが足りません。".to_string());
    }
    if def.reserve.is_some() && reserves_len >= TACTIC_RESERVE_LIMIT {
        return Err("設置は2枚までです。".to_string());
    }
    if let Some(requires) = &def.requires {
        if !eval_tactic_cond(state, Side::Player, requires) {
            return Err("このカードは今は使えません（条件を満たしていません）。".to_string());
        }
    }
    play_tactic_card(state, Side::Player, &actor.key.clone(), card_id);
    let actor_alive = state.actors[actor_index(state, &actor.key).unwrap()].alive;
    if !actor_alive && state.phase == "battle" {
        state.turn_count += 1;
        state.queue_pos += 1;
        advance_to_player_turn(state);
    } else {
        check_finish(state);
    }
    Ok(state)
}

/* --- 戦術フェイズの CPU ポリシー --- */

fn cpu_tactic_score(state: &BattleState, side: Side, def: &TacticCardDef) -> i64 {
    let tactics = state.tactics.as_ref().unwrap();
    let side_state = tactics.side_ref(side);
    let allies: Vec<&BattleActor> = state
        .actors
        .iter()
        .filter(|a| a.side == side && a.alive)
        .collect();
    let enemies: Vec<&BattleActor> = state
        .actors
        .iter()
        .filter(|a| a.side != side && a.alive)
        .collect();
    let has_kind = |kind: &str| def.effects.iter().any(|e| eff_k(e) == kind);
    if def.reserve.is_some() {
        return if side_state.reserves.is_empty() && state.round <= 5 {
            50
        } else {
            12
        };
    }
    if has_kind("draw") && side_state.hand.len() <= 3 {
        return 46;
    }
    if def.cost == 0 {
        return 44;
    }
    if has_kind("tp") && side_state.tp <= 1 {
        return 40;
    }
    if has_kind("heal") {
        return if allies.iter().any(|a| (a.hp as f64 / a.max_hp as f64) < 0.6) {
            38
        } else {
            8
        };
    }
    if has_kind("shield") || has_kind("shieldEcho") {
        return if allies.iter().any(|a| (a.hp as f64 / a.max_hp as f64) < 0.5) {
            36
        } else {
            14
        };
    }
    if has_kind("status") {
        return if enemies.iter().any(|e| e.statuses.is_empty()) {
            35
        } else {
            26
        };
    }
    if has_kind("buff") {
        return 33;
    }
    if has_kind("dmgExecute") {
        if let Some(target) = lowest_enemy_of(state, side) {
            let ti = actor_index(state, &target).unwrap();
            let a = &state.actors[ti];
            return if (a.hp as f64 / a.max_hp as f64) < 0.5 {
                37
            } else {
                28
            };
        }
        return 28;
    }
    if def.effects.iter().any(|e| {
        [
            "dmg",
            "dmgAll",
            "dmgEcho",
            "dmgWounded",
            "dmgPerStatus",
            "extraAttack",
            "dmgIfStatus",
        ]
        .contains(&eff_k(e))
    }) {
        return 30;
    }
    if has_kind("recall") || has_kind("echoLast") {
        return if side_state.discard.len() >= 3 {
            27
        } else {
            15
        };
    }
    if has_kind("stance") {
        return 29;
    }
    20
}

/// CPU（およびシミュレーション用ポリシー）が戦術フェイズにカードを切る。
pub fn cpu_play_tactics(state: &mut BattleState, actor_key: &str) {
    if state.tactics.is_none() || state.phase != "battle" {
        return;
    }
    let side = state.actors[actor_index(state, actor_key).unwrap()].side;
    let mut guard = 0;
    loop {
        guard += 1;
        if guard > 20 || state.phase != "battle" {
            return;
        }
        let ai = actor_index(state, actor_key).unwrap();
        if !state.actors[ai].alive {
            return;
        }
        let mut best: Option<(String, i64)> = None;
        let mut seen: Vec<String> = Vec::new();
        for card_id in state.tactics.as_ref().unwrap().side_ref(side).hand.clone() {
            if seen.contains(&card_id) {
                continue;
            }
            seen.push(card_id.clone());
            let def = match tactic_card_by_id(&card_id) {
                Some(d) => d,
                None => continue,
            };
            if !can_play_tactic(state, side, &card_id) {
                continue;
            }
            let score = cpu_tactic_score(state, side, def);
            if score >= 24 && best.as_ref().map(|(_, s)| score > *s).unwrap_or(true) {
                best = Some((card_id, score));
            }
        }
        match best {
            Some((card_id, _)) => play_tactic_card(state, side, actor_key, &card_id),
            None => return,
        }
    }
}

/// アクターの手番開始時に「このターンの出来事」を初期化する。
fn begin_turn_events(state: &mut BattleState, actor_key: &str) {
    if state.tactics.is_none() {
        return;
    }
    let actor = &state.actors[actor_index(state, actor_key).unwrap()];
    let (key, side) = (actor.key.clone(), actor.side);
    state.tactics.as_mut().unwrap().turn = TacticTurnEvents {
        actor_key: key,
        side,
        dmg_count: 0,
        statuses_applied: Vec::new(),
        tags_played: Vec::new(),
        cards_played: 0,
        tp_used: Vec::new(),
    };
}

/// ラウンド開始: 両者ドローと TP リセット（高密度化のみ）。
fn start_round_tactics(state: &mut BattleState) {
    if state.tactics.is_none() {
        return;
    }
    for side in [Side::Player, Side::Cpu] {
        let empty = {
            let ss = state.tactics.as_ref().unwrap().side_ref(side);
            ss.deck.is_empty() && ss.hand.is_empty() && ss.discard.is_empty()
        };
        if empty {
            continue;
        }
        draw_tactic_cards(state, side, TACTIC_DRAW_PER_ROUND);
        state.tactics.as_mut().unwrap().side_mut(side).tp = TACTIC_TP_PER_ROUND;
    }
}

/* --- ターン開始・終了処理 --- */

/// ターン開始: CD減算、防御解除、やけど、特性 regen。死亡したら true。
fn process_turn_start(state: &mut BattleState, actor_key: &str) -> bool {
    let ai = actor_index(state, actor_key).unwrap();
    state.actors[ai].cooldowns = [
        (state.actors[ai].cooldowns[0] - 1).max(0),
        (state.actors[ai].cooldowns[1] - 1).max(0),
    ];
    state.actors[ai].defending = false;
    if has_status(&state.actors[ai], BattleStatusKind::Burn) {
        let mut burn_mult = battle_field_def(state).burn_damage_mult.unwrap_or(1.0);
        let enemy_side = state.actors[ai].side.other();
        if has_relic(state, enemy_side, "relic_ember_core") {
            burn_mult *= 1.35;
        }
        let burn_damage =
            ((state.actors[ai].max_hp as f64 * 0.06 * burn_mult).floor() as i64).max(1);
        state.actors[ai].hp -= burn_damage;
        let name = state.actors[ai].name.clone();
        let hp_after = state.actors[ai].hp.max(0);
        let mut event = ev(
            "status",
            format!("{name}はやけどで {burn_damage} ダメージ。"),
        );
        event.target_key = Some(actor_key.to_string());
        event.amount = Some(burn_damage);
        event.hp_after = Some(hp_after);
        event.status_kind = Some(BattleStatusKind::Burn);
        push_log(state, event);
        mark_dead(state, actor_key);
        if !state.actors[ai].alive {
            return true;
        }
    }
    let (trait_kind, hp, max_hp) = {
        let a = &state.actors[ai];
        (a.trait_.kind, a.hp, a.max_hp)
    };
    if trait_kind == LllTraitKind::Regen && hp > 0 && hp < max_hp {
        let amount = ((max_hp as f64 * 0.06).floor() as i64).max(1);
        heal_actor(state, actor_key, actor_key, amount, None);
    }
    false
}

/// ターン終了: 自分の状態の残りターンを減らす。
fn process_turn_end(state: &mut BattleState, actor_key: &str) {
    let ai = actor_index(state, actor_key).unwrap();
    let actor = &mut state.actors[ai];
    for status in actor.statuses.iter_mut() {
        status.turns -= 1;
    }
    actor.statuses.retain(|s| s.turns > 0);
    if actor.buff_turns.unwrap_or(0) > 0 {
        actor.buff_turns = Some(actor.buff_turns.unwrap_or(0) - 1);
        if actor.buff_turns.unwrap_or(0) <= 0 {
            actor.buff_mult = None;
        }
    }
}

/* --- 行動順 --- */

fn build_queue(state: &mut BattleState) {
    let mut tie_breakers: Vec<(String, f64)> = Vec::new();
    let alive_keys: Vec<String> = state
        .actors
        .iter()
        .filter(|a| a.alive)
        .map(|a| a.key.clone())
        .collect();
    for key in &alive_keys {
        let r = next_random(state);
        tie_breakers.push((key.clone(), r));
    }
    let tie = |key: &str| -> f64 {
        tie_breakers
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| *v)
            .unwrap_or(0.0)
    };
    let mut actors: Vec<BattleActor> = state.actors.iter().filter(|a| a.alive).cloned().collect();
    actors.sort_by(|a, b| {
        queue_speed(state, b)
            .partial_cmp(&queue_speed(state, a))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                tie(&a.key)
                    .partial_cmp(&tie(&b.key))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });
    state.queue = actors.iter().map(|a| a.key.clone()).collect();
    state.queue_pos = 0;
}

/// 現在の手番から、プレイヤーの手番か終局まで自動で進める。
fn advance_to_player_turn(state: &mut BattleState) {
    let mut guard = 0;
    while state.phase == "battle" && guard < 10000 {
        guard += 1;
        if check_finish(state) {
            return;
        }
        if state.queue_pos >= state.queue.len() {
            if state.round >= MAX_ROUNDS {
                finish_by_hp_fraction(state);
                return;
            }
            state.round += 1;
            let erosion = battle_field_def(state).round_erosion_pct.unwrap_or(0.0);
            if erosion > 0.0 {
                let keys: Vec<String> = state.actors.iter().map(|a| a.key.clone()).collect();
                for key in keys {
                    let ai = actor_index(state, &key).unwrap();
                    let a = &state.actors[ai];
                    if !a.alive || a.hp <= 1 {
                        continue;
                    }
                    let dmg = (a.hp - 1).min(((a.max_hp as f64 * erosion).floor() as i64).max(1));
                    if dmg > 0 {
                        state.actors[ai].hp -= dmg;
                        let name = state.actors[ai].name.clone();
                        let hp_after = state.actors[ai].hp;
                        let mut event = ev("status", format!("深淵の瘴気が {name}を {dmg} 侵蝕。"));
                        event.target_key = Some(key);
                        event.amount = Some(dmg);
                        event.hp_after = Some(hp_after);
                        push_log(state, event);
                    }
                }
            }
            start_round_tactics(state);
            build_queue(state);
            continue;
        }
        let actor = match current_actor(state).cloned() {
            Some(a) => a,
            None => {
                state.queue_pos += 1;
                continue;
            }
        };
        if !actor.alive {
            state.queue_pos += 1;
            continue;
        }
        let died_at_start = process_turn_start(state, &actor.key);
        if died_at_start {
            state.turn_count += 1;
            state.queue_pos += 1;
            continue;
        }
        if check_finish(state) {
            return;
        }
        begin_turn_events(state, &actor.key);
        if has_status(
            &state.actors[actor_index(state, &actor.key).unwrap()],
            BattleStatusKind::Stun,
        ) {
            if actor.side == Side::Player && state.tactics.is_some() {
                return;
            }
            let mut event = ev("status", format!("{}はスタンで動けない。", actor.name));
            event.actor_key = Some(actor.key.clone());
            event.status_kind = Some(BattleStatusKind::Stun);
            push_log(state, event);
            process_turn_end(state, &actor.key);
            state.turn_count += 1;
            state.queue_pos += 1;
            continue;
        }
        if actor.side == Side::Player {
            return;
        }
        // CPU の手番: 戦術フェイズ → 行動
        if state.tactics.is_some() {
            cpu_play_tactics(state, &actor.key);
        }
        let ai = actor_index(state, &actor.key).unwrap();
        if !state.actors[ai].alive || check_finish(state) {
            state.turn_count += 1;
            state.queue_pos += 1;
            continue;
        }
        let action = cpu_choose_action(state, &actor.key);
        let _ = execute_action(state, &actor.key, &action);
        process_turn_end(state, &actor.key);
        state.turn_count += 1;
        if check_finish(state) {
            return;
        }
        state.queue_pos += 1;
    }
}

/* --- 公開 API --- */

fn to_actor(card: &LllCard, side: Side, index: usize) -> BattleActor {
    let stats = effective_stats(card);
    BattleActor {
        key: format!("{}_{}", side.as_str(), index),
        side,
        card_id: card.id.clone(),
        name: card.name.clone(),
        element: card.element,
        tier: card.tier,
        level: card.level,
        glyph: card.glyph.clone(),
        image_data_url: card.image_data_url.clone(),
        max_hp: stats.hp,
        hp: stats.hp,
        atk: stats.atk,
        def: stats.def,
        spd: stats.spd,
        skills: card.skills.clone(),
        trait_: card.trait_.clone(),
        cooldowns: [0, 0],
        statuses: Vec::new(),
        shield: 0,
        defending: false,
        alive: true,
        limit_break: match card.limit_break {
            Some(lb) if lb > 0 => Some(lb),
            _ => None,
        },
        buff_turns: None,
        buff_mult: None,
        counter_stance: None,
    }
}

/// 両軍の戦術デッキ（自軍, 敵軍）。
pub type TacticDeckPair = (Option<Vec<String>>, Option<Vec<String>>);

#[derive(Default, Clone)]
pub struct CreateBattleOptions {
    pub tactic_decks: Option<TacticDeckPair>,
    pub mode: Option<String>,
    pub title: Option<String>,
    pub floor: Option<i64>,
    pub rival_name: Option<String>,
    pub field_id: Option<BattleFieldId>,
    pub player_relics: Vec<String>,
    pub cpu_relics: Vec<String>,
}

/// バトルを生成する。生成直後に CPU の手番が続く場合は自動で進める。
pub fn create_battle(
    id: &str,
    player_team: &[LllCard],
    enemy_team: &[LllCard],
    tier_index: i64,
    seed: u32,
    options: &CreateBattleOptions,
) -> BattleState {
    let field_id = options.field_id.unwrap_or(BattleFieldId::Neutral);
    let player_elements: Vec<LllElement> = player_team.iter().map(|c| c.element).collect();
    let cpu_elements: Vec<LllElement> = enemy_team.iter().map(|c| c.element).collect();
    let player_res = evaluate_party_resonance(&player_elements);
    let cpu_res = evaluate_party_resonance(&cpu_elements);
    let player_relics = options.player_relics.clone();
    let cpu_relics = options.cpu_relics.clone();
    let start_burst_for = |res: &PartyResonance, relics: &[String]| -> i64 {
        (res.start_burst
            + if relics.iter().any(|r| r == "relic_resonance_bell") {
                35
            } else {
                0
            })
        .min(100)
    };
    let mut state = BattleState {
        id: id.to_string(),
        tier_index,
        round: 1,
        actors: player_team
            .iter()
            .enumerate()
            .map(|(i, c)| to_actor(c, Side::Player, i))
            .chain(
                enemy_team
                    .iter()
                    .enumerate()
                    .map(|(i, c)| to_actor(c, Side::Cpu, i)),
            )
            .collect(),
        queue: Vec::new(),
        queue_pos: 0,
        phase: "battle".to_string(),
        winner: None,
        log: Vec::new(),
        seed,
        rng_state: seed,
        turn_count: 0,
        tactics: None,
        mode: options.mode.clone(),
        title: options.title.clone(),
        floor: options.floor,
        rival_name: options.rival_name.clone(),
        field_id: Some(field_id),
        resonance: Some(SidePair {
            player: player_res.clone(),
            cpu: cpu_res.clone(),
        }),
        relics: Some(SidePair {
            player: player_relics.clone(),
            cpu: cpu_relics.clone(),
        }),
        burst: Some(SidePair {
            player: start_burst_for(&player_res, &player_relics),
            cpu: start_burst_for(&cpu_res, &cpu_relics),
        }),
    };
    push_log(&mut state, ev("info", "対戦開始。".to_string()));
    let field_def = battle_field_def(&state);
    if field_id != BattleFieldId::Neutral {
        push_log(
            &mut state,
            ev(
                "info",
                format!(
                    "地脈\u{3010}{}\u{3011}が戦場を覆う（{}）。",
                    field_def.name, field_def.short_tag
                ),
            ),
        );
    }
    push_log(
        &mut state,
        ev(
            "info",
            format!(
                "自軍共鳴\u{3010}{}\u{3011}発動（{}）。",
                player_res.name, player_res.description
            ),
        ),
    );
    // 開幕遺物効果: 真鍮の防壁章（全員にシールド +28）
    for side in [Side::Player, Side::Cpu] {
        if has_relic(&state, side, "relic_aegis") {
            let members: Vec<String> = state
                .actors
                .iter()
                .filter(|a| a.side == side && a.alive)
                .map(|a| a.key.clone())
                .collect();
            if !members.is_empty() {
                let source = members[0].clone();
                for m in &members {
                    let name = state.actors[actor_index(&state, m).unwrap()].name.clone();
                    grant_shield(
                        &mut state,
                        &source,
                        m,
                        28,
                        Some(format!(
                            "遺物「真鍮の防壁章」により {name}に初期シールド付与。"
                        )),
                        None,
                    );
                }
            }
        }
    }
    if let Some((player_deck, cpu_deck)) = &options.tactic_decks {
        let fresh_side = |state: &mut BattleState,
                          deck_list: &Option<Vec<String>>,
                          side: Side|
         -> TacticSideState {
            let mut deck = deck_list.clone().unwrap_or_default();
            for i in (1..deck.len()).rev() {
                let j = (next_random(state) * (i + 1) as f64).floor() as usize;
                deck.swap(i, j);
            }
            let bonus_tp = if has_relic(state, side, "relic_chronometer") {
                1
            } else {
                0
            };
            TacticSideState {
                deck,
                hand: Vec::new(),
                discard: Vec::new(),
                tp: TACTIC_TP_PER_ROUND + bonus_tp,
                reserves: Vec::new(),
                last_played_effects: None,
            }
        };
        let player_side = fresh_side(&mut state, player_deck, Side::Player);
        let cpu_side = fresh_side(&mut state, cpu_deck, Side::Cpu);
        state.tactics = Some(TacticsState {
            player: player_side,
            cpu: cpu_side,
            turn: TacticTurnEvents {
                actor_key: String::new(),
                side: Side::Player,
                dmg_count: 0,
                statuses_applied: Vec::new(),
                tags_played: Vec::new(),
                cards_played: 0,
                tp_used: Vec::new(),
            },
            stack: Vec::new(),
            effect_depth: 0,
        });
        for side in [Side::Player, Side::Cpu] {
            let has_deck = !state
                .tactics
                .as_ref()
                .unwrap()
                .side_ref(side)
                .deck
                .is_empty();
            if has_deck {
                let bonus_draw = if has_relic(&state, side, "relic_chronometer") {
                    1
                } else {
                    0
                };
                draw_tactic_cards(&mut state, side, TACTIC_INITIAL_HAND + bonus_draw);
            }
        }
    }
    build_queue(&mut state);
    advance_to_player_turn(&mut state);
    state
}

/// その技で合法な対象の key 一覧。防御・全体バーストは対象なし（空配列）。
pub fn legal_targets(state: &BattleState, actor: &BattleActor, skill: &ActionSkill) -> Vec<String> {
    match skill {
        ActionSkill::Defend => Vec::new(),
        ActionSkill::Burst => {
            if actor.element == LllElement::Light {
                state
                    .actors
                    .iter()
                    .filter(|c| c.side != actor.side && c.alive)
                    .map(|c| c.key.clone())
                    .collect()
            } else {
                Vec::new()
            }
        }
        ActionSkill::Basic => state
            .actors
            .iter()
            .filter(|c| c.side != actor.side && c.alive)
            .map(|c| c.key.clone())
            .collect(),
        ActionSkill::Skill(index) => {
            let skill = match actor.skills.get(*index) {
                Some(s) => s,
                None => return Vec::new(),
            };
            if skill.kind == LllSkillKind::Heal || skill.kind == LllSkillKind::Shield {
                state
                    .actors
                    .iter()
                    .filter(|c| c.side == actor.side && c.alive)
                    .map(|c| c.key.clone())
                    .collect()
            } else {
                state
                    .actors
                    .iter()
                    .filter(|c| c.side != actor.side && c.alive)
                    .map(|c| c.key.clone())
                    .collect()
            }
        }
    }
}

/// プレイヤーの行動を適用し、次のプレイヤー手番か終局まで進めた状態を返す。
pub fn apply_action<'a>(
    state: &'a mut BattleState,
    action: &PlayerAction,
) -> Result<&'a mut BattleState, String> {
    if state.phase != "battle" {
        return Err("この対戦は終了しています。".to_string());
    }
    let actor = current_actor(state)
        .cloned()
        .ok_or("行動できるアクターがいません。")?;
    if actor.side != Side::Player {
        return Err("いまはプレイヤーの手番ではありません。".to_string());
    }
    if state.tactics.is_some()
        && has_status(
            &state.actors[actor_index(state, &actor.key).unwrap()],
            BattleStatusKind::Stun,
        )
    {
        let mut event = ev("status", format!("{}はスタンで動けない。", actor.name));
        event.actor_key = Some(actor.key.clone());
        event.status_kind = Some(BattleStatusKind::Stun);
        push_log(state, event);
        process_turn_end(state, &actor.key);
        state.turn_count += 1;
        if !check_finish(state) {
            state.queue_pos += 1;
            advance_to_player_turn(state);
        }
        return Ok(state);
    }
    if let ActionSkill::Skill(index) = action.skill {
        if state.actors[actor_index(state, &actor.key).unwrap()].cooldowns[index] > 0 {
            return Err("この技はクールダウン中です。".to_string());
        }
    }
    execute_action(state, &actor.key.clone(), action)?;
    process_turn_end(state, &actor.key.clone());
    state.turn_count += 1;
    if !check_finish(state) {
        state.queue_pos += 1;
        advance_to_player_turn(state);
    }
    Ok(state)
}

/// CPU の決定的ポリシー（仕様 §4 + 共鳴バースト対応）。
pub fn cpu_choose_action(state: &BattleState, actor_key: &str) -> PlayerAction {
    let ai = actor_index(state, actor_key).unwrap();
    let actor = &state.actors[ai];
    let allies: Vec<&BattleActor> = state
        .actors
        .iter()
        .filter(|c| c.side == actor.side && c.alive)
        .collect();
    let enemies: Vec<&BattleActor> = state
        .actors
        .iter()
        .filter(|c| c.side != actor.side && c.alive)
        .collect();
    let mut sorted_enemies = enemies.clone();
    sorted_enemies.sort_by(|a, b| a.hp.cmp(&b.hp).then_with(|| a.key.cmp(&b.key)));
    let lowest_enemy = sorted_enemies.first().copied();
    let ready = |index: usize| actor.cooldowns[index] == 0;

    let can_burst = state
        .burst
        .as_ref()
        .map(|b| match actor.side {
            Side::Player => b.player,
            Side::Cpu => b.cpu,
        })
        .unwrap_or(0)
        >= 100
        && (actor.side == Side::Player
            || state.tier_index >= 2
            || state.mode.as_deref() == Some("abyss")
            || state.mode.as_deref() == Some("pvp"));
    if can_burst {
        if let Some(lowest) = lowest_enemy {
            return if actor.element == LllElement::Light {
                PlayerAction {
                    skill: ActionSkill::Burst,
                    target_key: Some(lowest.key.clone()),
                }
            } else {
                PlayerAction {
                    skill: ActionSkill::Burst,
                    target_key: None,
                }
            };
        }
    }
    for index in [0usize, 1] {
        if !ready(index) || actor.skills[index].kind != LllSkillKind::Heal {
            continue;
        }
        let mut wounded: Vec<&BattleActor> = allies
            .iter()
            .copied()
            .filter(|a| (a.hp as f64 / a.max_hp as f64) < 0.5)
            .collect();
        wounded.sort_by(|a, b| {
            (a.hp as f64 / a.max_hp as f64)
                .partial_cmp(&(b.hp as f64 / b.max_hp as f64))
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.key.cmp(&b.key))
        });
        if let Some(w) = wounded.first() {
            return PlayerAction {
                skill: ActionSkill::Skill(index),
                target_key: Some(w.key.clone()),
            };
        }
    }
    for index in [1usize, 0] {
        if !ready(index) {
            continue;
        }
        let kind = actor.skills[index].kind;
        if kind == LllSkillKind::Burn
            || kind == LllSkillKind::Stun
            || kind == LllSkillKind::GuardBreak
        {
            let mut targets: Vec<&BattleActor> = enemies
                .iter()
                .copied()
                .filter(|e| {
                    !e.statuses.iter().any(|s| {
                        s.kind.as_str() == kind.as_str()
                            || s.kind
                                == match kind {
                                    LllSkillKind::Burn => BattleStatusKind::Burn,
                                    LllSkillKind::Stun => BattleStatusKind::Stun,
                                    _ => BattleStatusKind::GuardBreak,
                                }
                    })
                })
                .collect();
            targets.sort_by(|a, b| a.hp.cmp(&b.hp).then_with(|| a.key.cmp(&b.key)));
            if let Some(t) = targets.first() {
                return PlayerAction {
                    skill: ActionSkill::Skill(index),
                    target_key: Some(t.key.clone()),
                };
            }
            if let Some(lowest) = lowest_enemy {
                return PlayerAction {
                    skill: ActionSkill::Skill(index),
                    target_key: Some(lowest.key.clone()),
                };
            }
        }
        if kind == LllSkillKind::Overdrive && !has_status(actor, BattleStatusKind::Overdrive) {
            if let Some(lowest) = lowest_enemy {
                return PlayerAction {
                    skill: ActionSkill::Skill(index),
                    target_key: Some(lowest.key.clone()),
                };
            }
        }
        if kind == LllSkillKind::Shield {
            let mut unshielded: Vec<&BattleActor> =
                allies.iter().copied().filter(|a| a.shield == 0).collect();
            unshielded.sort_by(|a, b| {
                (a.hp as f64 / a.max_hp as f64)
                    .partial_cmp(&(b.hp as f64 / b.max_hp as f64))
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| a.key.cmp(&b.key))
            });
            if let Some(u) = unshielded.first() {
                return PlayerAction {
                    skill: ActionSkill::Skill(index),
                    target_key: Some(u.key.clone()),
                };
            }
        }
    }
    for index in [1usize, 0] {
        if !ready(index) {
            continue;
        }
        let kind = actor.skills[index].kind;
        if OFFENSIVE_KINDS.contains(&kind) {
            if let Some(lowest) = lowest_enemy {
                return PlayerAction {
                    skill: ActionSkill::Skill(index),
                    target_key: Some(lowest.key.clone()),
                };
            }
        }
    }
    if let Some(lowest) = lowest_enemy {
        return PlayerAction {
            skill: ActionSkill::Basic,
            target_key: Some(lowest.key.clone()),
        };
    }
    PlayerAction {
        skill: ActionSkill::Defend,
        target_key: None,
    }
}

/// テスト用: プレイヤー側も CPU ポリシーで操作し、終局まで進める。
pub fn simulate_battle(state: &mut BattleState) -> &mut BattleState {
    let mut guard = 0;
    while state.phase == "battle" && guard < 1000 {
        guard += 1;
        let actor = match current_actor(state).cloned() {
            Some(a) => a,
            None => break,
        };
        if actor.side != Side::Player {
            break;
        }
        let action = cpu_choose_action(state, &actor.key);
        if apply_action(state, &action).is_err() {
            break;
        }
    }
    state
}

/// オートバトル1手: 現在のプレイヤー手番に対して戦術＋行動を自動実行する。
pub fn auto_player_turn(state: &mut BattleState) -> Result<&mut BattleState, String> {
    if state.phase != "battle" {
        return Err("この対戦は終了しています。".to_string());
    }
    let actor = current_actor(state)
        .cloned()
        .ok_or("いまはプレイヤーの手番ではありません。")?;
    if actor.side != Side::Player {
        return Err("いまはプレイヤーの手番ではありません。".to_string());
    }
    if state.tactics.is_some() {
        cpu_play_tactics(state, &actor.key);
        if state.phase != "battle" {
            return Ok(state);
        }
    }
    let next_actor = match current_actor(state).cloned() {
        Some(a) => a,
        None => return Ok(state),
    };
    if next_actor.side != Side::Player {
        return Ok(state);
    }
    let action = cpu_choose_action(state, &next_actor.key);
    apply_action(state, &action)?;
    Ok(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weblib::lll_game::{ladder_deck, starter_cards};

    #[test]
    fn tactic_catalog_shape() {
        assert_eq!(tactic_cards().len(), 36);
        assert_eq!(tactic_deck_list("chain").unwrap().len(), 30);
        assert_eq!(tactic_deck_list("echo").unwrap().len(), 30);
        assert_eq!(tactic_deck_list("pursuit").unwrap().len(), 30);
        assert!(tactic_deck_list("nope").is_none());
        let c3 = tactic_card_by_id("C3").unwrap();
        assert_eq!(c3.reserve.as_ref().unwrap().trigger, "allyDamaged");
    }

    #[test]
    fn battle_runs_to_finish_deterministically() {
        let run = |seed: u32| {
            let mut state = create_battle(
                "b1",
                &starter_cards(),
                &ladder_deck(0),
                0,
                seed,
                &CreateBattleOptions::default(),
            );
            simulate_battle(&mut state);
            (state.phase.clone(), state.winner.clone(), state.log.len())
        };
        let a = run(12345);
        let b = run(12345);
        assert_eq!(a, b);
        assert_eq!(a.0, "finished");
        assert!(a.1.is_some());
    }

    #[test]
    #[allow(clippy::field_reassign_with_default)]
    fn battle_with_tactics_runs() {
        let deck = tactic_deck_list("chain");
        let mut opts = CreateBattleOptions::default();
        opts.tactic_decks = Some((deck.clone(), deck));
        let mut state = create_battle("b2", &starter_cards(), &ladder_deck(4), 4, 777, &opts);
        assert!(state.tactics.is_some());
        let mut guard = 0;
        while state.phase == "battle" && guard < 1000 {
            guard += 1;
            if auto_player_turn(&mut state).is_err() {
                break;
            }
        }
        assert_eq!(state.phase, "finished");
    }

    #[test]
    fn current_actor_is_player_during_battle() {
        let state = create_battle(
            "b3",
            &starter_cards(),
            &ladder_deck(0),
            0,
            9,
            &CreateBattleOptions::default(),
        );
        if state.phase == "battle" {
            assert_eq!(current_actor(&state).unwrap().side, Side::Player);
        }
    }
}
