//! LLL のサーバー側ストア（サーバー専用）。
//!
//! 原本: deshihito/BOT web/lib/lll/lll-server.ts
//! プロフィールと対戦状態の正本は Bot API 経由の専用テーブル
//! （lll_profiles キー=プレイヤートークン、lll_battles キー=バトルID）。
//! 読み込みは専用テーブルに無い場合のみ bot_kv（同名 namespace）へ
//! フォールバックする。Bot API 未設定時はメモリのみで動作する。
//! 原本の直列化チェーン相当として、ストア全体のロックを操作中保持する。
//! 画像鑑定の AI 言葉生成（原本 lib/deepai-code.ts の deepaiImageChat 相当）は
//! このファイル内の小さな関数として実装する。

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::Duration;

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

use crate::config::Config;
use crate::db::bot_api::{iso_from_unix_ms, unix_ms_now, BotApiClient, BotApiFilter};

use super::lll_battle::{
    apply_action, apply_tactic_play, auto_player_turn, create_battle, tactic_card_by_id,
    tactic_deck_ids, tactic_deck_list, BattleState, CreateBattleOptions, PlayerAction,
};
use super::lll_game::{
    abyss_enemy_deck, abyss_rewards, appraise_deterministic, awaken_cost, card_power_score,
    dismantle_shards as dismantle_shards_of, fallback_words, field_for_abyss_floor,
    field_for_ladder_tier, field_for_pvp_rival, js_round, ladder_deck, level_up_cost,
    limit_break_cost, make_skill, make_trait, next_tier, relic_by_id, rival_ghost_presets,
    skill2_kind_label, starter_cards, trait_default_name, validate_ai_words, AiWords,
    ImageFeatures, LllCard, LllSkillKind, LllTier, LllTraitKind, RewardBundle, ACHIEVEMENTS,
    ALL_TRAIT_KINDS, COLLECTION_CAP, DAILY_MISSIONS, LADDER_TIERS, LOGIN_BONUS_REWARDS,
    MAX_EQUIPPED_RELICS, MAX_LEVEL, MAX_LIMIT_BREAK, TUNABLE_SKILL2_KINDS, TUNE_SKILL2_COST,
    TUNE_TRAIT_COST,
};

#[derive(Debug, Clone, PartialEq)]
pub struct LllError {
    pub status: u16,
    pub message: String,
}

impl LllError {
    pub fn new(status: u16, message: &str) -> Self {
        Self {
            status,
            message: message.to_string(),
        }
    }
}

impl std::fmt::Display for LllError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for LllError {}

pub type LllResult<T> = Result<T, LllError>;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyProgress {
    pub scout: i64,
    pub wins: i64,
    pub tactics: i64,
    #[serde(rename = "weakHits")]
    pub weak_hits: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LllProfile {
    pub token: String,
    pub cards: Vec<LllCard>,
    pub team_ids: Vec<String>,
    pub shards: i64,
    pub lumen: i64,
    pub tickets: i64,
    pub cleared_tiers: Vec<i64>,
    pub wins: i64,
    pub losses: i64,
    pub draws: i64,
    pub created_at: i64,
    pub tactic_deck_id: String,
    pub custom_tactic_deck: Option<Map<String, Value>>,
    pub player_name: String,
    pub favorite_card_id: Option<String>,
    pub locked_card_ids: Vec<String>,
    pub login_streak: i64,
    pub last_login_date: Option<String>,
    pub daily_date: String,
    pub daily_progress: DailyProgress,
    pub daily_claimed: Vec<String>,
    pub achievements_claimed: Vec<String>,
    pub abyss_best_floor: i64,
    pub pvp_rating: i64,
    pub unlocked_relics: Vec<String>,
    pub equipped_relics: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LllBattleRecord {
    pub battle_id: String,
    pub token: String,
    pub tier_index: i64,
    pub mode: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub floor: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub rival_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub rival_rating: Option<i64>,
    pub state: BattleState,
    pub rewarded: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

const PROFILES_NAMESPACE: &str = "lll_profiles";
const BATTLES_NAMESPACE: &str = "lll_battles";
const LUMEN_EXCHANGE_COST: i64 = 50;
const LUMEN_EXCHANGE_SHARDS: i64 = 5;
const MAX_IMAGE_DATA_URL_LENGTH: usize = 400_000;
const AI_TIMEOUT_MS: u64 = 30_000;

// 仕様書（lll-spec-2026-11-10 §4.1）の報酬表フォールバック。
const SPEC_TIER_REWARDS: [(i64, i64, i64); 8] = [
    (10, 30, 2),
    (14, 45, 3),
    (20, 65, 4),
    (28, 90, 5),
    (38, 120, 6),
    (50, 160, 8),
    (65, 210, 10),
    (85, 280, 12),
];

/// 呼び出し側（ルート）から渡される環境。原本の env / Bot API 設定に相当。
#[derive(Clone, Copy)]
pub struct LllEnv<'a> {
    pub config: &'a Config,
    pub bot: Option<&'a BotApiClient>,
}

#[derive(Default)]
struct StoreInner {
    profiles: HashMap<String, LllProfile>,
    battles: HashMap<String, LllBattleRecord>,
}

fn store() -> &'static tokio::sync::Mutex<StoreInner> {
    static STORE: OnceLock<tokio::sync::Mutex<StoreInner>> = OnceLock::new();
    STORE.get_or_init(|| tokio::sync::Mutex::new(StoreInner::default()))
}

/* --- 乱数（原本は node:crypto の randomBytes。ここでは時刻+カウンタを
SHA-256 で伸長した自前ソースで代替する） --- */

static RNG_COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn random_bytes(n: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(n);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut block: u64 = 0;
    while out.len() < n {
        let counter = RNG_COUNTER.fetch_add(1, Ordering::Relaxed);
        let mut hasher = Sha256::new();
        hasher.update(nanos.to_le_bytes());
        hasher.update(std::process::id().to_le_bytes());
        hasher.update(counter.to_le_bytes());
        hasher.update(block.to_le_bytes());
        out.extend_from_slice(&hasher.finalize());
        block += 1;
    }
    out.truncate(n);
    out
}

fn base64url(bytes: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

pub fn new_player_token() -> String {
    base64url(&random_bytes(24))
}

fn new_battle_id() -> String {
    base64url(&random_bytes(16))
}

fn random_seed() -> u32 {
    let b = random_bytes(4);
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/* --- JST 日付 --- */

fn jst_date_string(offset_days: i64) -> String {
    let ms = unix_ms_now() + 9 * 3_600_000 + offset_days * 86_400_000;
    let days = ms.div_euclid(86_400_000);
    let (y, m, d) = crate::weblib::civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/* --- プロフィールの検証・正規化 --- */

fn is_profile(value: &Value) -> bool {
    let obj = match value.as_object() {
        Some(o) => o,
        None => return false,
    };
    obj.get("token").map(|v| v.is_string()).unwrap_or(false)
        && obj.get("cards").map(|v| v.is_array()).unwrap_or(false)
        && obj.get("teamIds").map(|v| v.is_array()).unwrap_or(false)
}

fn v_i64(value: &Value, key: &str) -> Option<i64> {
    value.get(key).and_then(|v| v.as_i64())
}

fn v_str<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(|v| v.as_str())
}

fn v_str_array(value: &Value, key: &str) -> Vec<String> {
    value
        .get(key)
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn v_i64_array(value: &Value, key: &str) -> Vec<i64> {
    value
        .get(key)
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|v| v.as_i64()).collect())
        .unwrap_or_default()
}

/// kv から読んだ旧形式プロフィールに不足フィールドの既定値を補う。
fn normalize_profile(value: &Value) -> Option<LllProfile> {
    if !is_profile(value) {
        return None;
    }
    let today = jst_date_string(0);
    let cards: Vec<LllCard> = value
        .get("cards")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|c| serde_json::from_value(c.clone()).ok())
                .collect()
        })
        .unwrap_or_default();
    let custom_deck = value.get("customTacticDeck").and_then(|v| {
        if v.is_object() {
            v.as_object().cloned()
        } else {
            None
        }
    });
    let tactic_deck_id_raw = v_str(value, "tacticDeckId").unwrap_or("");
    let valid_tactic = if tactic_deck_ids().contains(&tactic_deck_id_raw)
        || (tactic_deck_id_raw == "custom" && custom_deck.is_some())
    {
        tactic_deck_id_raw.to_string()
    } else {
        "chain".to_string()
    };
    let player_name_raw = v_str(value, "playerName").unwrap_or("");
    let player_name = if !player_name_raw.trim().is_empty() {
        player_name_raw.trim().chars().take(16).collect::<String>()
    } else {
        "調律者".to_string()
    };
    let dp = value.get("dailyProgress").cloned().unwrap_or(Value::Null);
    let unlocked_relics: Vec<String> = v_str_array(value, "unlockedRelics")
        .into_iter()
        .filter(|id| relic_by_id(id).is_some())
        .collect();
    let equipped_relics: Vec<String> = v_str_array(value, "equippedRelics")
        .into_iter()
        .filter(|id| relic_by_id(id).is_some())
        .take(MAX_EQUIPPED_RELICS)
        .collect();
    Some(LllProfile {
        token: v_str(value, "token").unwrap_or("").to_string(),
        cards,
        team_ids: v_str_array(value, "teamIds"),
        shards: v_i64(value, "shards").unwrap_or(0),
        lumen: v_i64(value, "lumen").unwrap_or(0),
        tickets: v_i64(value, "tickets").unwrap_or(3),
        cleared_tiers: v_i64_array(value, "clearedTiers"),
        wins: v_i64(value, "wins").unwrap_or(0),
        losses: v_i64(value, "losses").unwrap_or(0),
        draws: v_i64(value, "draws").unwrap_or(0),
        created_at: v_i64(value, "createdAt").unwrap_or_else(unix_ms_now),
        tactic_deck_id: valid_tactic,
        custom_tactic_deck: custom_deck,
        player_name,
        favorite_card_id: v_str(value, "favoriteCardId").map(str::to_string),
        locked_card_ids: v_str_array(value, "lockedCardIds"),
        login_streak: v_i64(value, "loginStreak").unwrap_or(0),
        last_login_date: v_str(value, "lastLoginDate").map(str::to_string),
        daily_date: v_str(value, "dailyDate")
            .map(str::to_string)
            .unwrap_or(today),
        daily_progress: DailyProgress {
            scout: v_i64(&dp, "scout").unwrap_or(0),
            wins: v_i64(&dp, "wins").unwrap_or(0),
            tactics: v_i64(&dp, "tactics").unwrap_or(0),
            weak_hits: v_i64(&dp, "weakHits").unwrap_or(0),
        },
        daily_claimed: v_str_array(value, "dailyClaimed"),
        achievements_claimed: v_str_array(value, "achievementsClaimed"),
        abyss_best_floor: v_i64(value, "abyssBestFloor").unwrap_or(0),
        pvp_rating: v_i64(value, "pvpRating").unwrap_or(1000),
        unlocked_relics,
        equipped_relics,
    })
}

fn is_battle_record(value: &Value) -> bool {
    let obj = match value.as_object() {
        Some(o) => o,
        None => return false,
    };
    obj.get("battleId").map(|v| v.is_string()).unwrap_or(false)
        && obj.get("token").map(|v| v.is_string()).unwrap_or(false)
        && obj
            .get("state")
            .map(|s| s.is_object() && s.get("phase").map(|p| p.is_string()).unwrap_or(false))
            .unwrap_or(false)
}

fn normalize_battle_record(value: &Value) -> Option<LllBattleRecord> {
    if !is_battle_record(value) {
        return None;
    }
    let state: BattleState = serde_json::from_value(value.get("state")?.clone()).ok()?;
    let mode_raw = v_str(value, "mode").unwrap_or("ladder");
    Some(LllBattleRecord {
        battle_id: v_str(value, "battleId").unwrap_or("").to_string(),
        token: v_str(value, "token").unwrap_or("").to_string(),
        tier_index: v_i64(value, "tierIndex").unwrap_or(0),
        mode: if mode_raw == "abyss" || mode_raw == "pvp" {
            mode_raw.to_string()
        } else {
            "ladder".to_string()
        },
        floor: v_i64(value, "floor"),
        rival_id: v_str(value, "rivalId").map(str::to_string),
        rival_rating: v_i64(value, "rivalRating"),
        state,
        rewarded: value
            .get("rewarded")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        created_at: v_i64(value, "createdAt").unwrap_or_else(unix_ms_now),
        updated_at: v_i64(value, "updatedAt").unwrap_or_else(unix_ms_now),
    })
}

