//! WORLD BOX API グループ g1: gate / save / presence / events / metrics /
//! realtime-token / chat / ops の8ルート。
//!
//! 原本: web/app/api/worldbox/{gate,save,presence,events,metrics,
//! realtime-token,chat,ops}/route.ts。
//! KV アクセス（原本 lib/worldbox/*-online.ts 相当）もここに置く:
//! - save-online.ts: 名前空間 worldbox_save、キー = 所有者キー
//! - presence-online.ts: worldbox_presence、キー = 所有者キー
//! - chat-online.ts: worldbox_chat / worldbox_union_board /
//!   worldbox_union_settings / worldbox_chat_outbox
//! - metrics-online.ts: worldbox_metrics / worldbox_metrics_users /
//!   worldbox_metrics_econ
//! - ops-online.ts: worldbox_ops / worldbox_tile_journal
//! - nations-online.ts / discord-directory-online.ts / tiles-online.ts は
//!   他グループ担当だが、chat / metrics / ops が読む範囲だけ最小限を置く
//!   （名前空間・キー・値形式は原本どおり）。

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex as StdMutex, OnceLock};

use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use serde_json::{json, Value};

use super::{
    wb_bot_api, wb_error, wb_json, wb_kv_delete, wb_kv_get_json, wb_kv_get_string, wb_kv_list,
    wb_kv_set_string, wb_ok, wb_owner_key, wb_parse_body, wb_same_origin, wb_session, wb_user_lock,
};
use crate::auth::session::{AuthProvider, SessionInfo};
use crate::db::bot_api::unix_ms_now;
use crate::weblib::worldbox::g1::chat::{
    as_chat_channel, parse_chat_message, parse_union_chat_settings, prune_chat_messages,
    sanitize_chat_text, visible_chat_messages, ChatMessage, UnionChatSettings,
    CHAT_MIN_INTERVAL_MS,
};
use crate::weblib::worldbox::g1::discord_directory::{
    parse_discord_directory, resolve_linked_channel_id, DiscordDirectory,
};
use crate::weblib::worldbox::g1::events::{active_events, event_days_left, EVENT_DUNGEON_ENTRANCE};
use crate::weblib::worldbox::g1::mapgen::{rect_bounds, world_bounds, CoordBounds};
use crate::weblib::worldbox::g1::metrics::{
    day_key_of, empty_day_metrics, funnel_rates, parse_day_metrics, parse_user_first_steps,
    retention_rate, DayMetrics, UserFirstSteps,
};
use crate::weblib::worldbox::g1::nations::parse_nations_members;
use crate::weblib::worldbox::g1::ops::{
    parse_journal, parse_reports, parse_tile_key, state_at_time, ReportEntry, TileJournalEntry,
};
use crate::weblib::worldbox::g1::presence::{
    check_movement_continuity, check_save_fallback_continuity, is_fresh_presence,
    parse_presence_entry, presence_id_for, sanitize_heartbeat, sanitize_presence_space,
    select_visible_players, tab_accept, thin_presence_near, Heartbeat, MovementBaseline,
    PresenceEntry, PRESENCE_MAX_PLAYERS, PRESENCE_NEAR_RADIUS,
};
use crate::weblib::worldbox::g1::realtime_token::issue_realtime_token;
use crate::weblib::worldbox::g1::save::{
    instance_kind_of, parse_save, parse_save_tp_at, serialize_save, WorldBoxState,
};
use crate::weblib::worldbox::g1::spawn::pick_random_spawn_default;
use crate::AppState;

pub fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/gate", get(get_gate))
        .route("/save", get(get_save).put(put_save))
        .route(
            "/presence",
            get(get_presence).put(put_presence).delete(delete_presence),
        )
        .route("/events", get(get_events))
        .route("/metrics", get(get_metrics))
        .route("/realtime-token", post(post_realtime_token))
        .route("/chat", get(get_chat).post(post_chat))
        .route("/ops", get(get_ops).post(post_ops))
}

// ------------------------------------------------------------ 共通補助

fn now_ms() -> i64 {
    unix_ms_now()
}

/// JS の文字列長（UTF-16 コード単位）。
fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// KV の値を1件読む（文字列値は JSON として解釈済み。失敗・未設定は Null）。
async fn kv_value(state: &AppState, namespace: &str, key: &str) -> Value {
    wb_kv_get_json(state, namespace, key)
        .await
        .unwrap_or(Value::Null)
}

/// Math.random 相当（[0, 1)）。
fn math_random() -> f64 {
    use std::io::Read;
    let mut buf = [0u8; 8];
    if std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut buf))
        .is_ok()
    {
        let v = u64::from_le_bytes(buf) >> 11;
        return v as f64 / (1u64 << 53) as f64;
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    (nanos % 1_000_000) as f64 / 1_000_000.0
}

/// crypto.randomUUID 相当。
fn random_uuid() -> String {
    use std::io::Read;
    let mut b = [0u8; 16];
    if std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut b))
        .is_err()
    {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        b[..16].copy_from_slice(&nanos.to_le_bytes().repeat(2)[..16]);
    }
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[0],
        b[1],
        b[2],
        b[3],
        b[4],
        b[5],
        b[6],
        b[7],
        b[8],
        b[9],
        b[10],
        b[11],
        b[12],
        b[13],
        b[14],
        b[15]
    )
}

/// 空間パラメータ（クエリ/ボディの生値）を sanitizePresenceSpace へ渡す。
fn space_of(raw: Option<&str>) -> String {
    sanitize_presence_space(raw.map(|s| Value::String(s.to_string())).as_ref())
}

// ------------------------------------------------------------ save-online

const WORLDBOX_SAVE_NAMESPACE: &str = "worldbox_save";
/// セーブ JSON の上限（原本 MAX_SAVE_JSON_LENGTH）。
const MAX_SAVE_JSON_LENGTH: usize = 262_144;

fn is_online_save_enabled(state: &AppState) -> bool {
    wb_bot_api(state).is_some()
}

/// 原本 loadWorldBoxSave。
async fn load_worldbox_save(state: &AppState, owner_key: &str) -> Option<String> {
    let raw = wb_kv_get_string(state, WORLDBOX_SAVE_NAMESPACE, owner_key).await?;
    if raw.is_empty() || utf16_len(&raw) > MAX_SAVE_JSON_LENGTH {
        return None;
    }
    Some(raw)
}

/// 原本 storeWorldBoxSave。
async fn store_worldbox_save(state: &AppState, owner_key: &str, save_json: &str) -> bool {
    if save_json.is_empty() || utf16_len(save_json) > MAX_SAVE_JSON_LENGTH {
        return false;
    }
    wb_kv_set_string(state, WORLDBOX_SAVE_NAMESPACE, owner_key, save_json).await
}

// ------------------------------------------------------------ presence-online

const WORLDBOX_PRESENCE_NAMESPACE: &str = "worldbox_presence";

fn is_presence_enabled(state: &AppState) -> bool {
    wb_bot_api(state).is_some()
}

/// 原本 listPresence。
async fn list_presence(state: &AppState) -> Vec<PresenceEntry> {
    wb_kv_list(state, WORLDBOX_PRESENCE_NAMESPACE)
        .await
        .into_iter()
        .filter_map(|(key, raw)| parse_presence_entry(&presence_id_for(&key), &raw))
        .collect()
}