/* --- 永続化 --- */

async fn persist_profile(env: &LllEnv<'_>, profile: &LllProfile) {
    let bot = match env.bot {
        Some(b) => b,
        None => return,
    };
    let data = serde_json::to_value(profile).unwrap_or(Value::Null);
    let _ = bot
        .table_upsert(
            PROFILES_NAMESPACE,
            json!({
                "token": profile.token,
                "data": data,
                "updated_at": iso_from_unix_ms(unix_ms_now()),
            }),
            "token",
        )
        .await;
}

async fn persist_battle(env: &LllEnv<'_>, record: &LllBattleRecord) {
    let bot = match env.bot {
        Some(b) => b,
        None => return,
    };
    let data = serde_json::to_value(record).unwrap_or(Value::Null);
    let _ = bot
        .table_upsert(
            BATTLES_NAMESPACE,
            json!({
                "id": record.battle_id,
                "data": data,
                "updated_at": iso_from_unix_ms(unix_ms_now()),
            }),
            "id",
        )
        .await;
}

/// 専用テーブルから1行読み、無ければ移行前の bot_kv へフォールバックする。
async fn read_stored_row(
    env: &LllEnv<'_>,
    table: &str,
    key_column: &str,
    key: &str,
) -> Option<Value> {
    let bot = env.bot?;
    let rows = bot
        .table_select(
            table,
            "data",
            vec![BotApiFilter::eq(key_column, json!(key))],
            1,
        )
        .await
        .ok()?;
    if let Some(first) = rows.first() {
        if let Some(data) = first.get("data") {
            if !data.is_null() {
                return Some(data.clone());
            }
        }
    }
    bot.kv_get(table, key).await.ok().flatten()
}

async fn load_profile(inner: &mut StoreInner, env: &LllEnv<'_>, token: &str) -> Option<LllProfile> {
    if let Some(cached) = inner.profiles.get(token) {
        return Some(cached.clone());
    }
    if env.bot.is_some() {
        if let Some(stored) = read_stored_row(env, PROFILES_NAMESPACE, "token", token).await {
            if let Some(profile) = normalize_profile(&stored) {
                inner.profiles.insert(token.to_string(), profile.clone());
                return Some(profile);
            }
        }
    }
    None
}

async fn load_battle(
    inner: &mut StoreInner,
    env: &LllEnv<'_>,
    battle_id: &str,
) -> Option<LllBattleRecord> {
    if let Some(cached) = inner.battles.get(battle_id) {
        return Some(cached.clone());
    }
    if env.bot.is_some() {
        if let Some(stored) = read_stored_row(env, BATTLES_NAMESPACE, "id", battle_id).await {
            if let Some(record) = normalize_battle_record(&stored) {
                inner.battles.insert(battle_id.to_string(), record.clone());
                return Some(record);
            }
        }
    }
    None
}

async fn require_profile(
    inner: &mut StoreInner,
    env: &LllEnv<'_>,
    token: &str,
) -> LllResult<LllProfile> {
    load_profile(inner, env, token).await.ok_or_else(|| {
        LllError::new(
            403,
            "プレイヤー情報が見つかりません。最初からやり直してください。",
        )
    })
}

async fn require_battle(
    inner: &mut StoreInner,
    env: &LllEnv<'_>,
    token: &str,
    battle_id: &str,
) -> LllResult<LllBattleRecord> {
    let record = load_battle(inner, env, battle_id)
        .await
        .ok_or_else(|| LllError::new(404, "対戦が見つかりません。"))?;
    if record.token != token {
        return Err(LllError::new(403, "この対戦の参加権限がありません。"));
    }
    Ok(record)
}

fn grant_rewards(profile: &mut LllProfile, reward: RewardBundle) {
    profile.shards += reward.shards;
    profile.lumen += reward.lumen;
    profile.tickets += reward.tickets;
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LoginBonus {
    pub day: i64,
    pub reward: RewardBundle,
}

fn sync_daily_and_login(profile: &mut LllProfile) -> Option<LoginBonus> {
    let today = jst_date_string(0);
    if profile.daily_date != today {
        profile.daily_date = today.clone();
        profile.daily_progress = DailyProgress::default();
        profile.daily_claimed = Vec::new();
    }
    if profile.last_login_date.as_deref() != Some(today.as_str()) {
        let yesterday = jst_date_string(-1);
        let next_streak = if profile.last_login_date.as_deref() == Some(yesterday.as_str()) {
            (profile.login_streak % LOGIN_BONUS_REWARDS.len() as i64) + 1
        } else {
            1
        };
        profile.login_streak = next_streak;
        profile.last_login_date = Some(today);
        let reward =
            LOGIN_BONUS_REWARDS[((next_streak - 1) % LOGIN_BONUS_REWARDS.len() as i64) as usize];
        grant_rewards(profile, reward);
        return Some(LoginBonus {
            day: next_streak,
            reward,
        });
    }
    None
}

/* --- プロフィール --- */

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionResult {
    pub token: String,
    pub profile: LllProfile,
    pub login_bonus: Option<LoginBonus>,
}

pub async fn get_or_create_profile(
    env: &LllEnv<'_>,
    token: Option<&str>,
) -> LllResult<SessionResult> {
    let mut inner = store().lock().await;
    if let Some(token) = token {
        let len = token.chars().count();
        if (16..=64).contains(&len) {
            if let Some(existing) = load_profile(&mut inner, env, token).await {
                let mut existing = existing;
                let login_bonus = sync_daily_and_login(&mut existing);
                if login_bonus.is_some() {
                    persist_profile(env, &existing).await;
                }
                inner
                    .profiles
                    .insert(existing.token.clone(), existing.clone());
                return Ok(SessionResult {
                    token: existing.token.clone(),
                    profile: existing,
                    login_bonus,
                });
            }
        }
    }
    let new_token = new_player_token();
    let cards = starter_cards();
    let today = jst_date_string(0);
    let mut profile = LllProfile {
        token: new_token.clone(),
        team_ids: cards.iter().map(|c| c.id.clone()).collect(),
        cards,
        shards: 0,
        lumen: 0,
        tickets: 3,
        cleared_tiers: Vec::new(),
        wins: 0,
        losses: 0,
        draws: 0,
        created_at: unix_ms_now(),
        tactic_deck_id: "chain".to_string(),
        custom_tactic_deck: None,
        player_name: "調律者".to_string(),
        favorite_card_id: None,
        locked_card_ids: Vec::new(),
        login_streak: 0,
        last_login_date: None,
        daily_date: today,
        daily_progress: DailyProgress::default(),
        daily_claimed: Vec::new(),
        achievements_claimed: Vec::new(),
        abyss_best_floor: 0,
        pvp_rating: 1000,
        unlocked_relics: Vec::new(),
        equipped_relics: Vec::new(),
    };
    profile.favorite_card_id = profile.cards.first().map(|c| c.id.clone());
    let login_bonus = sync_daily_and_login(&mut profile);
    inner.profiles.insert(new_token.clone(), profile.clone());
    persist_profile(env, &profile).await;
    Ok(SessionResult {
        token: new_token,
        profile,
        login_bonus,
    })
}

pub async fn get_profile(env: &LllEnv<'_>, token: &str) -> Option<LllProfile> {
    let mut inner = store().lock().await;
    load_profile(&mut inner, env, token).await
}

/* --- DeepAI Code 画像チャット（原本 lib/deepai-code.ts の deepaiImageChat 相当） --- */

const LANE_CANDIDATES: [&str; 7] = ["4", "5", "6", "8", "12", "3", "2"];
const DEEPAI_USER_AGENT: &str = "AGO-BOT/deepai-code-route";
const DEEPAI_SYSTEM_FALLBACK: &str =
    "あなたはDiscord上の親切なアシスタントです。日本語で簡潔かつ正確に回答してください。";
pub const DEEPAI_DEFAULT_MODEL: &str = "muse-ember";

#[derive(Debug, Clone, PartialEq)]
pub struct DeepaiModel {
    pub id: String,
    pub name: String,
    pub supports_images: bool,
}

fn deepai_instance_id() -> &'static str {
    static ID: OnceLock<String> = OnceLock::new();
    ID.get_or_init(|| {
        random_bytes(16)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    })
}

fn machine_fingerprint() -> String {
    for path in ["/sys/class/dmi/id/product_uuid", "/etc/machine-id"] {
        if let Ok(raw) = std::fs::read_to_string(path) {
            let cleaned: String = raw
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect::<String>()
                .to_lowercase();
            if !cleaned.is_empty() {
                return sha256_hex(cleaned.as_bytes());
            }
        }
    }
    String::new()
}

/// リクエストヘッダの組み立て（純関数）。
pub fn build_deepai_headers(api_key: &str, lane: Option<&str>) -> Vec<(String, String)> {
    let mut headers = vec![
        ("Api-Key".to_string(), api_key.to_string()),
        ("User-Agent".to_string(), DEEPAI_USER_AGENT.to_string()),
        (
            "X-DeepAI-Code-Instance".to_string(),
            deepai_instance_id().to_string(),
        ),
        ("Content-Type".to_string(), "application/json".to_string()),
    ];
    let fingerprint = machine_fingerprint();
    if !fingerprint.is_empty() {
        headers.push(("X-DeepAI-Code-Machine".to_string(), fingerprint));
    }
    if let Some(lane) = lane {
        headers.push(("X-DeepAI-Code-Theos".to_string(), lane.to_string()));
    }
    headers
}

fn is_free_theos(value: Option<&Value>) -> bool {
    let text = match value {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        _ => return false,
    };
    if text.is_empty() {
        return false;
    }
    text.parse::<f64>().map(|v| v == 0.0).unwrap_or(false)
}

/// モデル目録の解釈（純関数）。free ティアのみ、openai-responses は除外。
pub fn parse_deepai_models(payload: &Value) -> Vec<DeepaiModel> {
    let raw = if payload.is_array() {
        payload.as_array().cloned()
    } else {
        payload
            .get("data")
            .or_else(|| payload.get("models"))
            .and_then(|v| v.as_array())
            .cloned()
    };
    let raw = match raw {
        Some(r) => r,
        None => return Vec::new(),
    };
    let mut models: Vec<DeepaiModel> = Vec::new();
    for item in &raw {
        let record = match item.as_object() {
            Some(r) => r,
            None => continue,
        };
        let id = record
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if id.is_empty() {
            continue;
        }
        if record
            .get("api")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_lowercase()
            == "openai-responses"
        {
            continue;
        }
        if !is_free_theos(record.get("theosPerRequest")) {
            continue;
        }
        let inputs = record
            .get("input")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let supports_images = inputs.iter().any(|v| {
            matches!(v.as_str(), Some(s) if ["image", "images", "vision"].contains(&s.to_lowercase().as_str()))
        });
        let name = record
            .get("name")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(&id)
            .to_string();
        models.push(DeepaiModel {
            id,
            name,
            supports_images,
        });
    }
    models.sort_by(|a, b| a.id.cmp(&b.id));
    models
}

/// 画像チャットのリクエストボディ組み立て（純関数）。
pub fn build_image_chat_body(
    model: &str,
    image_data_url: &str,
    prompt: &str,
    max_tokens: i64,
) -> Value {
    json!({
        "model": model,
        "messages": [
            { "role": "system", "content": DEEPAI_SYSTEM_FALLBACK },
            {
                "role": "user",
                "content": [
                    { "type": "text", "text": prompt },
                    { "type": "image_url", "image_url": { "url": image_data_url } },
                ],
            },
        ],
        "max_tokens": max_tokens,
        "stream": false,
    })
}

/// Chat Completions 応答から本文を取り出す（純関数）。
pub fn extract_deepai_content(data: &Value) -> String {
    let choices = match data.get("choices").and_then(|v| v.as_array()) {
        Some(c) if !c.is_empty() => c,
        _ => return String::new(),
    };
    let content = choices[0].get("message").and_then(|m| m.get("content"));
    match content {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Array(parts)) => parts
            .iter()
            .filter_map(|p| p.get("text").and_then(|t| t.as_str()))
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .to_string(),
        _ => String::new(),
    }
}

async fn deepai_request(
    client: &reqwest::Client,
    env: &LllEnv<'_>,
    api_key: &str,
    method: reqwest::Method,
    path: &str,
    lane: Option<&str>,
    body: Option<&Value>,
) -> Option<(u16, Value)> {
    let url = format!("{}{}", env.config.deepai_base_url(), path);
    let mut req = client.request(method, &url);
    for (k, v) in build_deepai_headers(api_key, lane) {
        req = req.header(k, v);
    }
    if let Some(body) = body {
        req = req.json(body);
    }
    let response = req.send().await.ok()?;
    let status = response.status().as_u16();
    let text = response.text().await.ok()?;
    let data = serde_json::from_str::<Value>(&text).unwrap_or(Value::Null);
    Some((status, data))
}

/// 課金レーン版数を探査しつつ free モデル目録を得る。失敗時は空。
async fn fetch_free_models(env: &LllEnv<'_>, api_key: &str) -> (Option<String>, Vec<DeepaiModel>) {
    let client = match reqwest::Client::builder()
        .timeout(Duration::from_millis(AI_TIMEOUT_MS))
        .build()
    {
        Ok(c) => c,
        Err(_) => return (None, Vec::new()),
    };
    for candidate in LANE_CANDIDATES {
        let result = deepai_request(
            &client,
            env,
            api_key,
            reqwest::Method::GET,
            "/deepai_code/models",
            Some(candidate),
            None,
        )
        .await;
        match result {
            Some((426, _)) => continue,
            Some((status, data)) if status < 400 => {
                return (Some(candidate.to_string()), parse_deepai_models(&data));
            }
            _ => return (None, Vec::new()),
        }
    }
    (None, Vec::new())
}

/// deepaiImageChat 相当: 画像対応 free モデルを順に試し、最初の本文を返す。
pub async fn deepai_image_chat(
    env: &LllEnv<'_>,
    image_data_url: &str,
    prompt: &str,
    max_tokens: i64,
    model_override: Option<&str>,
) -> Option<String> {
    let api_key = env.config.deepai_api_key()?;
    let (lane, models) = fetch_free_models(env, api_key).await;
    let lane = lane?;
    let vision_ids: Vec<String> = models
        .iter()
        .filter(|m| m.supports_images)
        .map(|m| m.id.clone())
        .collect();
    let mut candidates: Vec<String> = Vec::new();
    if let Some(over) = model_override {
        candidates.push(over.to_string());
    }
    for id in vision_ids {
        if !candidates.contains(&id) {
            candidates.push(id);
        }
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_millis(AI_TIMEOUT_MS))
        .build()
        .ok()?;
    for model in &candidates {
        // フェイルクローズ: 目録で確認できないモデルは送らない
        // （modelOverride も目録に無ければ deepaiChatCompletion 相当で弾かれる）。
        if !models.iter().any(|m| &m.id == model) {
            continue;
        }
        let body = build_image_chat_body(model, image_data_url, prompt, max_tokens);
        let result = deepai_request(
            &client,
            env,
            api_key,
            reqwest::Method::POST,
            "/deepai_code/chat/completions",
            Some(&lane),
            Some(&body),
        )
        .await;
        if let Some((status, data)) = result {
            if status < 400 {
                let content = extract_deepai_content(&data);
                if !content.is_empty() {
                    return Some(content);
                }
            }
        }
    }
    None
}

/* --- スカウト（鑑定） --- */

const APPRAISE_WORDS_PROMPT: &str = "あなたは画像からトレーディングカードの「言葉」だけを作るアシスタントです。\n添付画像を見て、そのモチーフ・色・質感からカードの名前と文章を考えてください。\n数値（ステータス・威力など）はサーバーが決めるので、絶対に出力しないでください。\n出力は次の JSON だけにしてください。説明文やコードフェンスは付けないでください。\n{\"name\":\"カード名（20文字以内）\",\"flavor\":\"フレーバー文（60文字以内）\",\"skillNames\":[\"技の名前1\",\"技の名前2\"],\"traitName\":\"特性の名前\"}";

/// AI 応答本文から言葉 JSON を取り出して検証する（純関数）。
pub fn parse_appraise_words_content(content: &str) -> Option<AiWords> {
    let start = content.find('{')?;
    let end = content.rfind('}')?;
    if end < start {
        return None;
    }
    let parsed: Value = serde_json::from_str(&content[start..=end]).ok()?;
    validate_ai_words(&parsed)
}

async fn appraise_words_once(
    env: &LllEnv<'_>,
    image_data_url: &str,
    prompt: &str,
    model_override: Option<&str>,
) -> Option<AiWords> {
    let content = deepai_image_chat(env, image_data_url, prompt, 500, model_override).await?;
    parse_appraise_words_content(&content)
}

/// DeepAI でカードの言葉だけを生成する。失敗・検証 NG は None。
pub async fn appraise_words_with_deepai(env: &LllEnv<'_>, image_data_url: &str) -> Option<AiWords> {
    env.config.deepai_api_key()?;
    let override_model = std::env::var("LLL_MODEL")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty());
    let first = appraise_words_once(
        env,
        image_data_url,
        APPRAISE_WORDS_PROMPT,
        override_model.as_deref(),
    )
    .await;
    if first.is_some() {
        return first;
    }
    let retry_prompt = format!(
        "{APPRAISE_WORDS_PROMPT}\n重要: name は12文字以内、flavor は40文字以内、技名と特性名は10文字以内に短くしてください。"
    );
    appraise_words_once(
        env,
        image_data_url,
        &retry_prompt,
        override_model.as_deref(),
    )
    .await
}

fn duplicate_shards_for(tier: LllTier) -> i64 {
    // 原本 duplicateShardsFor は表の形ゆれを吸収するが、値は DUPLICATE_SHARDS と同一。
    super::lll_game::duplicate_shards(tier)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppraiseResult {
    pub profile: LllProfile,
    pub card: Option<LllCard>,
    pub duplicated: bool,
    pub shards_gained: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit_broken: Option<bool>,
    pub ai_used: bool,
}

pub async fn appraise(
    env: &LllEnv<'_>,
    token: &str,
    features: &ImageFeatures,
    image_data_url: &str,
) -> LllResult<AppraiseResult> {
    let mut inner = store().lock().await;
    let mut profile = require_profile(&mut inner, env, token).await?;
    let payload_base64 = validate_image_data_url(&json!(image_data_url))?;
    let image_bytes = base64::engine::general_purpose::STANDARD
        .decode(payload_base64.as_bytes())
        .unwrap_or_default();
    if image_bytes.is_empty() {
        return Err(LllError::new(400, "画像データを読み取れませんでした。"));
    }
    let image_sha = sha256_hex(&image_bytes);
    profile.daily_progress.scout += 1;

    // 同一画像の再スカウトはカードを増やさず欠片＋自動限界突破に変換する
    if let Some(existing_index) = profile
        .cards
        .iter()
        .position(|card| card.image_hash.as_deref() == Some(image_sha.as_str()))
    {
        let shards_gained = duplicate_shards_for(profile.cards[existing_index].tier);
        profile.shards += shards_gained;
        let mut limit_broken = false;
        let current_lb = profile.cards[existing_index].limit_break.unwrap_or(0);
        if current_lb < MAX_LIMIT_BREAK {
            profile.cards[existing_index].limit_break = Some(current_lb + 1);
            limit_broken = true;
        }
        persist_profile(env, &profile).await;
        inner
            .profiles
            .insert(profile.token.clone(), profile.clone());
        return Ok(AppraiseResult {
            profile,
            card: None,
            duplicated: true,
            shards_gained,
            limit_broken: Some(limit_broken),
            ai_used: false,
        });
    }
    if profile.cards.len() >= COLLECTION_CAP {
        return Err(LllError::new(400, "バインダーがいっぱいです"));
    }

    // AI 呼び出し中は原本も直列チェーンを保持するため、ここでも保持する。
    let ai_words = appraise_words_with_deepai(env, image_data_url).await;
    let (words, ai_used) = match ai_words {
        Some(w) => (w, true),
        None => (fallback_words(features, &image_sha), false),
    };
    let mut card = appraise_deterministic(features, &image_sha, &words, unix_ms_now());
    card.image_data_url = Some(image_data_url.to_string());
    profile.cards.push(card.clone());
    persist_profile(env, &profile).await;
    inner
        .profiles
        .insert(profile.token.clone(), profile.clone());
    Ok(AppraiseResult {
        profile,
        card: Some(card),
        duplicated: false,
        shards_gained: 0,
        limit_broken: None,
        ai_used,
    })
}

fn summon_glyphs(element: super::lll_game::LllElement) -> &'static [&'static str] {
    use super::lll_game::LllElement as E;
    match element {
        E::Fire => &["炎", "焔", "龍"],
        E::Water => &["星", "雫", "蒼"],
        E::Wind => &["嵐", "翠", "羽"],
        E::Earth => &["岩", "翠", "盾"],
        E::Light => &["光", "剣", "聖"],
        E::Dark => &["月", "影", "冠"],
    }
}

/// スカウト券を1枚消費してエリート以上確定の英霊を召喚する（画像不要ガチャ）。
pub async fn ticket_summon(env: &LllEnv<'_>, token: &str) -> LllResult<AppraiseResult> {
    let mut inner = store().lock().await;
    let mut profile = require_profile(&mut inner, env, token).await?;
    if profile.tickets < 1 {
        return Err(LllError::new(400, "スカウト券が足りません。"));
    }
    if profile.cards.len() >= COLLECTION_CAP {
        return Err(LllError::new(400, "バインダーがいっぱいです"));
    }
    profile.tickets -= 1;
    profile.daily_progress.scout += 1;

    let raw = random_bytes(16);
    let seed_hex = raw.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let u = |idx: usize| raw[idx] as f64 / 255.0;
    let is_legend = raw[0] < 52; // 約20%でレジェンド、残り80%エリート
    let features = ImageFeatures {
        hue: ((raw[1] as f64 / 255.0) * 360.0).round(),
        saturation: if is_legend {
            0.85 + u(2) * 0.14
        } else {
            0.65 + u(2) * 0.3
        },
        brightness: 0.35 + u(3) * 0.45,
        color_variance: if is_legend {
            0.5 + u(4) * 0.45
        } else {
            0.35 + u(4) * 0.5
        },
        edge_complexity: if is_legend {
            0.65 + u(5) * 0.3
        } else {
            0.45 + u(5) * 0.45
        },
        warmth: u(6),
        coolness: 1.0 - u(6),
        pixel_hash: seed_hex[..8].to_string(),
    };
    let words = fallback_words(&features, &seed_hex);
    let mut card = appraise_deterministic(&features, &seed_hex, &words, unix_ms_now());
    card.id = format!("summon_{}", &seed_hex[..14]);
    card.tier = if is_legend {
        LllTier::Legend
    } else {
        LllTier::Elite
    };
    let min_total = if is_legend { 410 } else { 350 };
    let current_total = card.stats.hp + card.stats.atk + card.stats.def + card.stats.spd;
    if current_total < min_total {
        let bonus = ((min_total - current_total) as f64 / 4.0).ceil() as i64;
        card.stats.hp += bonus;
        card.stats.atk += bonus;
        card.stats.def += bonus;
        card.stats.spd += bonus;
    }
    let glyphs = summon_glyphs(card.element);
    card.glyph = Some(glyphs[(raw[7] as usize) % glyphs.len()].to_string());
    profile.cards.push(card.clone());
    persist_profile(env, &profile).await;
    inner
        .profiles
        .insert(profile.token.clone(), profile.clone());
    Ok(AppraiseResult {
        profile,
        card: Some(card),
        duplicated: false,
        shards_gained: 0,
        limit_broken: None,
        ai_used: false,
    })
}

/* --- チーム編成・強化・コレクション管理 --- */

async fn save_profile(inner: &mut StoreInner, env: &LllEnv<'_>, profile: &LllProfile) {
    persist_profile(env, profile).await;
    inner
        .profiles
        .insert(profile.token.clone(), profile.clone());
}

pub async fn set_team(env: &LllEnv<'_>, token: &str, team_ids: &[String]) -> LllResult<LllProfile> {
    let mut inner = store().lock().await;
    let mut profile = require_profile(&mut inner, env, token).await?;
    if team_ids.len() != 3 || team_ids.iter().collect::<HashSet<_>>().len() != 3 {
        return Err(LllError::new(
            400,
            "チームは3枚の異なるカードで編成してください。",
        ));
    }
    for id in team_ids {
        if !profile.cards.iter().any(|card| &card.id == id) {
            return Err(LllError::new(
                400,
                "所持していないカードがチームに含まれています。",
            ));
        }
    }
    profile.team_ids = team_ids.to_vec();
    save_profile(&mut inner, env, &profile).await;
    Ok(profile)
}