/// 原本 loadStoredPresence（鮮度フィルタなし）。
async fn load_stored_presence(state: &AppState, owner_key: &str) -> Option<PresenceEntry> {
    wb_bot_api(state)?;
    let raw = kv_value(state, WORLDBOX_PRESENCE_NAMESPACE, owner_key).await;
    if raw.is_null() {
        return None;
    }
    parse_presence_entry(&presence_id_for(owner_key), &raw)
}

/// 原本 loadMyPresence（鮮度内のみ有効）。
async fn load_my_presence(state: &AppState, owner_key: &str) -> Option<PresenceEntry> {
    let entry = load_stored_presence(state, owner_key).await?;
    if is_fresh_presence(&entry, now_ms()) {
        Some(entry)
    } else {
        None
    }
}

enum TabStore {
    Stored,
    Rejected,
    Failed,
}

/// 原本 putPresenceTabGuarded。
async fn put_presence_tab_guarded(
    state: &AppState,
    owner_key: &str,
    heartbeat: &Heartbeat,
    ts: i64,
    tp_ts_opt: Option<i64>,
) -> TabStore {
    if wb_bot_api(state).is_none() {
        return TabStore::Failed;
    }
    let stored = load_stored_presence(state, owner_key).await;
    if !tab_accept(
        stored.as_ref(),
        heartbeat.tab.as_deref(),
        heartbeat.tab_at,
        ts,
    ) {
        return TabStore::Rejected;
    }
    let tp_ts = match tp_ts_opt {
        Some(t) if t > 0 => Some(t),
        _ => stored.as_ref().and_then(|s| s.tp_ts),
    };
    let mut value = heartbeat.to_json();
    let map = value.as_object_mut().unwrap();
    map.insert("ts".to_string(), json!(ts));
    if let Some(tp) = tp_ts {
        map.insert("tpTs".to_string(), json!(tp));
    }
    if wb_kv_set_string(
        state,
        WORLDBOX_PRESENCE_NAMESPACE,
        owner_key,
        &value.to_string(),
    )
    .await
    {
        TabStore::Stored
    } else {
        TabStore::Failed
    }
}

/// 原本 removePresence（ベストエフォート）。
async fn remove_presence(state: &AppState, owner_key: &str) {
    wb_kv_delete(state, WORLDBOX_PRESENCE_NAMESPACE, owner_key).await;
}

// ------------------------------------------------------------ metrics-online

const WORLDBOX_METRICS_NAMESPACE: &str = "worldbox_metrics";
const WORLDBOX_METRICS_USERS_NAMESPACE: &str = "worldbox_metrics_users";
const WORLDBOX_METRICS_ECON_NAMESPACE: &str = "worldbox_metrics_econ";

/// 原本 loadDayMetrics。
async fn load_day_metrics(state: &AppState, date: &str) -> DayMetrics {
    if wb_bot_api(state).is_none() {
        return empty_day_metrics(date);
    }
    let raw = kv_value(state, WORLDBOX_METRICS_NAMESPACE, date).await;
    parse_day_metrics(&raw, date)
}

async fn metrics_update_day(state: &AppState, now: i64, f: impl FnOnce(&mut DayMetrics)) {
    if wb_bot_api(state).is_none() {
        return;
    }
    let date = day_key_of(now);
    let _guard = wb_user_lock("metrics:day").await;
    let raw = kv_value(state, WORLDBOX_METRICS_NAMESPACE, &date).await;
    let mut day = parse_day_metrics(&raw, &date);
    f(&mut day);
    wb_kv_set_string(
        state,
        WORLDBOX_METRICS_NAMESPACE,
        &date,
        &day.to_json().to_string(),
    )
    .await;
}

/// 原本 recordPresenceMetric。
async fn record_presence_metric(state: &AppState, owner_key: &str, online_count: i64, now: i64) {
    let owner = owner_key.to_string();
    metrics_update_day(state, now, move |day| {
        if !day.dau.iter().any(|k| k == &owner) && day.dau.len() < 2000 {
            day.dau.push(owner);
        }
        if online_count > day.peak {
            day.peak = online_count;
        }
    })
    .await;
    record_first_step(state, owner_key, "seen", now).await;
}

/// 原本 bumpMetric。
async fn bump_metric(state: &AppState, field: &str, by: i64, now: i64) {
    if by <= 0 {
        return;
    }
    metrics_update_day(state, now, move |day| match field {
        "blocksPlaced" => day.blocks_placed += by,
        "harvests" => day.harvests += by,
        "chatsNear" => day.chats_near += by,
        "chatsGlobal" => day.chats_global += by,
        "chatsUnion" => day.chats_union += by,
        "guildShopVolume" => day.guild_shop_volume += by,
        _ => {}
    })
    .await;
}

/// 原本 recordFirstStep。既存は上書きしない。
async fn record_first_step(state: &AppState, owner_key: &str, step: &str, now: i64) {
    if wb_bot_api(state).is_none() {
        return;
    }
    let _guard = wb_user_lock(&format!("metrics:user:{owner_key}")).await;
    let raw = kv_value(state, WORLDBOX_METRICS_USERS_NAMESPACE, owner_key).await;
    let current = parse_user_first_steps(&raw);
    let mut next = current.clone().unwrap_or(UserFirstSteps {
        first_at: now,
        gather_at: None,
        place_at: None,
        lobby_at: None,
    });
    match step {
        "gather" if next.gather_at.is_none() => next.gather_at = Some(now),
        "place" if next.place_at.is_none() => next.place_at = Some(now),
        "lobby" if next.lobby_at.is_none() => next.lobby_at = Some(now),
        _ => {}
    }
    if current.is_none() || current.as_ref().map(|c| c.to_json()) != Some(next.to_json()) {
        wb_kv_set_string(
            state,
            WORLDBOX_METRICS_USERS_NAMESPACE,
            owner_key,
            &next.to_json().to_string(),
        )
        .await;
    }
}

/// 原本 loadEconDay。
async fn load_econ_day(state: &AppState, date: &str) -> Value {
    match wb_kv_get_json(state, WORLDBOX_METRICS_ECON_NAMESPACE, date).await {
        Some(v) if v.is_object() => v,
        _ => Value::Null,
    }
}

// ------------------------------------------------------------ nations-online（最小限）

const WORLDBOX_NATIONS_NAMESPACE: &str = "worldbox_nations";

/// 原本 loadNationsState のうち所属（所有者キー → (国 ID, 役職)）だけ。
async fn load_nations_members(state: &AppState) -> HashMap<String, (String, String)> {
    let nations = kv_value(state, WORLDBOX_NATIONS_NAMESPACE, "nations").await;
    let members = kv_value(state, WORLDBOX_NATIONS_NAMESPACE, "members").await;
    parse_nations_members(&nations, &members)
}

// ------------------------------------------------------------ chat-online

const WORLDBOX_CHAT_NAMESPACE: &str = "worldbox_chat";
const WORLDBOX_UNION_BOARD_NAMESPACE: &str = "worldbox_union_board";
const WORLDBOX_UNION_SETTINGS_NAMESPACE: &str = "worldbox_union_settings";
const WORLDBOX_CHAT_OUTBOX_NAMESPACE: &str = "worldbox_chat_outbox";
const WORLDBOX_DISCORD_DIRECTORY_NAMESPACE: &str = "worldbox_discord_directory";

fn is_chat_enabled(state: &AppState) -> bool {
    wb_bot_api(state).is_some()
}