pub async fn grow_card(
    env: &LllEnv<'_>,
    token: &str,
    card_id: &str,
) -> LllResult<(LllProfile, LllCard)> {
    let mut inner = store().lock().await;
    let mut profile = require_profile(&mut inner, env, token).await?;
    let index = profile
        .cards
        .iter()
        .position(|c| c.id == card_id)
        .ok_or_else(|| LllError::new(404, "カードが見つかりません。"))?;
    if profile.cards[index].level >= MAX_LEVEL {
        return Err(LllError::new(400, "このカードは最大レベルです。"));
    }
    let cost = level_up_cost(profile.cards[index].level);
    if profile.shards < cost {
        return Err(LllError::new(400, "欠片が足りません。"));
    }
    profile.shards -= cost;
    profile.cards[index].level += 1;
    let card = profile.cards[index].clone();
    save_profile(&mut inner, env, &profile).await;
    Ok((profile, card))
}

pub async fn limit_break_card(
    env: &LllEnv<'_>,
    token: &str,
    card_id: &str,
) -> LllResult<(LllProfile, LllCard)> {
    let mut inner = store().lock().await;
    let mut profile = require_profile(&mut inner, env, token).await?;
    let index = profile
        .cards
        .iter()
        .position(|c| c.id == card_id)
        .ok_or_else(|| LllError::new(404, "カードが見つかりません。"))?;
    let current_lb = profile.cards[index].limit_break.unwrap_or(0);
    if current_lb >= MAX_LIMIT_BREAK {
        return Err(LllError::new(400, "限界突破は最大です。"));
    }
    let cost = limit_break_cost(current_lb);
    if profile.shards < cost {
        return Err(LllError::new(400, "欠片が足りません。"));
    }
    profile.shards -= cost;
    profile.cards[index].limit_break = Some(current_lb + 1);
    let card = profile.cards[index].clone();
    save_profile(&mut inner, env, &profile).await;
    Ok((profile, card))
}

pub async fn awaken_card(
    env: &LllEnv<'_>,
    token: &str,
    card_id: &str,
) -> LllResult<(LllProfile, LllCard)> {
    let mut inner = store().lock().await;
    let mut profile = require_profile(&mut inner, env, token).await?;
    let index = profile
        .cards
        .iter()
        .position(|c| c.id == card_id)
        .ok_or_else(|| LllError::new(404, "カードが見つかりません。"))?;
    let next = next_tier(profile.cards[index].tier);
    let cost = awaken_cost(profile.cards[index].tier);
    let (next, cost) = match (next, cost) {
        (Some(n), Some(c)) => (n, c),
        _ => return Err(LllError::new(400, "これ以上覚醒できません。")),
    };
    if profile.shards < cost.0 {
        return Err(LllError::new(400, "欠片が足りません。"));
    }
    if profile.lumen < cost.1 {
        return Err(LllError::new(400, "ルーメンが足りません。"));
    }
    profile.shards -= cost.0;
    profile.lumen -= cost.1;
    let card = &mut profile.cards[index];
    card.tier = next;
    card.awakened = Some(true);
    let total = card.stats.hp + card.stats.atk + card.stats.def + card.stats.spd;
    let room = (500 - total).max(0);
    let add_each = (room / 4).min(14);
    card.stats.hp += add_each;
    card.stats.atk += add_each;
    card.stats.def += add_each;
    card.stats.spd += add_each;
    let card = profile.cards[index].clone();
    save_profile(&mut inner, env, &profile).await;
    Ok((profile, card))
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DismantleResult {
    pub profile: LllProfile,
    pub shards_gained: i64,
    pub removed_ids: Vec<String>,
}

pub async fn dismantle_cards(
    env: &LllEnv<'_>,
    token: &str,
    card_ids: &[String],
) -> LllResult<DismantleResult> {
    let mut inner = store().lock().await;
    let mut profile = require_profile(&mut inner, env, token).await?;
    let mut unique_ids: Vec<String> = Vec::new();
    for id in card_ids {
        if !unique_ids.contains(id) {
            unique_ids.push(id.clone());
        }
    }
    if unique_ids.is_empty() {
        return Err(LllError::new(400, "分解するカードを選択してください。"));
    }
    let locked_set: HashSet<&String> = profile.locked_card_ids.iter().collect();
    let team_set: HashSet<&String> = profile.team_ids.iter().collect();
    let mut to_remove: Vec<LllCard> = Vec::new();
    for id in &unique_ids {
        let card = profile
            .cards
            .iter()
            .find(|c| &c.id == id)
            .ok_or_else(|| LllError::new(404, "分解対象のカードが見つかりません。"))?;
        if team_set.contains(id) {
            return Err(LllError::new(400, "チーム編成中のカードは分解できません。"));
        }
        if locked_set.contains(id) {
            return Err(LllError::new(400, "保護中のカードは分解できません。"));
        }
        to_remove.push(card.clone());
    }
    if profile.cards.len() - to_remove.len() < 3 {
        return Err(LllError::new(
            400,
            "手持ちが3枚未満になるため分解できません。",
        ));
    }
    let mut shards_gained = 0i64;
    for card in &to_remove {
        shards_gained += dismantle_shards_of(card);
    }
    let remove_set: HashSet<&String> = unique_ids.iter().collect();
    profile.cards.retain(|c| !remove_set.contains(&c.id));
    if let Some(fav) = &profile.favorite_card_id {
        if remove_set.contains(fav) {
            profile.favorite_card_id = profile
                .team_ids
                .first()
                .cloned()
                .or_else(|| profile.cards.first().map(|c| c.id.clone()));
        }
    }
    profile.shards += shards_gained;
    save_profile(&mut inner, env, &profile).await;
    Ok(DismantleResult {
        profile,
        shards_gained,
        removed_ids: unique_ids,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LockResult {
    pub profile: LllProfile,
    pub locked: bool,
}

pub async fn toggle_lock_card(
    env: &LllEnv<'_>,
    token: &str,
    card_id: &str,
) -> LllResult<LockResult> {
    let mut inner = store().lock().await;
    let mut profile = require_profile(&mut inner, env, token).await?;
    if !profile.cards.iter().any(|c| c.id == card_id) {
        return Err(LllError::new(404, "カードが見つかりません。"));
    }
    let exists = profile.locked_card_ids.iter().any(|id| id == card_id);
    if exists {
        profile.locked_card_ids.retain(|id| id != card_id);
    } else {
        profile.locked_card_ids.push(card_id.to_string());
    }
    save_profile(&mut inner, env, &profile).await;
    Ok(LockResult {
        profile,
        locked: !exists,
    })
}

pub async fn set_favorite_card(
    env: &LllEnv<'_>,
    token: &str,
    card_id: &str,
) -> LllResult<LllProfile> {
    let mut inner = store().lock().await;
    let mut profile = require_profile(&mut inner, env, token).await?;
    if !profile.cards.iter().any(|c| c.id == card_id) {
        return Err(LllError::new(404, "カードが見つかりません。"));
    }
    profile.favorite_card_id = Some(card_id.to_string());
    save_profile(&mut inner, env, &profile).await;
    Ok(profile)
}

pub async fn set_player_name(env: &LllEnv<'_>, token: &str, name: &str) -> LllResult<LllProfile> {
    let mut inner = store().lock().await;
    let mut profile = require_profile(&mut inner, env, token).await?;
    let cleaned: String = name.trim().chars().take(16).collect();
    if cleaned.is_empty() {
        return Err(LllError::new(400, "プレイヤー名を入力してください。"));
    }
    profile.player_name = cleaned;
    save_profile(&mut inner, env, &profile).await;
    Ok(profile)
}

pub async fn set_custom_tactic_deck(
    env: &LllEnv<'_>,
    token: &str,
    counts: &Map<String, Value>,
) -> LllResult<LllProfile> {
    let mut inner = store().lock().await;
    let mut profile = require_profile(&mut inner, env, token).await?;
    let mut total = 0i64;
    let mut normalized = Map::new();
    for (card_id, raw) in counts {
        if tactic_card_by_id(card_id).is_none() {
            return Err(LllError::new(
                400,
                &format!("不明な戦術カードIDです: {card_id}"),
            ));
        }
        let raw_count = raw.as_i64();
        let is_integer = raw.is_i64() || raw.as_u64().is_some();
        if !is_integer || raw_count.map(|c| !(0..=3).contains(&c)).unwrap_or(true) {
            return Err(LllError::new(400, "同名カードは0〜3枚にしてください。"));
        }
        let raw_count = raw_count.unwrap();
        if raw_count > 0 {
            normalized.insert(card_id.clone(), json!(raw_count));
            total += raw_count;
        }
    }
    if total != 30 {
        return Err(LllError::new(
            400,
            &format!("戦術デッキはちょうど30枚にしてください（現在 {total} 枚）。"),
        ));
    }
    profile.custom_tactic_deck = Some(normalized);
    profile.tactic_deck_id = "custom".to_string();
    save_profile(&mut inner, env, &profile).await;
    Ok(profile)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExchangeResult {
    pub profile: LllProfile,
    pub shards_gained: i64,
    pub lumen_spent: i64,
}

pub async fn exchange_lumen(env: &LllEnv<'_>, token: &str) -> LllResult<ExchangeResult> {
    let mut inner = store().lock().await;
    let mut profile = require_profile(&mut inner, env, token).await?;
    if profile.lumen < LUMEN_EXCHANGE_COST {
        return Err(LllError::new(400, "ルーメンが足りません。"));
    }
    profile.lumen -= LUMEN_EXCHANGE_COST;
    profile.shards += LUMEN_EXCHANGE_SHARDS;
    save_profile(&mut inner, env, &profile).await;
    Ok(ExchangeResult {
        profile,
        shards_gained: LUMEN_EXCHANGE_SHARDS,
        lumen_spent: LUMEN_EXCHANGE_COST,
    })
}

/* --- 遺物（アーティファクト）・カード調律 --- */

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CraftRelicResult {
    pub profile: LllProfile,
    pub relic: super::lll_game::LllRelicDef,
}

pub async fn craft_relic(
    env: &LllEnv<'_>,
    token: &str,
    relic_id: &str,
) -> LllResult<CraftRelicResult> {
    let mut inner = store().lock().await;
    let mut profile = require_profile(&mut inner, env, token).await?;
    let relic =
        relic_by_id(relic_id).ok_or_else(|| LllError::new(404, "遺物が見つかりません。"))?;
    if profile.unlocked_relics.iter().any(|id| id == relic_id) {
        return Err(LllError::new(400, "この遺物はすでに鍛造済みです。"));
    }
    if profile.shards < relic.craft_shards {
        return Err(LllError::new(400, "欠片が足りません。"));
    }
    if profile.lumen < relic.craft_lumen {
        return Err(LllError::new(400, "ルーメンが足りません。"));
    }
    profile.shards -= relic.craft_shards;
    profile.lumen -= relic.craft_lumen;
    profile.unlocked_relics.push(relic_id.to_string());
    if profile.equipped_relics.len() < MAX_EQUIPPED_RELICS {
        profile.equipped_relics.push(relic_id.to_string());
    }
    save_profile(&mut inner, env, &profile).await;
    Ok(CraftRelicResult {
        profile,
        relic: relic.clone(),
    })
}

pub async fn equip_relics(
    env: &LllEnv<'_>,
    token: &str,
    relic_ids: &[String],
) -> LllResult<LllProfile> {
    let mut inner = store().lock().await;
    let mut profile = require_profile(&mut inner, env, token).await?;
    let mut unique: Vec<String> = Vec::new();
    for id in relic_ids {
        if !unique.contains(id) {
            unique.push(id.clone());
        }
    }
    if unique.len() > MAX_EQUIPPED_RELICS {
        return Err(LllError::new(
            400,
            &format!("遺物は最大{MAX_EQUIPPED_RELICS}つまで装備できます。"),
        ));
    }
    for id in &unique {
        if relic_by_id(id).is_none() {
            return Err(LllError::new(400, "不明な遺物IDです。"));
        }
        if !profile.unlocked_relics.contains(id) {
            return Err(LllError::new(400, "未鍛造の遺物は装備できません。"));
        }
    }
    profile.equipped_relics = unique;
    save_profile(&mut inner, env, &profile).await;
    Ok(profile)
}

pub async fn tune_card_trait(
    env: &LllEnv<'_>,
    token: &str,
    card_id: &str,
    trait_kind: LllTraitKind,
) -> LllResult<(LllProfile, LllCard)> {
    let mut inner = store().lock().await;
    let mut profile = require_profile(&mut inner, env, token).await?;
    let index = profile
        .cards
        .iter()
        .position(|c| c.id == card_id)
        .ok_or_else(|| LllError::new(404, "カードが見つかりません。"))?;
    if !ALL_TRAIT_KINDS.contains(&trait_kind) {
        return Err(LllError::new(400, "特性の指定が正しくありません。"));
    }
    if profile.cards[index].trait_.kind == trait_kind {
        return Err(LllError::new(400, "すでに同じ特性が設定されています。"));
    }
    if profile.shards < TUNE_TRAIT_COST.0 {
        return Err(LllError::new(400, "欠片が足りません。"));
    }
    if profile.lumen < TUNE_TRAIT_COST.1 {
        return Err(LllError::new(400, "ルーメンが足りません。"));
    }
    profile.shards -= TUNE_TRAIT_COST.0;
    profile.lumen -= TUNE_TRAIT_COST.1;
    profile.cards[index].trait_ = make_trait(trait_default_name(trait_kind), trait_kind);
    let card = profile.cards[index].clone();
    save_profile(&mut inner, env, &profile).await;
    Ok((profile, card))
}

pub async fn tune_card_skill2(
    env: &LllEnv<'_>,
    token: &str,
    card_id: &str,
    skill_kind: LllSkillKind,
) -> LllResult<(LllProfile, LllCard)> {
    let mut inner = store().lock().await;
    let mut profile = require_profile(&mut inner, env, token).await?;
    let index = profile
        .cards
        .iter()
        .position(|c| c.id == card_id)
        .ok_or_else(|| LllError::new(404, "カードが見つかりません。"))?;
    if !TUNABLE_SKILL2_KINDS.contains(&skill_kind) {
        return Err(LllError::new(400, "技2の効果種別が正しくありません。"));
    }
    if profile.cards[index].skills[1].kind == skill_kind {
        return Err(LllError::new(400, "すでに同じ効果種別の技2です。"));
    }
    if profile.shards < TUNE_SKILL2_COST.0 {
        return Err(LllError::new(400, "欠片が足りません。"));
    }
    if profile.lumen < TUNE_SKILL2_COST.1 {
        return Err(LllError::new(400, "ルーメンが足りません。"));
    }
    profile.shards -= TUNE_SKILL2_COST.0;
    profile.lumen -= TUNE_SKILL2_COST.1;
    let prev = profile.cards[index].skills[1].clone();
    let base_name = if !prev.name.trim().is_empty() {
        prev.name.clone()
    } else {
        skill2_kind_label(skill_kind).to_string()
    };
    let power = if prev.power != 0 { prev.power } else { 85 };
    let cooldown = if prev.cooldown != 0 { prev.cooldown } else { 2 };
    profile.cards[index].skills[1] = make_skill(&base_name, skill_kind, power, cooldown);
    let card = profile.cards[index].clone();
    save_profile(&mut inner, env, &profile).await;
    Ok((profile, card))
}

/* --- ミッション / 実績 --- */

fn is_achievement_eligible(profile: &LllProfile, id: &str) -> bool {
    match id {
        "ach_cards_5" => profile.cards.len() >= 5,
        "ach_cards_12" => profile.cards.len() >= 12,
        "ach_wins_5" => profile.wins >= 5,
        "ach_wins_10" => profile.wins >= 10,
        "ach_legend_1" => profile.cards.iter().any(|c| c.tier == LllTier::Legend),
        "ach_lv10_1" => profile.cards.iter().any(|c| c.level >= MAX_LEVEL),
        "ach_abyss_5" => profile.abyss_best_floor >= 5,
        "ach_relic_1" => !profile.unlocked_relics.is_empty(),
        _ => false,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ClaimResult {
    pub profile: LllProfile,
    pub reward: RewardBundle,
}

pub async fn claim_mission(
    env: &LllEnv<'_>,
    token: &str,
    kind: &str,
    id: &str,
) -> LllResult<ClaimResult> {
    let mut inner = store().lock().await;
    let mut profile = require_profile(&mut inner, env, token).await?;
    let _ = sync_daily_and_login(&mut profile);
    if kind == "daily" {
        let def = DAILY_MISSIONS
            .iter()
            .find(|m| m.id == id)
            .ok_or_else(|| LllError::new(404, "デイリーミッションが見つかりません。"))?;
        if profile.daily_claimed.iter().any(|c| c == id) {
            return Err(LllError::new(400, "この報酬は受け取り済みです。"));
        }
        let progress = match def.metric {
            "scout" => profile.daily_progress.scout,
            "wins" => profile.daily_progress.wins,
            "tactics" => profile.daily_progress.tactics,
            _ => profile.daily_progress.weak_hits,
        };
        if progress < def.target {
            return Err(LllError::new(400, "まだ達成条件を満たしていません。"));
        }
        profile.daily_claimed.push(id.to_string());
        grant_rewards(&mut profile, def.reward);
        let reward = def.reward;
        save_profile(&mut inner, env, &profile).await;
        return Ok(ClaimResult { profile, reward });
    }
    let ach = ACHIEVEMENTS
        .iter()
        .find(|a| a.id == id)
        .ok_or_else(|| LllError::new(404, "実績が見つかりません。"))?;
    if profile.achievements_claimed.iter().any(|c| c == id) {
        return Err(LllError::new(400, "この実績報酬は受け取り済みです。"));
    }
    if !is_achievement_eligible(&profile, id) {
        return Err(LllError::new(400, "実績条件を満たしていません。"));
    }
    profile.achievements_claimed.push(id.to_string());
    grant_rewards(&mut profile, ach.reward);
    let reward = ach.reward;
    save_profile(&mut inner, env, &profile).await;
    Ok(ClaimResult { profile, reward })
}

/* --- バトル（アリーナ / 深淵 / 模擬PvP） --- */

fn resolve_player_tactic_list(
    profile: &LllProfile,
    tactic_deck_id: Option<&str>,
) -> Option<Vec<String>> {
    let chosen = tactic_deck_id.unwrap_or(&profile.tactic_deck_id);
    if chosen == "custom" {
        let custom = match &profile.custom_tactic_deck {
            Some(c) => c,
            None => return tactic_deck_list("chain"),
        };
        let mut out: Vec<String> = Vec::new();
        for (card_id, count) in custom {
            let count = count.as_i64().unwrap_or(0);
            for _ in 0..count {
                out.push(card_id.clone());
            }
        }
        return if out.len() == 30 {
            Some(out)
        } else {
            tactic_deck_list("chain")
        };
    }
    tactic_deck_list(chosen)
}

fn tier_rewards(tier_index: i64) -> (i64, i64, i64) {
    let fallback = if (0..8).contains(&tier_index) {
        SPEC_TIER_REWARDS[tier_index as usize]
    } else {
        (0, 0, 0)
    };
    match LADDER_TIERS.get(tier_index as usize) {
        Some(tier) => (tier.win_shards, tier.win_lumen, tier.lose_shards),
        None => fallback,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BattleOutcome {
    Win,
    Lose,
    Draw,
}

/// 終了状態から勝敗を取り出す。エンジンの表現ゆれをここで吸収する。
fn battle_outcome(state: &BattleState) -> BattleOutcome {
    match state.winner.as_deref() {
        Some("player") => BattleOutcome::Win,
        Some("cpu") => BattleOutcome::Lose,
        _ => BattleOutcome::Draw,
    }
}

/// クライアントへ返す対戦ビュー（CPU 側の秘匿情報を落とす）。
pub fn public_battle(state: &BattleState) -> Value {
    let mut view = serde_json::to_value(state).unwrap_or(Value::Null);
    if let Some(tactics) = view.get_mut("tactics") {
        if let Some(player) = tactics.get_mut("player") {
            let deck_count = player
                .get("deck")
                .and_then(|d| d.as_array())
                .map(|a| a.len())
                .unwrap_or(0);
            player["deckCount"] = json!(deck_count);
            player["deck"] = json!([]);
            player["lastPlayedEffects"] = Value::Null;
        }
        if let Some(cpu) = tactics.get_mut("cpu") {
            let hand_count = cpu
                .get("hand")
                .and_then(|d| d.as_array())
                .map(|a| a.len())
                .unwrap_or(0);
            let deck_count = cpu
                .get("deck")
                .and_then(|d| d.as_array())
                .map(|a| a.len())
                .unwrap_or(0);
            let reserve_count = cpu
                .get("reserves")
                .and_then(|d| d.as_array())
                .map(|a| a.len())
                .unwrap_or(0);
            cpu["handCount"] = json!(hand_count);
            cpu["hand"] = json!([]);
            cpu["deckCount"] = json!(deck_count);
            cpu["deck"] = json!([]);
            cpu["reserveCount"] = json!(reserve_count);
            cpu["reserves"] = json!([]);
            cpu["lastPlayedEffects"] = Value::Null;
        }
        tactics["stack"] = json!([]);
        tactics["effectDepth"] = json!(0);
    }
    view
}

fn track_events_in_profile(profile: &mut LllProfile, state: &BattleState, from_log_index: usize) {
    for event in state.log.iter().skip(from_log_index) {
        if event.type_ == "damage"
            && event
                .actor_key
                .as_deref()
                .map(|k| k.starts_with("player_"))
                .unwrap_or(false)
            && event.affinity.map(|a| a >= 1.25).unwrap_or(false)
        {
            profile.daily_progress.weak_hits += 1;
        }
    }
}

/// 終局していたら報酬を1回だけ付与する（モード別・行動・戦術プレイ共通）。
async fn settle_if_finished(
    inner: &mut StoreInner,
    env: &LllEnv<'_>,
    profile: &mut LllProfile,
    record: &mut LllBattleRecord,
) {
    if record.state.phase != "finished" || record.rewarded {
        return;
    }
    record.rewarded = true;
    let outcome = battle_outcome(&record.state);

    if record.mode == "abyss" {
        let floor = record.floor.unwrap_or(1);
        let rew = abyss_rewards(floor);
        match outcome {
            BattleOutcome::Win => {
                let first_clear = floor > profile.abyss_best_floor;
                let mult = if first_clear { 1.5 } else { 1.0 };
                profile.shards += js_round(rew.0 as f64 * mult);
                profile.lumen += js_round(rew.1 as f64 * mult);
                if first_clear {
                    profile.tickets += rew.2;
                    profile.abyss_best_floor = floor;
                }
                profile.wins += 1;
                profile.daily_progress.wins += 1;
            }
            BattleOutcome::Lose => {
                profile.shards += ((rew.0 as f64 * 0.25).floor() as i64).max(4);
                profile.losses += 1;
            }
            BattleOutcome::Draw => {
                profile.shards += ((rew.0 as f64 * 0.2).floor() as i64).max(3);
                profile.draws += 1;
            }
        }
        persist_profile(env, profile).await;
        inner
            .profiles
            .insert(profile.token.clone(), profile.clone());
        return;
    }

    if record.mode == "pvp" {
        let rival_rating = record.rival_rating.unwrap_or(1000);
        let expected = 1.0 / (1.0 + 10f64.powf((rival_rating - profile.pvp_rating) as f64 / 400.0));
        let score = match outcome {
            BattleOutcome::Win => 1.0,
            BattleOutcome::Draw => 0.5,
            BattleOutcome::Lose => 0.0,
        };
        let delta = js_round(32.0 * (score - expected));
        profile.pvp_rating = (profile.pvp_rating + delta).max(800);
        match outcome {
            BattleOutcome::Win => {
                profile.shards += 24;
                profile.lumen += 90;
                profile.wins += 1;
                profile.daily_progress.wins += 1;
            }
            BattleOutcome::Lose => {
                profile.shards += 8;
                profile.lumen += 20;
                profile.losses += 1;
            }
            BattleOutcome::Draw => {
                profile.shards += 12;
                profile.draws += 1;
            }
        }
        persist_profile(env, profile).await;
        inner
            .profiles
            .insert(profile.token.clone(), profile.clone());
        return;
    }

    let rewards = tier_rewards(record.tier_index);
    match outcome {
        BattleOutcome::Win => {
            let first_clear = !profile.cleared_tiers.contains(&record.tier_index);
            let multiplier = if first_clear { 2 } else { 1 };
            profile.shards += rewards.0 * multiplier;
            profile.lumen += rewards.1 * multiplier;
            if first_clear {
                profile.cleared_tiers.push(record.tier_index);
                profile.cleared_tiers.sort();
            }
            profile.wins += 1;
            profile.daily_progress.wins += 1;
        }
        BattleOutcome::Lose => {
            profile.shards += rewards.2;
            profile.losses += 1;
        }
        BattleOutcome::Draw => {
            profile.shards += rewards.2 / 2;
            profile.draws += 1;
        }
    }
    persist_profile(env, profile).await;
    inner
        .profiles
        .insert(profile.token.clone(), profile.clone());
}

fn get_validated_team(profile: &LllProfile) -> LllResult<Vec<LllCard>> {
    let mut team_cards: Vec<LllCard> = Vec::new();
    for id in &profile.team_ids {
        if let Some(card) = profile.cards.iter().find(|c| &c.id == id) {
            team_cards.push(card.clone());
        }
    }
    if team_cards.len() != 3 {
        return Err(LllError::new(400, "チームは3枚で編成してください。"));
    }
    Ok(team_cards)
}

fn apply_tactic_selection(profile: &mut LllProfile, tactic_deck_id: Option<&str>) -> LllResult<()> {
    let tactic_deck_id = match tactic_deck_id {
        Some(id) => id,
        None => return Ok(()),
    };
    let valid = tactic_deck_ids().contains(&tactic_deck_id)
        || (tactic_deck_id == "custom" && profile.custom_tactic_deck.is_some());
    if !valid {
        return Err(LllError::new(400, "戦術デッキの指定が正しくありません。"));
    }
    if tactic_deck_id != profile.tactic_deck_id {
        profile.tactic_deck_id = tactic_deck_id.to_string();
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartBattleResult {
    pub battle_id: String,
    pub battle: Value,
}

#[allow(clippy::field_reassign_with_default)]
pub async fn start_battle(
    env: &LllEnv<'_>,
    token: &str,
    tier_index: i64,
    tactic_deck_id: Option<&str>,
) -> LllResult<StartBattleResult> {
    let mut inner = store().lock().await;
    let mut profile = require_profile(&mut inner, env, token).await?;
    if tier_index < 0 || tier_index >= LADDER_TIERS.len() as i64 {
        return Err(LllError::new(400, "ティアの指定が正しくありません。"));
    }
    let highest_unlocked = profile.cleared_tiers.iter().max().copied().unwrap_or(-1) + 1;
    if tier_index > highest_unlocked {
        return Err(LllError::new(400, "このティアはまだ解放されていません。"));
    }
    let team_cards = get_validated_team(&profile)?;
    apply_tactic_selection(&mut profile, tactic_deck_id)?;
    persist_profile(env, &profile).await;
    inner
        .profiles
        .insert(profile.token.clone(), profile.clone());
    let enemy_deck_id = super::lll_battle::enemy_tactic_deck_by_tier(tier_index);
    let battle_id = new_battle_id();
    let mut options = CreateBattleOptions::default();
    options.mode = Some("ladder".to_string());
    options.title = Some(LADDER_TIERS[tier_index as usize].name.to_string());
    options.field_id = Some(field_for_ladder_tier(tier_index));
    options.player_relics = profile.equipped_relics.clone();
    options.tactic_decks = Some((
        resolve_player_tactic_list(&profile, tactic_deck_id),
        enemy_deck_id.and_then(tactic_deck_list),
    ));
    let state = create_battle(
        &battle_id,
        &team_cards,
        &ladder_deck(tier_index),
        tier_index,
        random_seed(),
        &options,
    );
    let now = unix_ms_now();
    let record = LllBattleRecord {
        battle_id: battle_id.clone(),
        token: token.to_string(),
        tier_index,
        mode: "ladder".to_string(),
        floor: None,
        rival_id: None,
        rival_rating: None,
        state,
        rewarded: false,
        created_at: now,
        updated_at: now,
    };
    let battle_view = public_battle(&record.state);
    persist_battle(env, &record).await;
    inner.battles.insert(battle_id.clone(), record);
    Ok(StartBattleResult {
        battle_id,
        battle: battle_view,
    })
}

#[allow(clippy::field_reassign_with_default)]
pub async fn start_abyss_battle(
    env: &LllEnv<'_>,
    token: &str,
    floor: i64,
    tactic_deck_id: Option<&str>,
) -> LllResult<StartBattleResult> {
    let mut inner = store().lock().await;
    let mut profile = require_profile(&mut inner, env, token).await?;
    if floor < 1 || floor > profile.abyss_best_floor + 1 {
        return Err(LllError::new(400, "この階層はまだ解放されていません。"));
    }
    let team_cards = get_validated_team(&profile)?;
    apply_tactic_selection(&mut profile, tactic_deck_id)?;
    persist_profile(env, &profile).await;
    inner
        .profiles
        .insert(profile.token.clone(), profile.clone());
    let enemy_deck_id = if floor >= 10 {
        Some("pursuit")
    } else if floor >= 4 {
        Some("chain")
    } else {
        None
    };
    let battle_id = new_battle_id();
    let mut options = CreateBattleOptions::default();
    options.mode = Some("abyss".to_string());
    options.floor = Some(floor);
    options.title = Some(format!(
        "深淵 第{floor}階層{}",
        if floor % 5 == 0 { "（BOSS）" } else { "" }
    ));
    options.field_id = Some(field_for_abyss_floor(floor));
    options.player_relics = profile.equipped_relics.clone();
    options.tactic_decks = Some((
        resolve_player_tactic_list(&profile, tactic_deck_id),
        enemy_deck_id.and_then(tactic_deck_list),
    ));
    let tier_index = floor.min(7);
    let state = create_battle(
        &battle_id,
        &team_cards,
        &abyss_enemy_deck(floor),
        tier_index,
        random_seed(),
        &options,
    );
    let now = unix_ms_now();
    let record = LllBattleRecord {
        battle_id: battle_id.clone(),
        token: token.to_string(),
        tier_index,
        mode: "abyss".to_string(),
        floor: Some(floor),
        rival_id: None,
        rival_rating: None,
        state,
        rewarded: false,
        created_at: now,
        updated_at: now,
    };
    let battle_view = public_battle(&record.state);
    persist_battle(env, &record).await;
    inner.battles.insert(battle_id.clone(), record);
    Ok(StartBattleResult {
        battle_id,
        battle: battle_view,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PvpRivalSummary {
    pub id: String,
    pub player_name: String,
    pub title: String,
    pub rating: i64,
    pub tactic_deck_id: String,
    pub power_score: i64,
    pub cards: Vec<LllCard>,
}

fn resolve_cached_rival_map(inner: &StoreInner, exclude_token: &str) -> Vec<PvpRivalSummary> {
    let mut out: Vec<PvpRivalSummary> = Vec::new();
    for preset in rival_ghost_presets() {
        let power_score = preset.cards.iter().map(card_power_score).sum();
        out.push(PvpRivalSummary {
            id: preset.id.to_string(),
            player_name: preset.player_name.to_string(),
            title: preset.title.to_string(),
            rating: preset.rating,
            tactic_deck_id: preset.tactic_deck_id.to_string(),
            power_score,
            cards: preset.cards,
        });
    }
    let mut added = 0;
    for p in inner.profiles.values() {
        if p.token == exclude_token || added >= 5 {
            continue;
        }
        let mut team: Vec<LllCard> = Vec::new();
        for id in &p.team_ids {
            if let Some(c) = p.cards.iter().find(|card| &card.id == id) {
                team.push(c.clone());
            }
        }
        if team.len() != 3 {
            continue;
        }
        let id = format!("player_{}", &sha256_hex(p.token.as_bytes())[..12]);
        let power_score = team.iter().map(card_power_score).sum();
        let cards: Vec<LllCard> = team
            .into_iter()
            .map(|mut c| {
                c.image_data_url = None; // 帯域節約
                c
            })
            .collect();
        out.push(PvpRivalSummary {
            id,
            player_name: if p.player_name.is_empty() {
                "調律者".to_string()
            } else {
                p.player_name.clone()
            },
            title: format!("模擬対戦ユーザー ({}勝)", p.wins),
            rating: if p.pvp_rating != 0 {
                p.pvp_rating
            } else {
                1000
            },
            tactic_deck_id: if tactic_deck_ids().contains(&p.tactic_deck_id.as_str()) {
                p.tactic_deck_id.clone()
            } else {
                "chain".to_string()
            },
            power_score,
            cards,
        });
        added += 1;
    }
    out
}

pub async fn list_pvp_rivals(env: &LllEnv<'_>, token: &str) -> LllResult<Vec<PvpRivalSummary>> {
    let mut inner = store().lock().await;
    require_profile(&mut inner, env, token).await?;
    Ok(resolve_cached_rival_map(&inner, token))
}

#[allow(clippy::field_reassign_with_default)]
pub async fn start_pvp_battle(
    env: &LllEnv<'_>,
    token: &str,
    rival_id: &str,
    tactic_deck_id: Option<&str>,
) -> LllResult<StartBattleResult> {
    let mut inner = store().lock().await;
    let mut profile = require_profile(&mut inner, env, token).await?;
    let rivals = resolve_cached_rival_map(&inner, token);
    let rival = rivals
        .iter()
        .find(|r| r.id == rival_id)
        .cloned()
        .ok_or_else(|| LllError::new(404, "対戦相手が見つかりません。"))?;
    let team_cards = get_validated_team(&profile)?;
    apply_tactic_selection(&mut profile, tactic_deck_id)?;
    persist_profile(env, &profile).await;
    inner
        .profiles
        .insert(profile.token.clone(), profile.clone());
    let battle_id = new_battle_id();
    let mut options = CreateBattleOptions::default();
    options.mode = Some("pvp".to_string());
    options.rival_name = Some(rival.player_name.clone());
    options.title = Some(format!("模擬PvP vs {}", rival.player_name));
    options.field_id = Some(field_for_pvp_rival(rival_id));
    options.player_relics = profile.equipped_relics.clone();
    options.tactic_decks = Some((
        resolve_player_tactic_list(&profile, tactic_deck_id),
        tactic_deck_list(&rival.tactic_deck_id),
    ));
    let state = create_battle(
        &battle_id,
        &team_cards,
        &rival.cards,
        7,
        random_seed(),
        &options,
    );
    let now = unix_ms_now();
    let record = LllBattleRecord {
        battle_id: battle_id.clone(),
        token: token.to_string(),
        tier_index: 7,
        mode: "pvp".to_string(),
        floor: None,
        rival_id: Some(rival_id.to_string()),
        rival_rating: Some(rival.rating),
        state,
        rewarded: false,
        created_at: now,
        updated_at: now,
    };
    let battle_view = public_battle(&record.state);
    persist_battle(env, &record).await;
    inner.battles.insert(battle_id.clone(), record);
    Ok(StartBattleResult {
        battle_id,
        battle: battle_view,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BattleAndProfile {
    pub battle: Value,
    pub profile: LllProfile,
}

pub async fn battle_action(
    env: &LllEnv<'_>,
    token: &str,
    battle_id: &str,
    action: &PlayerAction,
) -> LllResult<BattleAndProfile> {
    let mut inner = store().lock().await;
    let mut profile = require_profile(&mut inner, env, token).await?;
    let mut record = require_battle(&mut inner, env, token, battle_id).await?;
    if record.state.phase == "finished" && record.rewarded {
        return Ok(BattleAndProfile {
            battle: public_battle(&record.state),
            profile,
        });
    }
    let prev_log_len = record.state.log.len();
    if let Err(message) = apply_action(&mut record.state, action) {
        return Err(LllError::new(400, &message));
    }
    record.updated_at = unix_ms_now();
    track_events_in_profile(&mut profile, &record.state, prev_log_len);
    settle_if_finished(&mut inner, env, &mut profile, &mut record).await;
    persist_profile(env, &profile).await;
    inner
        .profiles
        .insert(profile.token.clone(), profile.clone());
    persist_battle(env, &record).await;
    let battle = public_battle(&record.state);
    inner.battles.insert(battle_id.to_string(), record);
    Ok(BattleAndProfile { battle, profile })
}

/// 戦術カードのプレイ。手番は進まず、同じアクターの戦術フェイズが続く。
pub async fn battle_tactic(
    env: &LllEnv<'_>,
    token: &str,
    battle_id: &str,
    card_id: &str,
) -> LllResult<BattleAndProfile> {
    let mut inner = store().lock().await;
    let mut profile = require_profile(&mut inner, env, token).await?;
    let mut record = require_battle(&mut inner, env, token, battle_id).await?;
    if record.state.phase == "finished" && record.rewarded {
        return Ok(BattleAndProfile {
            battle: public_battle(&record.state),
            profile,
        });
    }
    let prev_log_len = record.state.log.len();
    if let Err(message) = apply_tactic_play(&mut record.state, card_id) {
        return Err(LllError::new(400, &message));
    }
    profile.daily_progress.tactics += 1;
    record.updated_at = unix_ms_now();
    track_events_in_profile(&mut profile, &record.state, prev_log_len);
    settle_if_finished(&mut inner, env, &mut profile, &mut record).await;
    persist_profile(env, &profile).await;
    inner
        .profiles
        .insert(profile.token.clone(), profile.clone());
    persist_battle(env, &record).await;
    let battle = public_battle(&record.state);
    inner.battles.insert(battle_id.to_string(), record);
    Ok(BattleAndProfile { battle, profile })
}

/// オートバトル1手（サーバー権威で戦術＋最善手を実行）。
pub async fn battle_auto_step(
    env: &LllEnv<'_>,
    token: &str,
    battle_id: &str,
) -> LllResult<BattleAndProfile> {
    let mut inner = store().lock().await;
    let mut profile = require_profile(&mut inner, env, token).await?;
    let mut record = require_battle(&mut inner, env, token, battle_id).await?;
    if record.state.phase == "finished" && record.rewarded {
        return Ok(BattleAndProfile {
            battle: public_battle(&record.state),
            profile,
        });
    }
    let prev_log_len = record.state.log.len();
    if let Err(message) = auto_player_turn(&mut record.state) {
        return Err(LllError::new(400, &message));
    }
    record.updated_at = unix_ms_now();
    track_events_in_profile(&mut profile, &record.state, prev_log_len);
    settle_if_finished(&mut inner, env, &mut profile, &mut record).await;
    persist_profile(env, &profile).await;
    inner
        .profiles
        .insert(profile.token.clone(), profile.clone());
    persist_battle(env, &record).await;
    let battle = public_battle(&record.state);
    inner.battles.insert(battle_id.to_string(), record);
    Ok(BattleAndProfile { battle, profile })
}

pub async fn get_battle(env: &LllEnv<'_>, token: &str, battle_id: &str) -> LllResult<Value> {
    let mut inner = store().lock().await;
    let record = require_battle(&mut inner, env, token, battle_id).await?;
    Ok(public_battle(&record.state))
}

/* --- 入力検証（BALKU の手書き parse 流儀） --- */

fn as_body(value: &Value) -> LllResult<&Map<String, Value>> {
    value
        .as_object()
        .ok_or_else(|| LllError::new(400, "リクエストの形式が正しくありません。"))
}

pub fn parse_token(value: Option<&Value>) -> LllResult<String> {
    match value {
        Some(Value::String(s)) => {
            let len = s.chars().count();
            if (16..=64).contains(&len) {
                Ok(s.clone())
            } else {
                Err(LllError::new(400, "トークンが正しくありません。"))
            }
        }
        _ => Err(LllError::new(400, "トークンが正しくありません。")),
    }
}

/// セッション開始ボディ。トークンが不正・欠如なら新規扱い（None）。
pub fn parse_session_body(body: Option<&Value>) -> Option<String> {
    let data = body?.as_object()?;
    match data.get("token") {
        Some(Value::String(s)) => {
            let len = s.chars().count();
            if (16..=64).contains(&len) {
                Some(s.clone())
            } else {
                None
            }
        }
        _ => None,
    }
}

/// 画像特徴量の検証。未知の数値フィールドはそのまま通す（型付き構造では無視）。
pub fn parse_features(value: Option<&Value>) -> LllResult<ImageFeatures> {
    let data = match value {
        Some(v) if v.is_object() => v.as_object().unwrap(),
        _ => return Err(LllError::new(400, "画像の特徴量が正しくありません。")),
    };
    for (key, field_value) in data {
        let number = match field_value.as_f64() {
            Some(n) if n.is_finite() => n,
            _ => return Err(LllError::new(400, "画像の特徴量が正しくありません。")),
        };
        let range = match key.as_str() {
            "saturation" | "brightness" | "colorVariance" | "edgeComplexity" | "warmth"
            | "coolness" => Some((0.0, 1.0)),
            "hue" => Some((0.0, 360.0)),
            _ => None,
        };
        if let Some((min, max)) = range {
            if number < min || number > max {
                return Err(LllError::new(400, "画像の特徴量が範囲外です。"));
            }
        }
    }
    for key in [
        "saturation",
        "brightness",
        "colorVariance",
        "edgeComplexity",
    ] {
        if data.get(key).and_then(|v| v.as_f64()).is_none() {
            return Err(LllError::new(400, "画像の特徴量が不足しています。"));
        }
    }
    Ok(ImageFeatures {
        hue: data.get("hue").and_then(|v| v.as_f64()).unwrap_or(0.0),
        saturation: data
            .get("saturation")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0),
        brightness: data
            .get("brightness")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0),
        color_variance: data
            .get("colorVariance")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0),
        edge_complexity: data
            .get("edgeComplexity")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0),
        warmth: data.get("warmth").and_then(|v| v.as_f64()).unwrap_or(0.0),
        coolness: data.get("coolness").and_then(|v| v.as_f64()).unwrap_or(0.0),
        pixel_hash: data
            .get("pixelHash")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
    })
}

/// data URL の形式検証。検証済みの base64 ペイロード部を返す。
pub fn validate_image_data_url(value: &Value) -> LllResult<String> {
    let s = match value.as_str() {
        Some(s) => s,
        None => return Err(LllError::new(400, "画像データが正しくありません。")),
    };
    if s.chars().count() > MAX_IMAGE_DATA_URL_LENGTH {
        return Err(LllError::new(413, "画像が大きすぎます。"));
    }
    for prefix in [
        "data:image/jpeg;base64,",
        "data:image/png;base64,",
        "data:image/webp;base64,",
    ] {
        if let Some(payload) = s.strip_prefix(prefix) {
            if !payload.is_empty()
                && payload
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '/' || c == '=')
            {
                return Ok(payload.to_string());
            }
            return Err(LllError::new(400, "画像データの形式が正しくありません。"));
        }
    }
    Err(LllError::new(400, "画像データの形式が正しくありません。"))
}

#[derive(Debug, Clone, PartialEq)]
pub enum AppraiseRequest {
    Ticket {
        token: String,
    },
    Image {
        token: String,
        features: ImageFeatures,
        image_data_url: String,
    },
}

pub fn parse_appraise_body(body: &Value) -> LllResult<AppraiseRequest> {
    let data = as_body(body)?;
    let token = parse_token(data.get("token"))?;
    if data.get("action").and_then(|v| v.as_str()) == Some("ticket") {
        return Ok(AppraiseRequest::Ticket { token });
    }
    let features = parse_features(data.get("features"))?;
    let image_data_url = match data.get("imageDataUrl") {
        Some(Value::String(s)) => s.clone(),
        _ => return Err(LllError::new(400, "画像データが正しくありません。")),
    };
    Ok(AppraiseRequest::Image {
        token,
        features,
        image_data_url,
    })
}

pub fn parse_team_body(body: &Value) -> LllResult<(String, Vec<String>)> {
    let data = as_body(body)?;
    let token = parse_token(data.get("token"))?;
    let team_ids = match data.get("teamIds").and_then(|v| v.as_array()) {
        Some(arr) if arr.len() == 3 => {
            let mut out = Vec::new();
            for id in arr {
                match id.as_str() {
                    Some(s) if !s.is_empty() => out.push(s.to_string()),
                    _ => return Err(LllError::new(400, "チームの形式が正しくありません。")),
                }
            }
            out
        }
        _ => return Err(LllError::new(400, "チームの形式が正しくありません。")),
    };
    Ok((token, team_ids))
}

#[derive(Debug, Clone, PartialEq)]
pub enum GrowRequest {
    LevelUp {
        token: String,
        card_id: String,
    },
    LimitBreak {
        token: String,
        card_id: String,
    },
    Awaken {
        token: String,
        card_id: String,
    },
    Dismantle {
        token: String,
        card_ids: Vec<String>,
    },
    Lock {
        token: String,
        card_id: String,
    },
    Favorite {
        token: String,
        card_id: String,
    },
    CustomDeck {
        token: String,
        counts: Map<String, Value>,
    },
    PlayerName {
        token: String,
        name: String,
    },
    CraftRelic {
        token: String,
        relic_id: String,
    },
    EquipRelics {
        token: String,
        relic_ids: Vec<String>,
    },
    TuneTrait {
        token: String,
        card_id: String,
        trait_kind: LllTraitKind,
    },
    TuneSkill2 {
        token: String,
        card_id: String,
        skill_kind: LllSkillKind,
    },
    Exchange {
        token: String,
    },
}

pub fn parse_grow_body(body: &Value) -> LllResult<GrowRequest> {
    let data = as_body(body)?;
    let token = parse_token(data.get("token"))?;
    let action = data.get("action").and_then(|v| v.as_str()).unwrap_or("");
    match action {
        "exchange" => return Ok(GrowRequest::Exchange { token }),
        "craftRelic" => {
            let relic_id = match data.get("relicId").and_then(|v| v.as_str()) {
                Some(id) if relic_by_id(id).is_some() => id.to_string(),
                _ => return Err(LllError::new(400, "遺物の指定が正しくありません。")),
            };
            return Ok(GrowRequest::CraftRelic { token, relic_id });
        }
        "equipRelics" => {
            let relic_ids = match data.get("relicIds").and_then(|v| v.as_array()) {
                Some(arr) => {
                    let mut out = Vec::new();
                    for id in arr {
                        match id.as_str() {
                            Some(s) if !s.is_empty() => out.push(s.to_string()),
                            _ => {
                                return Err(LllError::new(
                                    400,
                                    "装備する遺物の指定が正しくありません。",
                                ))
                            }
                        }
                    }
                    out
                }
                None => return Err(LllError::new(400, "装備する遺物の指定が正しくありません。")),
            };
            return Ok(GrowRequest::EquipRelics { token, relic_ids });
        }
        "dismantle" => {
            let card_ids = match data.get("cardIds").and_then(|v| v.as_array()) {
                Some(arr) => {
                    let mut out = Vec::new();
                    for id in arr {
                        match id.as_str() {
                            Some(s) if !s.is_empty() => out.push(s.to_string()),
                            _ => {
                                return Err(LllError::new(
                                    400,
                                    "分解するカードの指定が正しくありません。",
                                ))
                            }
                        }
                    }
                    out
                }
                None => {
                    return Err(LllError::new(
                        400,
                        "分解するカードの指定が正しくありません。",
                    ))
                }
            };
            return Ok(GrowRequest::Dismantle { token, card_ids });
        }
        "customDeck" => {
            let counts = match data.get("counts") {
                Some(v) if v.is_object() => v.as_object().unwrap().clone(),
                _ => return Err(LllError::new(400, "戦術デッキの形式が正しくありません。")),
            };
            return Ok(GrowRequest::CustomDeck { token, counts });
        }
        "playerName" => {
            let name = match data.get("name") {
                Some(Value::String(s)) => s.clone(),
                _ => return Err(LllError::new(400, "プレイヤー名が正しくありません。")),
            };
            return Ok(GrowRequest::PlayerName { token, name });
        }
        _ => {}
    }
    let card_id = match data.get("cardId") {
        Some(Value::String(s)) if !s.is_empty() => s.clone(),
        _ => return Err(LllError::new(400, "カードの指定が正しくありません。")),
    };
    match action {
        "tuneTrait" => {
            let trait_kind = match data
                .get("traitKind")
                .and_then(|v| v.as_str())
                .and_then(LllTraitKind::from_str)
            {
                Some(k) if ALL_TRAIT_KINDS.contains(&k) => k,
                _ => return Err(LllError::new(400, "特性の指定が正しくありません。")),
            };
            Ok(GrowRequest::TuneTrait {
                token,
                card_id,
                trait_kind,
            })
        }
        "tuneSkill2" => {
            let skill_kind = match data
                .get("skillKind")
                .and_then(|v| v.as_str())
                .and_then(LllSkillKind::from_str)
            {
                Some(k) if TUNABLE_SKILL2_KINDS.contains(&k) => k,
                _ => return Err(LllError::new(400, "技2の種別指定が正しくありません。")),
            };
            Ok(GrowRequest::TuneSkill2 {
                token,
                card_id,
                skill_kind,
            })
        }
        "limitBreak" => Ok(GrowRequest::LimitBreak { token, card_id }),
        "awaken" => Ok(GrowRequest::Awaken { token, card_id }),
        "lock" => Ok(GrowRequest::Lock { token, card_id }),
        "favorite" => Ok(GrowRequest::Favorite { token, card_id }),
        _ => Ok(GrowRequest::LevelUp { token, card_id }),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum BattleStartRequest {
    Ladder {
        token: String,
        tier_index: i64,
        tactic_deck_id: Option<String>,
    },
    Abyss {
        token: String,
        floor: i64,
        tactic_deck_id: Option<String>,
    },
    Pvp {
        token: String,
        rival_id: String,
        tactic_deck_id: Option<String>,
    },
}

pub fn parse_battle_start_body(body: &Value) -> LllResult<BattleStartRequest> {
    let data = as_body(body)?;
    let token = parse_token(data.get("token"))?;
    let tactic_deck_id = match data.get("tacticDeckId") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if (tactic_deck_ids().contains(&s.as_str()) || s == "custom") => {
            Some(s.clone())
        }
        _ => return Err(LllError::new(400, "戦術デッキの指定が正しくありません。")),
    };
    match data.get("mode").and_then(|v| v.as_str()) {
        Some("abyss") => {
            let floor = match data.get("floor") {
                Some(v) => match v.as_i64() {
                    Some(f) if f >= 1 && v.is_i64() => f,
                    _ => return Err(LllError::new(400, "階層の指定が正しくありません。")),
                },
                None => return Err(LllError::new(400, "階層の指定が正しくありません。")),
            };
            Ok(BattleStartRequest::Abyss {
                token,
                floor,
                tactic_deck_id,
            })
        }
        Some("pvp") => {
            let rival_id = match data.get("rivalId") {
                Some(Value::String(s)) if !s.is_empty() => s.clone(),
                _ => return Err(LllError::new(400, "対戦相手の指定が正しくありません。")),
            };
            Ok(BattleStartRequest::Pvp {
                token,
                rival_id,
                tactic_deck_id,
            })
        }
        _ => {
            let tier_index = match data.get("tierIndex") {
                Some(v) if v.is_i64() => v.as_i64().unwrap(),
                _ => return Err(LllError::new(400, "ティアの指定が正しくありません。")),
            };
            Ok(BattleStartRequest::Ladder {
                token,
                tier_index,
                tactic_deck_id,
            })
        }
    }
}

pub fn parse_player_action(value: Option<&Value>) -> LllResult<PlayerAction> {
    let data = match value {
        Some(v) if v.is_object() => v.as_object().unwrap(),
        _ => return Err(LllError::new(400, "操作の形式が正しくありません。")),
    };
    let skill = match data.get("skill") {
        Some(Value::Number(n)) if n.as_i64() == Some(0) => super::lll_battle::ActionSkill::Skill(0),
        Some(Value::Number(n)) if n.as_i64() == Some(1) => super::lll_battle::ActionSkill::Skill(1),
        Some(Value::String(s)) if s == "basic" => super::lll_battle::ActionSkill::Basic,
        Some(Value::String(s)) if s == "defend" => super::lll_battle::ActionSkill::Defend,
        Some(Value::String(s)) if s == "burst" => super::lll_battle::ActionSkill::Burst,
        _ => return Err(LllError::new(400, "操作の形式が正しくありません。")),
    };
    let target_key = data
        .get("targetKey")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    Ok(PlayerAction { skill, target_key })
}

#[derive(Debug, Clone, PartialEq)]
pub enum BattleRequestBody {
    Action {
        token: String,
        battle_id: String,
        action: PlayerAction,
    },
    Tactic {
        token: String,
        battle_id: String,
        card_id: String,
    },
    Auto {
        token: String,
        battle_id: String,
    },
}

pub fn parse_battle_action_body(body: &Value) -> LllResult<BattleRequestBody> {
    let data = as_body(body)?;
    let token = parse_token(data.get("token"))?;
    let battle_id = match data.get("battleId") {
        Some(Value::String(s)) if !s.is_empty() && s.chars().count() <= 128 => s.clone(),
        _ => return Err(LllError::new(400, "対戦IDが正しくありません。")),
    };
    let raw_action = data.get("action");
    if let Some(action_obj) = raw_action.and_then(|v| v.as_object()) {
        match action_obj.get("type").and_then(|v| v.as_str()) {
            Some("auto") => return Ok(BattleRequestBody::Auto { token, battle_id }),
            Some("tactic") => {
                let card_id = match action_obj.get("cardId") {
                    Some(Value::String(s)) if tactic_card_by_id(s).is_some() => s.clone(),
                    _ => return Err(LllError::new(400, "戦術カードの指定が正しくありません。")),
                };
                return Ok(BattleRequestBody::Tactic {
                    token,
                    battle_id,
                    card_id,
                });
            }
            _ => {}
        }
    }
    let action = parse_player_action(raw_action)?;
    Ok(BattleRequestBody::Action {
        token,
        battle_id,
        action,
    })
}

pub fn parse_battle_id(value: &str) -> LllResult<String> {
    if value.is_empty() || value.chars().count() > 128 {
        return Err(LllError::new(400, "対戦IDが正しくありません。"));
    }
    Ok(value.to_string())
}

pub fn parse_mission_body(body: &Value) -> LllResult<(String, String, String)> {
    let data = as_body(body)?;
    let token = parse_token(data.get("token"))?;
    let kind = match data.get("kind").and_then(|v| v.as_str()) {
        Some(k @ ("daily" | "achievement")) => k.to_string(),
        _ => return Err(LllError::new(400, "ミッション種別が正しくありません。")),
    };
    let id = match data.get("id") {
        Some(Value::String(s)) if !s.is_empty() => s.clone(),
        _ => return Err(LllError::new(400, "ミッションIDが正しくありません。")),
    };
    Ok((token, kind, id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_env() -> (Config, LllEnv<'static>) {
        // Config をリークして 'static 化する（テスト専用）。
        let config: &'static Config = Box::leak(Box::new(Config::default()));
        (Config::default(), LllEnv { config, bot: None })
    }

    #[test]
    fn parsers_validate() {
        assert!(parse_token(Some(&json!("short"))).is_err());
        assert_eq!(
            parse_token(Some(&json!("1234567890abcdef"))).unwrap(),
            "1234567890abcdef"
        );
        assert_eq!(parse_session_body(Some(&json!({ "token": "bad" }))), None);
        assert_eq!(
            parse_session_body(Some(&json!({ "token": "1234567890abcdef" }))),
            Some("1234567890abcdef".to_string())
        );
        let features = parse_features(Some(&json!({
            "saturation": 0.5, "brightness": 0.5, "colorVariance": 0.2, "edgeComplexity": 0.3
        })))
        .unwrap();
        assert_eq!(features.saturation, 0.5);
        assert!(parse_features(Some(&json!({
            "saturation": 2.0, "brightness": 0.5, "colorVariance": 0.2, "edgeComplexity": 0.3
        })))
        .is_err());
        assert!(parse_features(Some(&json!({ "saturation": 0.5 }))).is_err());
        let payload = validate_image_data_url(&json!("data:image/png;base64,aGVsbG8=")).unwrap();
        assert_eq!(payload, "aGVsbG8=");
        assert!(validate_image_data_url(&json!("data:image/gif;base64,aGVsbG8=")).is_err());
    }

    #[test]
    fn deepai_pure_parts() {
        let models = parse_deepai_models(&json!([
            { "id": "vision-1", "theosPerRequest": "0", "input": ["text", "image"] },
            { "id": "paid-1", "theosPerRequest": "3", "input": ["image"] },
            { "id": "text-1", "theosPerRequest": 0, "input": ["text"] }
        ]));
        assert_eq!(models.len(), 2);
        assert!(
            models
                .iter()
                .find(|m| m.id == "vision-1")
                .unwrap()
                .supports_images
        );
        assert!(
            !models
                .iter()
                .find(|m| m.id == "text-1")
                .unwrap()
                .supports_images
        );
        let body = build_image_chat_body("vision-1", "data:image/png;base64,x", "prompt", 500);
        assert_eq!(body["model"], json!("vision-1"));
        assert_eq!(
            body["messages"][1]["content"][1]["image_url"]["url"],
            json!("data:image/png;base64,x")
        );
        let content = extract_deepai_content(&json!({
            "choices": [{ "message": { "content": "  {\"name\":\"x\"}  " } }]
        }));
        assert_eq!(content, "{\"name\":\"x\"}");
        let words = parse_appraise_words_content("前置き {\"name\":\"蒼の騎士\",\"flavor\":\"静かな守護者。\",\"skillNames\":[\"蒼の奔流\",\"雫の連弾\"],\"traitName\":\"潮の加護\"} 後置き").unwrap();
        assert_eq!(words.name, "蒼の騎士");
        let headers = build_deepai_headers("secret-key", Some("4"));
        assert!(headers
            .iter()
            .any(|(k, v)| k == "Api-Key" && v == "secret-key"));
        assert!(headers
            .iter()
            .any(|(k, v)| k == "X-DeepAI-Code-Theos" && v == "4"));
    }

    #[tokio::test]
    async fn session_flow_in_memory() {
        let (_c, env) = test_env();
        let created = get_or_create_profile(&env, None).await.unwrap();
        assert_eq!(created.profile.cards.len(), 3);
        assert_eq!(created.profile.tickets, 3 + 1); // 初日ログインボーナスで +1
        assert!(created.login_bonus.is_some());
        let token = created.token.clone();
        let again = get_or_create_profile(&env, Some(&token)).await.unwrap();
        assert_eq!(again.token, token);
        assert!(again.login_bonus.is_none());
        let profile = get_profile(&env, &token).await.unwrap();
        assert_eq!(profile.cards.len(), 3);
        // チーム変更とレベルアップ（欠片不足でエラー）
        let team = vec![
            profile.cards[2].id.clone(),
            profile.cards[1].id.clone(),
            profile.cards[0].id.clone(),
        ];
        let updated = set_team(&env, &token, &team).await.unwrap();
        assert_eq!(updated.team_ids, team);
        // 初日ログインボーナスで欠片15を持つので Lv1→2（コスト8）は成功する
        let (after, card) = grow_card(&env, &token, &team[0]).await.unwrap();
        assert_eq!(card.level, 2);
        assert_eq!(after.shards, 15 - 8);
        // 存在しないカードは 404
        let err = grow_card(&env, &token, "no_such_card").await.unwrap_err();
        assert_eq!(err.status, 404);
    }

    #[tokio::test]
    async fn battle_flow_and_public_view() {
        let (_c, env) = test_env();
        let created = get_or_create_profile(&env, None).await.unwrap();
        let token = created.token;
        let started = start_battle(&env, &token, 0, None).await.unwrap();
        let battle = &started.battle;
        assert_eq!(battle["phase"], json!("battle"));
        // CPU の手札は秘匿される
        if let Some(cpu) = battle.get("tactics").and_then(|t| t.get("cpu")) {
            assert_eq!(cpu["hand"], json!([]));
        }
        let fetched = get_battle(&env, &token, &started.battle_id).await.unwrap();
        assert_eq!(fetched["id"], battle["id"]);
        // 他トークンでは権限エラー
        let other = get_or_create_profile(&env, None).await.unwrap();
        let err = get_battle(&env, &other.token, &started.battle_id)
            .await
            .unwrap_err();
        assert_eq!(err.status, 403);
        // オートで終局まで
        let mut last_phase = String::new();
        for _ in 0..200 {
            let result = battle_auto_step(&env, &token, &started.battle_id)
                .await
                .unwrap();
            last_phase = result.battle["phase"].as_str().unwrap_or("").to_string();
            if last_phase == "finished" {
                break;
            }
        }
        assert_eq!(last_phase, "finished");
    }

    #[tokio::test]
    async fn rivals_and_pvp_start() {
        let (_c, env) = test_env();
        let created = get_or_create_profile(&env, None).await.unwrap();
        let rivals = list_pvp_rivals(&env, &created.token).await.unwrap();
        // プリセット3体が先頭。以後は他プレイヤー（テスト共有ストア）が続くことがある
        assert!(rivals.len() >= 3);
        assert_eq!(rivals[0].id, "ghost_iris");
        assert_eq!(rivals[1].id, "ghost_ren");
        assert_eq!(rivals[2].id, "ghost_kuro");
        let started = start_pvp_battle(&env, &created.token, "ghost_iris", None)
            .await
            .unwrap();
        assert_eq!(started.battle["mode"], json!("pvp"));
        let err = start_pvp_battle(&env, &created.token, "ghost_none", None)
            .await
            .unwrap_err();
        assert_eq!(err.status, 404);
    }
}