fn chat_list_key(channel: &str, space: &str, guild_id: Option<&str>) -> String {
    if channel == "union" {
        format!("union:{}", guild_id.unwrap_or(""))
    } else {
        format!("{channel}:{space}")
    }
}

fn chat_namespace(channel: &str) -> &'static str {
    if channel == "union" {
        WORLDBOX_UNION_BOARD_NAMESPACE
    } else {
        WORLDBOX_CHAT_NAMESPACE
    }
}

async fn load_chat_list(state: &AppState, channel: &str, key: &str) -> Vec<ChatMessage> {
    let raw = kv_value(state, chat_namespace(channel), key).await;
    let Some(list) = raw.as_array() else {
        return Vec::new();
    };
    list.iter().filter_map(parse_chat_message).collect()
}

/// 原本 loadChatMessages。
async fn load_chat_messages(
    state: &AppState,
    channel: &str,
    space: &str,
    guild_id: Option<&str>,
) -> Vec<ChatMessage> {
    let key = chat_list_key(channel, space, guild_id);
    let all = load_chat_list(state, channel, &key).await;
    prune_chat_messages(all, channel, now_ms())
}

/// 原本 appendChatMessage。
async fn append_chat_message(state: &AppState, message: &ChatMessage) -> bool {
    if wb_bot_api(state).is_none() {
        return false;
    }
    let key = chat_list_key(
        &message.channel,
        &message.space,
        message.guild_id.as_deref(),
    );
    let ns = chat_namespace(&message.channel);
    let _guard = wb_user_lock(&format!("chat-list:{ns}:{key}")).await;
    let mut all = load_chat_list(state, &message.channel, &key).await;
    all.push(message.clone());
    let next = prune_chat_messages(all, &message.channel, message.at);
    let stored: Vec<Value> = next.iter().map(|m| m.to_json()).collect();
    wb_kv_set_string(state, ns, &key, &Value::Array(stored).to_string()).await
}

/// 原本 loadUnionChatSettings。
async fn load_union_chat_settings(state: &AppState, guild_id: &str) -> UnionChatSettings {
    let raw = kv_value(state, WORLDBOX_UNION_SETTINGS_NAMESPACE, guild_id).await;
    if raw.is_null() {
        return UnionChatSettings::fallback();
    }
    parse_union_chat_settings(&raw)
}

/// 原本 loadDiscordDirectory。
async fn load_discord_directory(state: &AppState, guild_id: &str) -> Option<DiscordDirectory> {
    let raw = kv_value(state, WORLDBOX_DISCORD_DIRECTORY_NAMESPACE, guild_id).await;
    if raw.is_null() {
        return None;
    }
    parse_discord_directory(&raw)
}

/// 原本 enqueueChatOutbox。
async fn enqueue_chat_outbox(state: &AppState, entry: &Value) -> bool {
    let Some(id) = entry.get("id").and_then(|v| v.as_str()) else {
        return false;
    };
    wb_kv_set_string(
        state,
        WORLDBOX_CHAT_OUTBOX_NAMESPACE,
        id,
        &entry.to_string(),
    )
    .await
}

// ------------------------------------------------------------ ops-online

const WORLDBOX_OPS_NAMESPACE: &str = "worldbox_ops";
const WORLDBOX_JOURNAL_NAMESPACE: &str = "worldbox_tile_journal";
const WORLDBOX_TILES_NAMESPACE: &str = "worldbox_tiles";

/// 原本 worldboxAdminIds（環境変数があればそちらを優先）。
pub fn worldbox_admin_ids() -> HashSet<String> {
    match std::env::var("WORLDBOX_ADMIN_IDS") {
        Ok(env) if !env.is_empty() => env
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect(),
        _ => ["1320705325686587408".to_string()].into_iter().collect(),
    }
}

fn is_admin(session: &SessionInfo) -> bool {
    session.provider == AuthProvider::Discord && worldbox_admin_ids().contains(&session.id)
}

/// 原本 loadFrozen。
async fn load_frozen(state: &AppState) -> bool {
    if wb_bot_api(state).is_none() {
        return false;
    }
    let raw = kv_value(state, WORLDBOX_OPS_NAMESPACE, "state").await;
    raw.get("frozen") == Some(&Value::Bool(true))
}

/// 原本 storeFrozen。
async fn store_frozen(state: &AppState, frozen: bool) -> bool {
    if wb_bot_api(state).is_none() {
        return false;
    }
    wb_kv_set_string(
        state,
        WORLDBOX_OPS_NAMESPACE,
        "state",
        &json!({ "frozen": frozen }).to_string(),
    )
    .await
}

/// 原本 loadReports。
async fn load_reports(state: &AppState) -> Vec<ReportEntry> {
    if wb_bot_api(state).is_none() {
        return Vec::new();
    }
    parse_reports(&kv_value(state, WORLDBOX_OPS_NAMESPACE, "reports").await)
}

/// 原本 appendReport。
async fn append_report(state: &AppState, report: ReportEntry) -> bool {
    if wb_bot_api(state).is_none() {
        return false;
    }
    let _guard = wb_user_lock("ops:reports").await;
    let mut current = load_reports(state).await;
    current.push(report);
    if current.len() > 200 {
        current.drain(..current.len() - 200);
    }
    let stored: Vec<Value> = current.iter().map(|r| r.to_json()).collect();
    wb_kv_set_string(
        state,
        WORLDBOX_OPS_NAMESPACE,
        "reports",
        &Value::Array(stored).to_string(),
    )
    .await
}

/// 原本 loadTileJournal。
async fn load_tile_journal(state: &AppState, date: &str) -> Vec<TileJournalEntry> {
    if wb_bot_api(state).is_none() {
        return Vec::new();
    }
    parse_journal(&kv_value(state, WORLDBOX_JOURNAL_NAMESPACE, date).await)
}

fn is_tiles_enabled(state: &AppState) -> bool {
    wb_bot_api(state).is_some()
}

/// 原本 storeTileOverride（null は削除）。
async fn store_tile_override(state: &AppState, x: i64, y: i64, target: &Value) -> bool {
    if wb_bot_api(state).is_none() {
        return false;
    }
    let key = format!("{x},{y}");
    if target.is_null() {
        wb_kv_delete(state, WORLDBOX_TILES_NAMESPACE, &key).await
    } else {
        wb_kv_set_string(state, WORLDBOX_TILES_NAMESPACE, &key, &target.to_string()).await
    }
}

// ------------------------------------------------------------ gate
// 原本: web/app/api/worldbox/gate/route.ts

/// GET: { allowed } — Discord ユーザーIDが取れるセッションのときだけ true。
async fn get_gate(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let session = wb_session(&state, &headers);
    let allowed = session
        .as_ref()
        .is_some_and(|s| s.provider == AuthProvider::Discord && !s.id.is_empty());
    wb_ok(json!({ "allowed": allowed }))
}

// ------------------------------------------------------------ save
// 原本: web/app/api/worldbox/save/route.ts

/// GET: { save }（自分のセーブ JSON）。無ければ初回作成して返す。
async fn get_save(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(session) = wb_session(&state, &headers) else {
        return wb_error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    if !is_online_save_enabled(&state) {
        return wb_error(StatusCode::SERVICE_UNAVAILABLE, "save_unavailable");
    }
    let owner_key = wb_owner_key(&session);
    let save = load_worldbox_save(&state, &owner_key).await;
    if let Some(save) = &save {
        if parse_save(Some(save)).is_some() {
            return wb_ok(json!({ "save": save }));
        }
    }
    // 初回作成: 初期スポーンはランダム（陸の歩行可能タイル）。
    let mut rand = || math_random();
    let (x, y) = pick_random_spawn_default(&mut rand);
    let fresh = serialize_save(
        &WorldBoxState {
            space: "world".to_string(),
            x,
            y,
            world_return: None,
        },
        None,
    );
    store_worldbox_save(&state, &owner_key, &fresh).await;
    wb_ok(json!({ "save": fresh }))
}

/// PUT { save }: 保存（v6 として解釈できる JSON のみ受け付ける）。
async fn put_save(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    uri: Uri,
    body: Bytes,
) -> Response {
    if !wb_same_origin(&state, &headers, &uri) {
        return wb_error(StatusCode::FORBIDDEN, "forbidden");
    }
    let Some(session) = wb_session(&state, &headers) else {
        return wb_error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    if !is_online_save_enabled(&state) {
        return wb_error(StatusCode::SERVICE_UNAVAILABLE, "save_unavailable");
    }
    let Some(body) = wb_parse_body(&body) else {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_request");
    };
    let save = body.get("save").and_then(|v| v.as_str());
    let Some(save) = save.filter(|s| !s.is_empty() && utf16_len(s) <= MAX_SAVE_JSON_LENGTH) else {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_save");
    };
    let Some(parsed) = parse_save(Some(save)) else {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_save");
    };
    // 移動連続性（B4）: ハートビートと同じ規則で守る。
    let owner_key = wb_owner_key(&session);
    let now = now_ms();
    let raw_save = load_worldbox_save(&state, &owner_key).await;
    let mut recovered_tp_at = 0_i64;
    let next = parsed_position(&parsed);
    if let Some(fresh_presence) = load_my_presence(&state, &owner_key).await {
        if !check_movement_continuity(Some(&fresh_presence.baseline()), &next, now) {
            let save_tp = parse_save_tp_at(raw_save.as_deref());
            let saved = if save_tp > fresh_presence.tp_ts.unwrap_or(0)
                && save_tp >= fresh_presence.ts
                && now - save_tp < crate::weblib::worldbox::g1::presence::MOVEMENT_RESET_MS
            {
                parse_save(raw_save.as_deref())
            } else {
                None
            };
            let tp_ok = saved.as_ref().is_some_and(|s| {
                check_movement_continuity(
                    Some(&MovementBaseline {
                        x: s.x,
                        y: s.y,
                        space: s.space.clone(),
                        ts: save_tp,
                    }),
                    &next,
                    now,
                )
            });
            if !tp_ok {
                return wb_json(
                    StatusCode::CONFLICT,
                    json!({
                        "error": "position_jump",
                        "x": fresh_presence.heartbeat.x,
                        "y": fresh_presence.heartbeat.y,
                        "space": fresh_presence.heartbeat.space,
                    }),
                );
            }
            recovered_tp_at = save_tp;
        }
    } else {
        let stored_save = parse_save(raw_save.as_deref());
        if let Some(stored) = &stored_save {
            let baseline = parsed_position(stored);
            if !check_save_fallback_continuity(Some(&baseline), &next) {
                return wb_json(
                    StatusCode::CONFLICT,
                    json!({
                        "error": "position_jump",
                        "x": stored.x,
                        "y": stored.y,
                        "space": stored.space,
                    }),
                );
            }
        }
    }
    let to_store = if recovered_tp_at > 0 {
        serialize_save(&parsed, Some(recovered_tp_at))
    } else {
        save.to_string()
    };
    if !store_worldbox_save(&state, &owner_key, &to_store).await {
        return wb_error(StatusCode::INTERNAL_SERVER_ERROR, "save_failed");
    }
    wb_ok(json!({ "saved": true }))
}

fn parsed_position(state: &WorldBoxState) -> crate::weblib::worldbox::g1::presence::PositionLike {
    crate::weblib::worldbox::g1::presence::PositionLike {
        x: state.x,
        y: state.y,
        space: state.space.clone(),
    }
}

// ------------------------------------------------------------ presence
// 原本: web/app/api/worldbox/presence/route.ts

/// 空間ごとの座標境界（原本 route.ts の三項分岐どおり）。
fn bounds_for_space(space: &str) -> CoordBounds {
    match space {
        "lobby" => rect_bounds(224.0, 136.0),
        "lobby2" => rect_bounds(40.0, 28.0),
        "lobby3" => rect_bounds(32.0, 24.0),
        "tent" => rect_bounds(22.0, 17.0),
        _ => match instance_kind_of(space) {
            Some("cave") => rect_bounds(64.0, 64.0),
            Some("ruins") => rect_bounds(48.0, 48.0),
            Some("dungeon") => rect_bounds(52.0, 52.0),
            _ => world_bounds(),
        },
    }
}

/// GET ?space=: { players, now }（同じ空間の者だけ返す）。
async fn get_presence(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    if !is_presence_enabled(&state) {
        return wb_error(StatusCode::SERVICE_UNAVAILABLE, "presence_unavailable");
    }
    let session = wb_session(&state, &headers);
    let self_id = session.as_ref().map(|s| presence_id_for(&wb_owner_key(s)));
    let space = space_of(params.get("space").map(String::as_str));
    let entries = list_presence(&state).await;
    let self_entry = if space == "world" {
        self_id
            .as_ref()
            .and_then(|id| entries.iter().find(|e| &e.id == id).cloned())
    } else {
        None
    };
    let limit = if self_entry.is_some() {
        4096
    } else {
        PRESENCE_MAX_PLAYERS
    };
    let visible =
        select_visible_players(entries, self_id.as_deref(), now_ms(), limit, Some(&space));
    let visible = if self_entry.is_some() {
        thin_presence_near(
            visible,
            self_entry.as_ref(),
            PRESENCE_NEAR_RADIUS,
            PRESENCE_MAX_PLAYERS,
        )
    } else {
        visible
    };
    let players: Vec<Value> = visible
        .iter()
        .map(|e| {
            let hb = &e.heartbeat;
            let mut map = serde_json::Map::new();
            map.insert("id".into(), json!(e.id));
            map.insert("name".into(), json!(hb.name));
            map.insert("x".into(), json!(hb.x));
            map.insert("y".into(), json!(hb.y));
            map.insert("vx".into(), json!(hb.vx));
            map.insert("vy".into(), json!(hb.vy));
            map.insert("face".into(), json!(hb.face));
            map.insert("space".into(), json!(hb.space));
            map.insert("role".into(), json!(hb.role));
            map.insert("rank".into(), json!(hb.rank));
            map.insert("party".into(), json!(hb.party));
            if let Some(title) = &hb.title {
                map.insert("title".into(), json!(title));
            }
            if hb.sit {
                map.insert("sit".into(), json!(true));
            }
            map.insert("ts".into(), json!(e.ts));
            Value::Object(map)
        })
        .collect();
    wb_ok(json!({ "players": players, "now": now_ms() }))
}

/// PUT: ハートビート（ログイン中のみ）。
async fn put_presence(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    uri: Uri,
    body: Bytes,
) -> Response {
    if !wb_same_origin(&state, &headers, &uri) {
        return wb_error(StatusCode::FORBIDDEN, "forbidden");
    }
    let Some(session) = wb_session(&state, &headers) else {
        return wb_error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    if !is_presence_enabled(&state) {
        return wb_error(StatusCode::SERVICE_UNAVAILABLE, "presence_unavailable");
    }
    let Some(body) = wb_parse_body(&body) else {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_request");
    };
    let space = sanitize_presence_space(body.get("space"));
    let bounds = bounds_for_space(&space);
    let Some(mut heartbeat) = sanitize_heartbeat(&body, &bounds) else {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_heartbeat");
    };
    let name = {
        let from_session = session.username.trim();
        if !from_session.is_empty() {
            from_session.to_string()
        } else if !heartbeat.name.is_empty() {
            heartbeat.name.clone()
        } else {
            "プレイヤー".to_string()
        }
    };
    heartbeat.name = name;
    let owner_key = wb_owner_key(&session);
    let now = now_ms();
    // 移動連続性（B4）。
    let mut recovered_tp_ts: Option<i64> = None;
    let next = heartbeat.position();
    if let Some(prev) = load_stored_presence(&state, &owner_key).await {
        if !check_movement_continuity(Some(&prev.baseline()), &next, now) {
            let raw_save = load_worldbox_save(&state, &owner_key).await;
            let save_tp = parse_save_tp_at(raw_save.as_deref());
            let saved = if save_tp > prev.tp_ts.unwrap_or(0)
                && save_tp >= prev.ts
                && now - save_tp < crate::weblib::worldbox::g1::presence::MOVEMENT_RESET_MS
            {
                parse_save(raw_save.as_deref())
            } else {
                None
            };
            let tp_ok = saved.as_ref().is_some_and(|s| {
                check_movement_continuity(
                    Some(&MovementBaseline {
                        x: s.x,
                        y: s.y,
                        space: s.space.clone(),
                        ts: save_tp,
                    }),
                    &next,
                    now,
                )
            });
            if !tp_ok {
                return wb_json(
                    StatusCode::CONFLICT,
                    json!({
                        "error": "position_jump",
                        "x": prev.heartbeat.x,
                        "y": prev.heartbeat.y,
                        "space": prev.heartbeat.space,
                    }),
                );
            }
            recovered_tp_ts = Some(save_tp);
        }
    } else {
        let saved = parse_save(load_worldbox_save(&state, &owner_key).await.as_deref());
        if let Some(saved) = &saved {
            let baseline = parsed_position(saved);
            if !check_save_fallback_continuity(Some(&baseline), &next) {
                return wb_json(
                    StatusCode::CONFLICT,
                    json!({
                        "error": "position_jump",
                        "x": saved.x,
                        "y": saved.y,
                        "space": saved.space,
                    }),
                );
            }
        }
    }
    match put_presence_tab_guarded(&state, &owner_key, &heartbeat, now, recovered_tp_ts).await {
        TabStore::Rejected => wb_error(StatusCode::CONFLICT, "tab_superseded"),
        TabStore::Failed => wb_error(StatusCode::INTERNAL_SERVER_ERROR, "presence_failed"),
        TabStore::Stored => {
            // 計測（ベストエフォート）: DAU・同時接続ピーク・初回ステップ。
            let fresh = list_presence(&state)
                .await
                .iter()
                .filter(|e| now - e.ts <= 15_000)
                .count() as i64;
            record_presence_metric(&state, &owner_key, fresh, now).await;
            if matches!(space.as_str(), "lobby" | "lobby2" | "lobby3") {
                record_first_step(&state, &owner_key, "lobby", now).await;
            }
            wb_ok(json!({ "ok": true }))
        }
    }
}

/// DELETE: 退室（自分のキーを消す）。
async fn delete_presence(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    uri: Uri,
) -> Response {
    if !wb_same_origin(&state, &headers, &uri) {
        return wb_error(StatusCode::FORBIDDEN, "forbidden");
    }
    let Some(session) = wb_session(&state, &headers) else {
        return wb_error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    remove_presence(&state, &wb_owner_key(&session)).await;
    wb_ok(json!({ "ok": true }))
}

// ------------------------------------------------------------ events
// 原本: web/app/api/worldbox/events/route.ts

/// GET: 開催中イベントの一覧と期間ダンジョンの予約入口座標。
async fn get_events(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if wb_session(&state, &headers).is_none() {
        return wb_error(StatusCode::UNAUTHORIZED, "unauthorized");
    }
    let now = now_ms();
    let events: Vec<Value> = active_events(now)
        .iter()
        .map(|def| {
            json!({
                "id": def.id,
                "name": def.name,
                "kind": def.kind,
                "daysLeft": event_days_left(def, now),
            })
        })
        .collect();
    wb_ok(json!({
        "events": events,
        "dungeonEntrance": { "x": EVENT_DUNGEON_ENTRANCE.0, "y": EVENT_DUNGEON_ENTRANCE.1 },
    }))
}

// ------------------------------------------------------------ metrics
// 原本: web/app/api/worldbox/metrics/route.ts

const METRICS_DAYS: i64 = 14;

/// GET: 直近14日の日次指標・初回5分ファネル・7日継続率（運営のみ）。
async fn get_metrics(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(session) = wb_session(&state, &headers) else {
        return wb_error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    if !is_admin(&session) {
        return wb_error(StatusCode::FORBIDDEN, "forbidden");
    }
    let now = now_ms();
    let members = load_nations_members(&state).await;
    let member_keys: HashSet<&str> = members.keys().map(String::as_str).collect();
    let users_raw = wb_kv_list(&state, WORLDBOX_METRICS_USERS_NAMESPACE).await;

    let mut rows: Vec<(String, DayMetrics, Value)> = Vec::new();
    for i in (0..METRICS_DAYS).rev() {
        let date = day_key_of(now - i * 86_400_000);
        let day = load_day_metrics(&state, &date).await;
        let econ = load_econ_day(&state, &date).await;
        rows.push((date, day, econ));
    }
    let days: Vec<Value> = rows
        .iter()
        .map(|(date, day, econ)| {
            let union_dau = day.dau.iter().filter(|k| member_keys.contains(k.as_str())).count();
            let union_coverage = if !day.dau.is_empty() {
                union_dau as f64 / day.dau.len() as f64
            } else {
                0.0
            };
            json!({
                "date": date,
                "dau": day.dau.len(),
                "peak": day.peak,
                "blocksPlaced": day.blocks_placed,
                "harvests": day.harvests,
                "chats": { "near": day.chats_near, "global": day.chats_global, "union": day.chats_union },
                "guildShopVolume": day.guild_shop_volume,
                "unionCoverage": union_coverage,
                "econ": econ,
            })
        })
        .collect();

    let users: Vec<UserFirstSteps> = users_raw
        .iter()
        .filter_map(|(_, v)| parse_user_first_steps(v))
        .collect();
    let funnel = funnel_rates(&users);
    let retention7d = match (
        rows.get((METRICS_DAYS - 8) as usize),
        rows.get((METRICS_DAYS - 1) as usize),
    ) {
        (Some(week_ago), Some(today)) => retention_rate(&week_ago.1, &today.1)
            .map(|r| json!(r))
            .unwrap_or(Value::Null),
        _ => Value::Null,
    };
    wb_ok(json!({
        "days": days,
        "funnel": {
            "users": funnel.users,
            "gather": funnel.gather,
            "place": funnel.place,
            "lobby": funnel.lobby,
        },
        "retention7d": retention7d,
    }))
}

// ------------------------------------------------------------ realtime-token
// 原本: web/app/api/worldbox/realtime-token/route.ts

/// POST: リアルタイム中継（WebSocket）用の短期トークン発行。
async fn post_realtime_token(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    uri: Uri,
) -> Response {
    if !wb_same_origin(&state, &headers, &uri) {
        return wb_error(StatusCode::FORBIDDEN, "forbidden");
    }
    let Some(session) = wb_session(&state, &headers) else {
        return wb_error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    let owner_key = wb_owner_key(&session);
    match issue_realtime_token(
        &owner_key,
        &session.username,
        state.config.session_secret(),
        now_ms(),
    ) {
        Some(token) => wb_ok(json!({ "token": token })),
        None => wb_error(StatusCode::SERVICE_UNAVAILABLE, "realtime_unavailable"),
    }
}

// ------------------------------------------------------------ chat
// 原本: web/app/api/worldbox/chat/route.ts

static LAST_POST_AT: OnceLock<StdMutex<HashMap<String, i64>>> = OnceLock::new();

fn last_post_at() -> &'static StdMutex<HashMap<String, i64>> {
    LAST_POST_AT.get_or_init(|| StdMutex::new(HashMap::new()))
}

/// GET ?channel=&space=: 見えるメッセージ（新しい順）。
async fn get_chat(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    if !is_chat_enabled(&state) {
        return wb_error(StatusCode::SERVICE_UNAVAILABLE, "chat_unavailable");
    }
    let Some(session) = wb_session(&state, &headers) else {
        return wb_error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    let channel_raw = params.get("channel").map(|s| Value::String(s.clone()));
    let Some(channel) = as_chat_channel(channel_raw.as_ref()) else {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_channel");
    };
    let channel = channel.to_string();
    let space = space_of(params.get("space").map(String::as_str));
    let owner_key = wb_owner_key(&session);
    let me = load_my_presence(&state, &owner_key).await;
    let members = load_nations_members(&state).await;
    let guild_id = members.get(&owner_key).map(|(id, _)| id.clone());
    let all = load_chat_messages(&state, &channel, &space, guild_id.as_deref()).await;
    let (vx, vy, vspace) = match &me {
        Some(me) => (me.heartbeat.x, me.heartbeat.y, me.heartbeat.space.clone()),
        None => (0.0, 0.0, space.clone()),
    };
    let messages = visible_chat_messages(
        all,
        vx,
        vy,
        &vspace,
        guild_id.as_deref(),
        &channel,
        now_ms(),
    );
    let messages: Vec<Value> = messages.iter().map(|m| m.to_json()).collect();
    wb_ok(json!({ "messages": messages, "guildId": guild_id }))
}

/// POST { channel, text, space }: 投稿。
async fn post_chat(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    uri: Uri,
    body: Bytes,
) -> Response {
    if !wb_same_origin(&state, &headers, &uri) {
        return wb_error(StatusCode::FORBIDDEN, "forbidden");
    }
    let Some(session) = wb_session(&state, &headers) else {
        return wb_error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    if !is_chat_enabled(&state) {
        return wb_error(StatusCode::SERVICE_UNAVAILABLE, "chat_unavailable");
    }
    let Some(body) = wb_parse_body(&body) else {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_request");
    };
    let Some(channel) = as_chat_channel(body.get("channel")) else {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_channel");
    };
    let channel = channel.to_string();
    let Some(text) = sanitize_chat_text(body.get("text")) else {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_text");
    };
    let owner_key = wb_owner_key(&session);
    let now = now_ms();
    {
        let map = last_post_at().lock().unwrap();
        let last = map.get(&owner_key).copied().unwrap_or(0);
        if now - last < CHAT_MIN_INTERVAL_MS {
            return wb_error(StatusCode::TOO_MANY_REQUESTS, "too_fast");
        }
    }
    let me = load_my_presence(&state, &owner_key).await;
    let space = match &me {
        Some(me) => me.heartbeat.space.clone(),
        None => sanitize_presence_space(body.get("space")),
    };
    let members = load_nations_members(&state).await;
    let membership = members.get(&owner_key);
    if channel == "union" && membership.is_none() {
        return wb_error(StatusCode::CONFLICT, "no_union");
    }
    let name = {
        let from_session = session.username.trim();
        if from_session.is_empty() {
            "プレイヤー".to_string()
        } else {
            from_session.to_string()
        }
    };
    let message = ChatMessage {
        id: random_uuid(),
        channel: channel.clone(),
        name,
        text,
        at: now,
        x: me.as_ref().map(|m| m.heartbeat.x).unwrap_or(0.0),
        y: me.as_ref().map(|m| m.heartbeat.y).unwrap_or(0.0),
        space,
        guild_id: if channel == "union" {
            membership.map(|(id, _)| id.clone())
        } else {
            None
        },
        from_discord: false,
    };
    if !append_chat_message(&state, &message).await {
        return wb_error(StatusCode::SERVICE_UNAVAILABLE, "store_failed");
    }
    last_post_at()
        .lock()
        .unwrap()
        .insert(owner_key.clone(), now);
    let field = match channel.as_str() {
        "proximity" => "chatsNear",
        "global" => "chatsGlobal",
        _ => "chatsUnion",
    };
    bump_metric(&state, field, 1, now).await;
    // ユニオンは Discord 連携チャンネルへも流す（Bot ワーカーが投稿する）。
    if channel == "union" {
        if let Some((nation_id, _)) = membership {
            let settings = load_union_chat_settings(&state, nation_id).await;
            let directory = if settings.mode == "global" {
                load_discord_directory(&state, nation_id).await
            } else {
                None
            };
            if let Some(channel_id) = resolve_linked_channel_id(&settings, directory.as_ref()) {
                enqueue_chat_outbox(
                    &state,
                    &json!({
                        "id": message.id,
                        "guildId": nation_id,
                        "channelId": channel_id,
                        "name": message.name,
                        "text": message.text,
                        "at": now,
                        "status": "pending",
                    }),
                )
                .await;
            }
        }
    }
    wb_ok(json!({ "ok": true, "message": message.to_json() }))
}

// ------------------------------------------------------------ ops
// 原本: web/app/api/worldbox/ops/route.ts

/// GET: 凍結状態（全員）+ 通報と凍結の詳細（運営のみ）。
async fn get_ops(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(session) = wb_session(&state, &headers) else {
        return wb_error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    let frozen = load_frozen(&state).await;
    if !is_admin(&session) {
        return wb_ok(json!({ "frozen": frozen }));
    }
    let reports = load_reports(&state).await;
    let recent: Vec<Value> = reports.iter().rev().take(30).map(|r| r.to_json()).collect();
    wb_ok(json!({ "frozen": frozen, "reports": recent }))
}

/// POST { action, ... }: 通報 / 凍結 / タイル巻き戻し。
async fn post_ops(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    uri: Uri,
    body: Bytes,
) -> Response {
    if !wb_same_origin(&state, &headers, &uri) {
        return wb_error(StatusCode::FORBIDDEN, "forbidden");
    }
    let Some(session) = wb_session(&state, &headers) else {
        return wb_error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    let Some(body) = wb_parse_body(&body) else {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_request");
    };
    let owner_key = wb_owner_key(&session);
    let action = body.get("action").and_then(|v| v.as_str());

    if action == Some("report") {
        let text = body
            .get("text")
            .and_then(|v| v.as_str())
            .map(|s| crate::weblib::worldbox::g1::presence::slice_utf16(s.trim(), 300))
            .unwrap_or_default();
        if text.is_empty() {
            return wb_error(StatusCode::BAD_REQUEST, "empty_text");
        }
        let coord = |key: &str| {
            body.get(key)
                .and_then(|v| v.as_f64())
                .map(|n| n.floor() as i64)
        };
        let report = ReportEntry {
            id: random_uuid(),
            reporter: owner_key,
            text,
            x: coord("x"),
            y: coord("y"),
            at: now_ms(),
        };
        if !append_report(&state, report).await {
            return wb_error(StatusCode::SERVICE_UNAVAILABLE, "store_failed");
        }
        return wb_ok(json!({ "ok": true }));
    }

    if !is_admin(&session) {
        return wb_error(StatusCode::FORBIDDEN, "admin_only");
    }

    if action == Some("freeze") {
        let on = body.get("on") == Some(&Value::Bool(true));
        if !store_frozen(&state, on).await {
            return wb_error(StatusCode::SERVICE_UNAVAILABLE, "store_failed");
        }
        return wb_ok(json!({ "ok": true, "frozen": on }));
    }

    if action == Some("rollback_tile") {
        if !is_tiles_enabled(&state) {
            return wb_error(StatusCode::SERVICE_UNAVAILABLE, "tiles_unavailable");
        }
        let num = |key: &str| body.get(key).and_then(|v| v.as_f64());
        let (x, y, to_at) = (num("x"), num("y"), num("toAt"));
        let (Some(x), Some(y), Some(to_at)) = (x, y, to_at) else {
            return wb_error(StatusCode::BAD_REQUEST, "invalid_request");
        };
        if !x.is_finite() || !y.is_finite() || !to_at.is_finite() {
            return wb_error(StatusCode::BAD_REQUEST, "invalid_request");
        }
        let (x, y, to_at) = (x.floor() as i64, y.floor() as i64, to_at as i64);
        let key = format!("{x},{y}");
        if parse_tile_key(&key).is_none() {
            return wb_error(StatusCode::BAD_REQUEST, "invalid_tile");
        }
        // 当日と前日のジャーナルから探す。
        let now = now_ms();
        let mut seen_dates = HashSet::new();
        let dates: Vec<String> = vec![
            day_key_of(to_at),
            day_key_of(to_at - 86_400_000),
            day_key_of(now),
        ]
        .into_iter()
        .filter(|d| seen_dates.insert(d.clone()))
        .collect();
        let mut target: Option<Value> = None;
        for date in &dates {
            let entries = load_tile_journal(&state, date).await;
            if let Some(found) = state_at_time(&entries, &key, to_at) {
                target = Some(found);
                break;
            }
        }
        let Some(target) = target else {
            return wb_error(StatusCode::NOT_FOUND, "no_journal");
        };
        let _guard = wb_user_lock(&format!("tile:{x},{y}")).await;
        if !store_tile_override(&state, x, y, &target).await {
            return wb_error(StatusCode::SERVICE_UNAVAILABLE, "store_failed");
        }
        return wb_ok(json!({ "ok": true, "restored": target }));
    }

    wb_error(StatusCode::BAD_REQUEST, "invalid_action")
}

// ------------------------------------------------------------ テスト

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::test_support::*;
    use axum::http::Method;

    const WB: &str = "/api/worldbox";
    const OWNER_KEY: &str = "discord:424242424242424242";

    #[tokio::test]
    async fn gate_reflects_discord_session() {
        let (app, _state, cookie) = logged_in_app(None).await;
        let (status, value) =
            call(app.clone(), Method::GET, &format!("{WB}/gate"), None, None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value["allowed"], json!(false));
        let (status, value) =
            call(app, Method::GET, &format!("{WB}/gate"), Some(&cookie), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value["allowed"], json!(true));
    }

    #[tokio::test]
    async fn save_get_creates_and_put_validates() {
        let (app, state, cookie) = logged_in_app(None).await;
        // 未ログインは 401。
        let (status, value) =
            call(app.clone(), Method::GET, &format!("{WB}/save"), None, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(value["error"], json!("unauthorized"));
        // 初回 GET: 新規セーブが作られ KV へ保存される。
        let (status, value) = call(
            app.clone(),
            Method::GET,
            &format!("{WB}/save"),
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let fresh = value["save"].as_str().unwrap().to_string();
        let parsed = parse_save(Some(&fresh)).unwrap();
        assert_eq!(parsed.space, "world");
        assert_eq!(
            state.kv_get("worldbox_save", OWNER_KEY),
            Some(Value::String(fresh.clone()))
        );
        // 2回目は同じセーブが返る。
        let (status, value) = call(
            app.clone(),
            Method::GET,
            &format!("{WB}/save"),
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value["save"], json!(fresh));
        // 近傍への PUT は通る。
        let moved = serialize_save(
            &WorldBoxState {
                space: "world".to_string(),
                x: parsed.x + 1.0,
                y: parsed.y,
                world_return: None,
            },
            None,
        );
        let (status, value) = call(
            app.clone(),
            Method::PUT,
            &format!("{WB}/save"),
            Some(&cookie),
            Some(json!({ "save": moved })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value["saved"], json!(true));
        // 壊れたセーブは 400。
        let (status, value) = call(
            app.clone(),
            Method::PUT,
            &format!("{WB}/save"),
            Some(&cookie),
            Some(json!({ "save": "{\"version\":5}" })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(value["error"], json!("invalid_save"));
        // 遠方へのジャンプは 409（プレゼンス無し→セーブ基準）。
        let far = serialize_save(
            &WorldBoxState {
                space: "world".to_string(),
                x: parsed.x + 500.0,
                y: parsed.y,
                world_return: None,
            },
            None,
        );
        let (status, value) = call(
            app,
            Method::PUT,
            &format!("{WB}/save"),
            Some(&cookie),
            Some(json!({ "save": far })),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(value["error"], json!("position_jump"));
    }

    #[tokio::test]
    async fn presence_heartbeat_list_and_delete() {
        let (app, state, cookie) = logged_in_app(None).await;
        // 他人のプレゼンスを直接入れる。
        let now = now_ms();
        state.kv_put(
            "worldbox_presence",
            "discord:111",
            Value::String(
                json!({
                    "name": "other", "x": 3, "y": 4, "vx": 0, "vy": 0, "face": 1,
                    "space": "world", "ts": now
                })
                .to_string(),
            ),
        );
        // ハートビート。
        let (status, value) = call(
            app.clone(),
            Method::PUT,
            &format!("{WB}/presence"),
            Some(&cookie),
            Some(json!({ "name": "me", "x": 10, "y": 10, "space": "world" })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value["ok"], json!(true));
        assert!(state.kv_get("worldbox_presence", OWNER_KEY).is_some());
        // GET: 自分は除かれ、他者が見える。
        let (status, value) = call(
            app.clone(),
            Method::GET,
            &format!("{WB}/presence?space=world"),
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let players = value["players"].as_array().unwrap();
        assert_eq!(players.len(), 1);
        assert_eq!(players[0]["id"], json!(presence_id_for("discord:111")));
        assert_eq!(players[0]["role"], json!("free"));
        // 不正なハートビートは 400。
        let (status, value) = call(
            app.clone(),
            Method::PUT,
            &format!("{WB}/presence"),
            Some(&cookie),
            Some(json!({ "x": "a", "y": 1 })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(value["error"], json!("invalid_heartbeat"));
        // 即時テレポートは 409。
        let (status, value) = call(
            app.clone(),
            Method::PUT,
            &format!("{WB}/presence"),
            Some(&cookie),
            Some(json!({ "x": 900, "y": 900, "space": "world" })),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(value["error"], json!("position_jump"));
        // DELETE で消える。
        let (status, _) = call(
            app,
            Method::DELETE,
            &format!("{WB}/presence"),
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(state.kv_get("worldbox_presence", OWNER_KEY).is_none());
    }

    #[tokio::test]
    async fn events_requires_login_and_returns_shape() {
        let (app, _state, cookie) = logged_in_app(None).await;
        let (status, _) = call(
            app.clone(),
            Method::GET,
            &format!("{WB}/events"),
            None,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        let (status, value) = call(
            app,
            Method::GET,
            &format!("{WB}/events"),
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(value["events"].is_array());
        assert_eq!(value["dungeonEntrance"], json!({ "x": -9999, "y": -9999 }));
    }

    #[tokio::test]
    async fn realtime_token_issues_v1_token() {
        let (app, _state, cookie) = logged_in_app(None).await;
        let (status, _value) = call(
            app.clone(),
            Method::POST,
            &format!("{WB}/realtime-token"),
            None,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        let (status, value) = call(
            app,
            Method::POST,
            &format!("{WB}/realtime-token"),
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(value["token"].as_str().unwrap().starts_with("v1."));
    }

    #[tokio::test]
    async fn chat_post_get_and_rate_limit() {
        let (app, _state, cookie) = logged_in_app(None).await;
        // 不正チャンネルは 400。
        let (status, value) = call(
            app.clone(),
            Method::POST,
            &format!("{WB}/chat"),
            Some(&cookie),
            Some(json!({ "channel": "bad", "text": "hi" })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(value["error"], json!("invalid_channel"));
        // 投稿できる。
        let (status, value) = call(
            app.clone(),
            Method::POST,
            &format!("{WB}/chat"),
            Some(&cookie),
            Some(json!({ "channel": "global", "text": "hello world" })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value["message"]["text"], json!("hello world"));
        // 直後の連投は 429。
        let (status, value) = call(
            app.clone(),
            Method::POST,
            &format!("{WB}/chat"),
            Some(&cookie),
            Some(json!({ "channel": "global", "text": "again" })),
        )
        .await;
        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(value["error"], json!("too_fast"));
        // GET で見える。
        let (status, value) = call(
            app,
            Method::GET,
            &format!("{WB}/chat?channel=global"),
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let messages = value["messages"].as_array().unwrap();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0]["text"], json!("hello world"));
        assert_eq!(value["guildId"], Value::Null);
    }

    /// 運営テスト用: OWNER_ID のセッションでアプリを組む。
    async fn admin_app() -> (axum::Router, Arc<MockState>, String) {
        std::env::set_var("WORLDBOX_ADMIN_IDS", OWNER_ID);
        let (base, state) = spawn_bot_api().await;
        seed_session(&state, OWNER_SID, OWNER_ID);
        seed_registry(&state);
        let guilds_url = spawn_guilds(manageable_guilds_json()).await;
        let app = build_app(&base, &guilds_url, None);
        let cookie = session_cookie(OWNER_ID, Some(OWNER_SID));
        (app, state, cookie)
    }

    #[tokio::test]
    async fn metrics_forbidden_for_non_admin() {
        let (app, _state, cookie) = logged_in_app(None).await;
        let (status, value) = call(
            app,
            Method::GET,
            &format!("{WB}/metrics"),
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(value["error"], json!("forbidden"));
    }

    #[tokio::test]
    async fn metrics_admin_gets_14_days() {
        let (app, state, cookie) = admin_app().await;
        // 今日の指標を1件入れる。
        let today = day_key_of(now_ms());
        state.kv_put(
            "worldbox_metrics",
            &today,
            Value::String(
                json!({
                    "date": today, "dau": [OWNER_KEY], "peak": 3, "blocksPlaced": 2,
                    "harvests": 0, "chatsNear": 0, "chatsGlobal": 1, "chatsUnion": 0,
                    "guildShopVolume": 0, "unionMembers": 0
                })
                .to_string(),
            ),
        );
        let (status, value) = call(
            app,
            Method::GET,
            &format!("{WB}/metrics"),
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let days = value["days"].as_array().unwrap();
        assert_eq!(days.len(), 14);
        assert_eq!(days[13]["date"], json!(today));
        assert_eq!(days[13]["dau"], json!(1));
        assert_eq!(days[13]["peak"], json!(3));
        assert_eq!(value["funnel"]["users"], json!(0));
    }

    #[tokio::test]
    async fn ops_report_freeze_and_rollback() {
        let (app, state, cookie) = logged_in_app(None).await;
        // 一般ユーザーは凍結状態だけ見える。
        let (status, value) = call(
            app.clone(),
            Method::GET,
            &format!("{WB}/ops"),
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value["frozen"], json!(false));
        assert!(value.get("reports").is_none());
        // 通報は誰でもできる。
        let (status, _) = call(
            app.clone(),
            Method::POST,
            &format!("{WB}/ops"),
            Some(&cookie),
            Some(json!({ "action": "report", "text": "荒らしです", "x": 1.9, "y": 2 })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let reports = state.kv_get("worldbox_ops", "reports").unwrap();
        assert!(reports.to_string().contains("荒らしです"));
        // 空テキストは 400。
        let (status, value) = call(
            app.clone(),
            Method::POST,
            &format!("{WB}/ops"),
            Some(&cookie),
            Some(json!({ "action": "report", "text": "  " })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(value["error"], json!("empty_text"));
        // 凍結は運営のみ。
        let (status, value) = call(
            app.clone(),
            Method::POST,
            &format!("{WB}/ops"),
            Some(&cookie),
            Some(json!({ "action": "freeze", "on": true })),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(value["error"], json!("admin_only"));

        // 運営で凍結と巻き戻し。
        let (app, state, cookie) = admin_app().await;
        let (status, value) = call(
            app.clone(),
            Method::POST,
            &format!("{WB}/ops"),
            Some(&cookie),
            Some(json!({ "action": "freeze", "on": true })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value["frozen"], json!(true));
        // ジャーナルが無いタイルは 404。
        let now = now_ms();
        let (status, value) = call(
            app.clone(),
            Method::POST,
            &format!("{WB}/ops"),
            Some(&cookie),
            Some(json!({ "action": "rollback_tile", "x": 3, "y": 4, "toAt": now })),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(value["error"], json!("no_journal"));
        // ジャーナルを入れて巻き戻す。
        let today = day_key_of(now);
        state.kv_put(
            "worldbox_tile_journal",
            &today,
            Value::String(
                json!([{
                    "key": "3,4", "prev": null,
                    "next": { "tile": 5, "ownerId": "discord:1" },
                    "actor": "discord:1", "at": now - 1000
                }])
                .to_string(),
            ),
        );
        let (status, value) = call(
            app,
            Method::POST,
            &format!("{WB}/ops"),
            Some(&cookie),
            Some(json!({ "action": "rollback_tile", "x": 3, "y": 4, "toAt": now })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            value["restored"],
            json!({ "tile": 5, "ownerId": "discord:1" })
        );
        let stored = state.kv_get("worldbox_tiles", "3,4").unwrap();
        assert!(stored.as_str().unwrap().contains("\"tile\":5"));
    }
}
