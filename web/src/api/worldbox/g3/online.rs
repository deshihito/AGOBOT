//! g3 ルートが使う *-online.ts 相当の保存・連携ヘルパー。
//! 名前空間・キー・値形式は原本どおり。原本が他グループ担当の lib
//! （presence / save / nations / nation-settings / chat / metrics /
//! ground-items / tiles / station / union-goals）については、原本の
//! 名前空間・キー・値形式をここから直接読み書きする（重複移植はしない）。

use std::collections::HashMap;
use std::sync::{Mutex as StdMutex, OnceLock};

use serde_json::{json, Map, Value};

use crate::api::worldbox::{
    wb_bot_api, wb_kv_delete, wb_kv_get_string, wb_kv_list, wb_kv_set_string, wb_user_lock,
};
use crate::db::bot_api::BotApiFilter;
use crate::weblib::worldbox::g3::board as wb_board;
use crate::weblib::worldbox::g3::bridge as wb_bridge;
use crate::weblib::worldbox::g3::guild_shop as wb_gshop;
use crate::weblib::worldbox::g3::market as wb_market;
use crate::weblib::worldbox::g3::profile as wb_profile;
use crate::weblib::worldbox::g3::shared as wb_shared;
use crate::weblib::worldbox::g3::stalls as wb_stalls;
use crate::weblib::worldbox::g3::trade as wb_trade;
use crate::weblib::worldbox::g3::util::{now_ms, random_uuid};
use crate::AppState;

pub const NS_PROFILES: &str = "worldbox_profiles";
pub const NS_PRESENCE: &str = "worldbox_presence";
pub const NS_SAVE: &str = "worldbox_save";
pub const NS_NATIONS: &str = "worldbox_nations";
pub const NS_NATION_SETTINGS: &str = "worldbox_nation_settings";
pub const NS_UNION_SETTINGS: &str = "worldbox_union_settings";
pub const NS_DISCORD_DIRECTORY: &str = "worldbox_discord_directory";
pub const NS_CHAT_OUTBOX: &str = "worldbox_chat_outbox";
pub const NS_METRICS: &str = "worldbox_metrics";
pub const NS_GROUND_ITEMS: &str = "worldbox_ground_items";
pub const NS_TILES: &str = "worldbox_tiles";
pub const NS_UNION_GOALS: &str = "worldbox_union_goals";
pub const NS_FISHING: &str = "worldbox_fishing";
pub const NS_ECONOMY_APPLIED: &str = "worldbox_economy_applied";
pub const NS_ECONOMY_METRICS: &str = "worldbox_metrics_econ";
pub const WORLDBOX_HISTORY_ID: &str = "WORLD_BOX";
pub const NEW_USER_BALANCE: i64 = 10_000;

pub fn enabled(state: &AppState) -> bool {
    wb_bot_api(state).is_some()
}

/// kvGet の生値（オブジェクト保存の名前空間用）。失敗・未設定は None。
pub async fn kv_raw(state: &AppState, namespace: &str, key: &str) -> Option<Value> {
    let client = wb_bot_api(state)?;
    client.kv_get(namespace, key).await.ok().flatten()
}

/// kvSet の生値版（オブジェクトのまま保存する。原本 kvSet(ns, key, obj)）。
pub async fn kv_set_raw(state: &AppState, namespace: &str, key: &str, value: Value) -> bool {
    let Some(client) = wb_bot_api(state) else {
        return false;
    };
    client.kv_set(namespace, key, value).await.is_ok()
}

// ---------------------------------------------------------------- profile-online
pub const SPAWN_PROTECT_MS: i64 = 5 * 60 * 1000;

/// 原本 loadProfile。読み取り失敗時は既定値（保存しない）、
/// レコードが無い場合だけスポーン保護を刻んで保存する。
pub async fn load_profile(state: &AppState, owner_key: &str) -> Value {
    let Some(client) = wb_bot_api(state) else {
        return wb_profile::default_profile();
    };
    match client.kv_get(NS_PROFILES, owner_key).await {
        Ok(Some(raw)) => {
            let text = match raw {
                Value::String(s) => s,
                other => other.to_string(),
            };
            wb_profile::parse_profile(&Value::String(text))
        }
        Ok(None) => {
            // 初回: スポーン保護を刻んで保存する
            let mut fresh = wb_profile::parse_profile(&Value::Null);
            if let Some(obj) = fresh.as_object_mut() {
                obj.insert(
                    "spawnProtectedUntil".to_string(),
                    json!(now_ms() + SPAWN_PROTECT_MS),
                );
            }
            let text = wb_profile::serialize_profile(&fresh);
            let _ = wb_kv_set_string(state, NS_PROFILES, owner_key, &text).await;
            fresh
        }
        Err(_) => wb_profile::default_profile(),
    }
}

/// 原本 storeProfile。
pub async fn store_profile(state: &AppState, owner_key: &str, profile: &Value) -> bool {
    if !enabled(state) {
        return false;
    }
    let text = wb_profile::serialize_profile(profile);
    wb_kv_set_string(state, NS_PROFILES, owner_key, &text).await
}

// ---------------------------------------------------------------- presence-online
/// 原本 loadMyPresence（鮮度切れは None）。
pub async fn load_my_presence(state: &AppState, owner_key: &str) -> Option<Value> {
    if !enabled(state) {
        return None;
    }
    let raw = kv_raw(state, NS_PRESENCE, owner_key).await?;
    let entry = wb_shared::parse_presence_entry(&wb_shared::presence_id_for(owner_key), &raw)?;
    if !wb_shared::is_fresh_presence(&entry, now_ms()) {
        return None;
    }
    Some(entry)
}

/// 原本 listPresence（鮮度フィルタなし）。
pub async fn list_presence(state: &AppState) -> Vec<Value> {
    if !enabled(state) {
        return Vec::new();
    }
    let rows = wb_kv_list(state, NS_PRESENCE).await;
    let mut entries = Vec::new();
    for (key, raw) in &rows {
        if let Some(entry) = wb_shared::parse_presence_entry(&wb_shared::presence_id_for(key), raw)
        {
            entries.push(entry);
        }
    }
    entries
}

/// 原本 listPresenceWithOwners: (ownerKey, entry) の新鮮なものだけ。
pub async fn list_presence_with_owners(state: &AppState) -> Vec<(String, Value)> {
    if !enabled(state) {
        return Vec::new();
    }
    let rows = wb_kv_list(state, NS_PRESENCE).await;
    let now = now_ms();
    let mut out = Vec::new();
    for (key, raw) in &rows {
        if let Some(entry) = wb_shared::parse_presence_entry(&wb_shared::presence_id_for(key), raw)
        {
            if wb_shared::is_fresh_presence(&entry, now) {
                out.push((key.clone(), entry));
            }
        }
    }
    out
}

/// 原本 findPresenceOwnerKey（steal の対象解決用）。
pub async fn find_presence_owner_key(state: &AppState, presence_id: &str) -> Option<String> {
    if !enabled(state) {
        return None;
    }
    let rows = wb_kv_list(state, NS_PRESENCE).await;
    for (key, raw) in &rows {
        if wb_shared::presence_id_for(key) != presence_id {
            continue;
        }
        let entry = wb_shared::parse_presence_entry(presence_id, raw)?;
        if now_ms() - entry.get("ts").and_then(|v| v.as_i64()).unwrap_or(0)
            <= wb_shared::PRESENCE_FRESH_MS
        {
            return Some(key.clone());
        }
        return None;
    }
    None
}

// ---------------------------------------------------------------- save-online
/// 原本 loadWorldBoxSave。
pub async fn load_worldbox_save(state: &AppState, owner_key: &str) -> Option<String> {
    if !enabled(state) {
        return None;
    }
    let raw = wb_kv_get_string(state, NS_SAVE, owner_key).await?;
    if raw.is_empty() || raw.len() > 262_144 {
        return None;
    }
    Some(raw)
}

// ---------------------------------------------------------------- station-online
fn stations_for(space: &str, tent_tier: i64) -> Vec<Value> {
    let key = match space {
        "lobby" => "lobby",
        "lobby2" => "lobby2",
        "lobby3" => "lobby3",
        "tent" => match tent_tier {
            1 => "tent1",
            2 => "tent2",
            _ => "tent0",
        },
        _ => return Vec::new(),
    };
    let parsed: Value = serde_json::from_str(crate::weblib::worldbox::g3::data::STATIONS_JSON)
        .unwrap_or(Value::Null);
    parsed
        .get(key)
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default()
}

fn station_match_tier(obj: &Value, tx: i64, ty: i64) -> i32 {
    let (ox, oy) = (
        obj.get("x").and_then(|v| v.as_i64()).unwrap_or(0),
        obj.get("y").and_then(|v| v.as_i64()).unwrap_or(0),
    );
    let (w, h) = (
        obj.get("w").and_then(|v| v.as_i64()).unwrap_or(1),
        obj.get("h").and_then(|v| v.as_i64()).unwrap_or(1),
    );
    let in_x = tx >= ox && tx < ox + w;
    let in_y = ty >= oy && ty < oy + h;
    if in_x && (ty == oy - 1 || ty == oy + h) {
        return 1;
    }
    if in_y && (tx == ox - 1 || tx == ox + w) {
        return 1;
    }
    if tx >= ox - 1 && tx <= ox + w && ty >= oy - 1 && ty <= oy + h {
        return 2;
    }
    0
}

/// lobby.ts の stationNear。
pub fn station_near(objects: &[Value], tx: i64, ty: i64) -> Option<String> {
    let mut diagonal: Option<String> = None;
    for obj in objects {
        let Some(station) = obj.get("station").and_then(|v| v.as_str()) else {
            continue;
        };
        match station_match_tier(obj, tx, ty) {
            1 => return Some(station.to_string()),
            2 if diagonal.is_none() => diagonal = Some(station.to_string()),
            _ => {}
        }
    }
    diagonal
}

/// lobby.ts の stationGenreNear。
pub fn station_genre_near(objects: &[Value], tx: i64, ty: i64) -> Option<String> {
    let mut diagonal: Option<String> = None;
    for obj in objects {
        if obj.get("station").and_then(|v| v.as_str()) != Some("shop") {
            continue;
        }
        let Some(genre) = obj.get("genre").and_then(|v| v.as_str()) else {
            continue;
        };
        match station_match_tier(obj, tx, ty) {
            1 => return Some(genre.to_string()),
            2 if diagonal.is_none() => diagonal = Some(genre.to_string()),
            _ => {}
        }
    }
    diagonal
}

/// station-online の loadMyIndoorPosition。
async fn load_my_indoor_position(
    state: &AppState,
    owner_key: &str,
) -> Option<(Vec<Value>, i64, i64)> {
    if !enabled(state) {
        return None;
    }
    let presence = load_my_presence(state, owner_key).await;
    let (space, x, y) = match &presence {
        Some(p) => (
            p.get("space")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            p.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0),
            p.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0),
        ),
        None => {
            let saved =
                wb_shared::parse_save(load_worldbox_save(state, owner_key).await.as_deref())?;
            (
                saved
                    .get("space")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                saved.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0),
                saved.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0),
            )
        }
    };
    if !["lobby", "lobby2", "lobby3", "tent"].contains(&space.as_str()) {
        if presence.is_some() {
            return None;
        }
        return None;
    }
    let tier = if space == "tent" {
        let profile = load_profile(state, owner_key).await;
        profile
            .get("tentTier")
            .and_then(|v| v.as_i64())
            .unwrap_or(0)
    } else {
        0
    };
    Some((
        stations_for(&space, tier),
        x.floor() as i64,
        y.floor() as i64,
    ))
}

/// 原本 loadMyLobbyStation。
pub async fn load_my_lobby_station(state: &AppState, owner_key: &str) -> Option<String> {
    let (objects, tx, ty) = load_my_indoor_position(state, owner_key).await?;
    station_near(&objects, tx, ty)
}

/// 原本 loadMyLobbyShopGenre。
pub async fn load_my_lobby_shop_genre(state: &AppState, owner_key: &str) -> Option<String> {
    let (objects, tx, ty) = load_my_indoor_position(state, owner_key).await?;
    let station = station_near(&objects, tx, ty)?;
    if station == "smith" {
        return Some("smith".to_string());
    }
    if station != "shop" {
        return None;
    }
    station_genre_near(&objects, tx, ty)
}

/// tiles-online の loadTileOverride（1タイル）。
pub async fn load_tile_override(state: &AppState, x: i64, y: i64) -> Option<Value> {
    if !enabled(state) {
        return None;
    }
    let raw = kv_raw(state, NS_TILES, &format!("{x},{y}")).await?;
    wb_shared::parse_tile_override_block(&raw)
}

/// 原本 loadMyWorldStationKinds。
pub async fn load_my_world_station_kinds(state: &AppState, owner_key: &str) -> Vec<&'static str> {
    let mut kinds: Vec<&'static str> = Vec::new();
    if !enabled(state) {
        return kinds;
    }
    let presence = load_my_presence(state, owner_key).await;
    let (wx, wy) = match &presence {
        Some(p) if p.get("space").and_then(|v| v.as_str()) == Some("world") => (
            p.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0).floor() as i64,
            p.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0).floor() as i64,
        ),
        Some(_) => return kinds,
        None => {
            let saved =
                wb_shared::parse_save(load_worldbox_save(state, owner_key).await.as_deref());
            match saved {
                Some(s) if s.get("space").and_then(|v| v.as_str()) == Some("world") => (
                    s.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0).floor() as i64,
                    s.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0).floor() as i64,
                ),
                _ => return kinds,
            }
        }
    };
    for dy in -2..=2i64 {
        for dx in -2..=2i64 {
            if let Some(ov) = load_tile_override(state, wx + dx, wy + dy).await {
                let item_id = ov
                    .get("block")
                    .and_then(|b| b.get("itemId"))
                    .and_then(|v| v.as_str());
                for kind in wb_shared::placed_station_kinds(item_id) {
                    if !kinds.contains(kind) {
                        kinds.push(kind);
                    }
                }
            }
        }
    }
    kinds
}

// ---------------------------------------------------------------- nations-online
/// 原本 loadNationsState。
pub async fn load_nations_state(state: &AppState) -> Value {
    if !enabled(state) {
        return json!({ "nations": {}, "members": {} });
    }
    let nations = kv_raw(state, NS_NATIONS, "nations")
        .await
        .unwrap_or(Value::Null);
    let members = kv_raw(state, NS_NATIONS, "members")
        .await
        .unwrap_or(Value::Null);
    wb_shared::parse_nations_state(&nations, &members)
}

// ---------------------------------------------------------------- nation-settings-online
/// 原本 loadNationSettings。
pub async fn load_nation_settings(state: &AppState, guild_id: &str) -> Value {
    if !enabled(state) {
        return wb_shared::default_nation_settings();
    }
    match kv_raw(state, NS_NATION_SETTINGS, guild_id).await {
        Some(raw) => wb_shared::parse_nation_settings(&raw),
        None => wb_shared::default_nation_settings(),
    }
}

async fn store_nation_settings(state: &AppState, guild_id: &str, settings: &Value) -> bool {
    if !enabled(state) {
        return false;
    }
    wb_kv_set_string(state, NS_NATION_SETTINGS, guild_id, &settings.to_string()).await
}

/// 原本 updateNationSettings（ロック内で読み→変換→保存）。
pub async fn update_nation_settings(
    state: &AppState,
    guild_id: &str,
    f: impl Fn(&Value) -> Option<Value>,
) -> Option<Value> {
    let _guard = wb_user_lock(&format!("nation-settings:{guild_id}")).await;
    let current = load_nation_settings(state, guild_id).await;
    let Some(next) = f(&current) else {
        return Some(current);
    };
    if !store_nation_settings(state, guild_id, &next).await {
        return None;
    }
    Some(next)
}

// ---------------------------------------------------------------- chat-online（イベント）
/// 原本 enqueueUnionDiscordEvent（ベストエフォート）。
pub async fn enqueue_union_discord_event(
    state: &AppState,
    guild_id: Option<&str>,
    title: &str,
    body: &str,
    id: Option<String>,
) -> bool {
    let Some(guild_id) = guild_id else {
        return false;
    };
    if !enabled(state) {
        return false;
    }
    let Some(text) = wb_shared::sanitize_event_text(body) else {
        return false;
    };
    let name = {
        let n = wb_shared::sanitize_chat_name(title);
        if n.is_empty() {
            "WORLD BOX".to_string()
        } else {
            n
        }
    };
    let settings_raw = kv_raw(state, NS_UNION_SETTINGS, guild_id)
        .await
        .unwrap_or(Value::Null);
    let settings = wb_shared::parse_union_chat_settings(&settings_raw);
    if settings.get("mode").and_then(|v| v.as_str()) == Some("none")
        || settings.get("events").and_then(|v| v.as_bool()) == Some(false)
    {
        return false;
    }
    let directory_global = if settings.get("mode").and_then(|v| v.as_str()) == Some("global") {
        kv_raw(state, NS_DISCORD_DIRECTORY, guild_id)
            .await
            .and_then(|raw| wb_shared::discord_directory_global_channel(&raw))
    } else {
        None
    };
    let Some(channel_id) =
        wb_shared::resolve_linked_channel_id(&settings, directory_global.as_deref())
    else {
        return false;
    };
    let entry = json!({
        "id": id.unwrap_or_else(|| format!("ev-{}", random_uuid())),
        "guildId": guild_id,
        "channelId": channel_id,
        "name": name,
        "text": text,
        "at": now_ms(),
        "status": "pending",
        "kind": "event",
    });
    let entry_id = entry
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    wb_kv_set_string(state, NS_CHAT_OUTBOX, &entry_id, &entry.to_string()).await
}

// ---------------------------------------------------------------- metrics-online
/// 原本 bumpMetric（ベストエフォート）。
pub async fn bump_metric(state: &AppState, field: &str, by: i64, now: i64) {
    if by <= 0 || !enabled(state) {
        return;
    }
    let date = crate::db::bot_api::iso_from_unix_ms(now)[..10].to_string();
    let _guard = wb_user_lock("metrics:day").await;
    let raw = kv_raw(state, NS_METRICS, &date)
        .await
        .unwrap_or(Value::Null);
    let mut day = wb_shared::parse_day_metrics(&raw, &date);
    if let Some(obj) = day.as_object_mut() {
        let cur = obj.get(field).and_then(|v| v.as_i64()).unwrap_or(0);
        obj.insert(field.to_string(), json!(cur + by));
    }
    let _ = wb_kv_set_string(state, NS_METRICS, &date, &day.to_string()).await;
}

// ---------------------------------------------------------------- ground-items-online
/// 原本 loadMyPosition。
pub async fn load_my_position(state: &AppState, owner_key: &str) -> Option<(String, i64, i64)> {
    if let Some(p) = load_my_presence(state, owner_key).await {
        return Some((
            p.get("space")
                .and_then(|v| v.as_str())
                .unwrap_or("world")
                .to_string(),
            p.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0).floor() as i64,
            p.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0).floor() as i64,
        ));
    }
    let saved = wb_shared::parse_save(load_worldbox_save(state, owner_key).await.as_deref())?;
    Some((
        saved
            .get("space")
            .and_then(|v| v.as_str())
            .unwrap_or("world")
            .to_string(),
        saved
            .get("x")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0)
            .floor() as i64,
        saved
            .get("y")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0)
            .floor() as i64,
    ))
}

/// 原本 addGroundItemDrop。
pub async fn add_ground_item_drop(state: &AppState, space: &str, item: Value) -> bool {
    if !enabled(state) || !wb_shared::is_valid_ground_space(space) {
        return false;
    }
    let _guard = wb_user_lock(&format!("ground-items:{space}")).await;
    let raw = kv_raw(state, NS_GROUND_ITEMS, space)
        .await
        .unwrap_or(Value::Null);
    let current = wb_shared::parse_ground_items(&raw);
    let next = wb_shared::add_ground_item(&current, item, now_ms());
    let text = wb_shared::serialize_ground_items(&next);
    wb_kv_set_string(state, NS_GROUND_ITEMS, space, &text).await
}

// ---------------------------------------------------------------- progress-online
/// 原本 notifyAchievementDiscord（ベストエフォート）。
pub async fn notify_achievement_discord(
    state: &AppState,
    owner_key: &str,
    actor_name: &str,
    before: &Value,
    after: &Value,
) {
    let unlocked = wb_board::newly_unlocked_announcements(before, after);
    if unlocked.is_empty() {
        return;
    }
    let nations = load_nations_state(state).await;
    let guild_id = nations
        .get("members")
        .and_then(|m| m.get(owner_key))
        .and_then(|m| m.get("nationId"))
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let Some(guild_id) = guild_id else {
        return;
    };
    let who = {
        let t = actor_name.trim();
        if t.is_empty() {
            "冒険者"
        } else {
            t
        }
    };
    for (id, name, title) in unlocked {
        let suffix: String = owner_key
            .chars()
            .rev()
            .take(8)
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        let _ = enqueue_union_discord_event(
            state,
            Some(&guild_id),
            "実績達成",
            &format!("{who} が実績「{name}」（称号: {title}）を達成しました"),
            Some(format!("ach-{id}-{suffix}-{}", now_ms())),
        )
        .await;
    }
}

/// 原本 recordUnionGoalProgress（ベストエフォート）。
pub async fn record_union_goal_progress(
    state: &AppState,
    owner_key: &str,
    actor_name: &str,
    kind: &str,
    delta: i64,
    now: i64,
) {
    if !enabled(state) || owner_key.is_empty() || delta <= 0 {
        return;
    }
    let nations = load_nations_state(state).await;
    let guild_id = nations
        .get("members")
        .and_then(|m| m.get(owner_key))
        .and_then(|m| m.get("nationId"))
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let Some(guild_id) = guild_id else {
        return;
    };
    let _guard = wb_user_lock(&format!("union-goals:{guild_id}")).await;
    let raw = kv_raw(state, NS_UNION_GOALS, &guild_id)
        .await
        .unwrap_or(Value::Null);
    let current = wb_shared::parse_union_goals_state(&raw, now);
    let (next, newly) = wb_shared::apply_union_goal_progress(&current, now, kind, delta);
    let _ = wb_kv_set_string(state, NS_UNION_GOALS, &guild_id, &next.to_string()).await;
    drop(_guard);
    if let Some((goal_id, goal_name)) = newly {
        let who = {
            let t = actor_name.trim();
            if t.is_empty() {
                "冒険者"
            } else {
                t
            }
        };
        let _ = enqueue_union_discord_event(
            state,
            Some(&guild_id),
            "ユニオン目標",
            &format!("{goal_name} を達成しました（達成者: {who}）"),
            Some(format!("goal-{guild_id}-{goal_id}-{now}")),
        )
        .await;
    }
}

/// 原本 dispatchProgressEffects（発火のみ・待たない）。
#[allow(clippy::too_many_arguments)]
pub fn dispatch_progress_effects(
    state: std::sync::Arc<AppState>,
    owner_key: String,
    actor_name: String,
    before: Value,
    after: Value,
    goal_kind: Option<&'static str>,
    goal_delta: i64,
    now: i64,
) {
    tokio::spawn(async move {
        notify_achievement_discord(&state, &owner_key, &actor_name, &before, &after).await;
        if let Some(kind) = goal_kind {
            if goal_delta > 0 {
                record_union_goal_progress(&state, &owner_key, &actor_name, kind, goal_delta, now)
                    .await;
            }
        }
    });
}

// ---------------------------------------------------------------- trade-online
pub async fn load_trade_session(state: &AppState, trade_id: &str) -> Option<Value> {
    if !enabled(state) || trade_id.is_empty() {
        return None;
    }
    let raw = kv_raw(state, wb_trade::WORLDBOX_TRADE_NAMESPACE, trade_id).await?;
    wb_trade::parse_trade_session(&raw)
}

pub async fn store_trade_session(state: &AppState, session: &Value) -> bool {
    if !enabled(state) {
        return false;
    }
    let id = session.get("id").and_then(|v| v.as_str()).unwrap_or("");
    wb_kv_set_string(
        state,
        wb_trade::WORLDBOX_TRADE_NAMESPACE,
        id,
        &wb_trade::serialize_trade_session(session),
    )
    .await
}

pub async fn set_active_trade_index(state: &AppState, owner_key: &str, trade_id: &str) -> bool {
    if !enabled(state) {
        return false;
    }
    kv_set_raw(
        state,
        wb_trade::WORLDBOX_TRADE_NAMESPACE,
        &format!("active:{owner_key}"),
        Value::String(trade_id.to_string()),
    )
    .await
}

pub async fn clear_active_trade_index(state: &AppState, owner_key: &str) {
    if !enabled(state) {
        return;
    }
    let _ = wb_kv_delete(
        state,
        wb_trade::WORLDBOX_TRADE_NAMESPACE,
        &format!("active:{owner_key}"),
    )
    .await;
}

/// 原本 loadActiveTradeFor（腐った索引は掃除する）。
pub async fn load_active_trade_for(state: &AppState, owner_key: &str) -> Option<Value> {
    if !enabled(state) {
        return None;
    }
    let raw = kv_raw(
        state,
        wb_trade::WORLDBOX_TRADE_NAMESPACE,
        &format!("active:{owner_key}"),
    )
    .await?;
    let id = match &raw {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    if id.is_empty() {
        return None;
    }
    let session = load_trade_session(state, &id).await;
    let valid = session.as_ref().is_some_and(|s| {
        let status = s.get("status").and_then(|v| v.as_str()).unwrap_or("");
        (status == "pending" || status == "open")
            && (s
                .get("a")
                .and_then(|p| p.get("ownerKey"))
                .and_then(|v| v.as_str())
                == Some(owner_key)
                || s.get("b")
                    .and_then(|p| p.get("ownerKey"))
                    .and_then(|v| v.as_str())
                    == Some(owner_key))
    });
    if !valid {
        clear_active_trade_index(state, owner_key).await;
        return None;
    }
    session
}

// ---------------------------------------------------------------- stalls-online
pub async fn load_stall(state: &AppState, x: i64, y: i64) -> Option<Value> {
    if !enabled(state) {
        return None;
    }
    let raw = kv_raw(
        state,
        wb_stalls::WORLDBOX_STALLS_NAMESPACE,
        &format!("{x},{y}"),
    )
    .await?;
    wb_stalls::parse_stall(&raw)
}

pub async fn store_stall(state: &AppState, x: i64, y: i64, stall: Option<&Value>) -> bool {
    if !enabled(state) {
        return false;
    }
    let key = format!("{x},{y}");
    match stall {
        None => wb_kv_delete(state, wb_stalls::WORLDBOX_STALLS_NAMESPACE, &key).await,
        Some(s) => {
            wb_kv_set_string(
                state,
                wb_stalls::WORLDBOX_STALLS_NAMESPACE,
                &key,
                &wb_stalls::serialize_stall(s),
            )
            .await
        }
    }
}

// ---------------------------------------------------------------- guild-shop-online
pub async fn load_guild_shop_state(state: &AppState) -> Value {
    if !enabled(state) {
        return wb_gshop::parse_guild_shop_state(&Value::Null);
    }
    let raw = kv_raw(state, wb_gshop::WORLDBOX_GUILD_SHOP_NAMESPACE, "state")
        .await
        .unwrap_or(Value::Null);
    wb_gshop::parse_guild_shop_state(&raw)
}

pub async fn store_guild_shop_state(state: &AppState, shop_state: &Value) -> bool {
    if !enabled(state) {
        return false;
    }
    wb_kv_set_string(
        state,
        wb_gshop::WORLDBOX_GUILD_SHOP_NAMESPACE,
        "state",
        &shop_state.to_string(),
    )
    .await
}

// ---------------------------------------------------------------- board-online
pub async fn load_board_posts(state: &AppState) -> Vec<Value> {
    if !enabled(state) {
        return Vec::new();
    }
    match kv_raw(state, wb_board::WORLDBOX_BOARD_NAMESPACE, "messages").await {
        Some(raw) => wb_board::parse_board_posts(&raw),
        None => Vec::new(),
    }
}

pub async fn store_board_posts(state: &AppState, posts: &[Value]) -> bool {
    if !enabled(state) {
        return false;
    }
    wb_kv_set_string(
        state,
        wb_board::WORLDBOX_BOARD_NAMESPACE,
        "messages",
        &Value::Array(posts.to_vec()).to_string(),
    )
    .await
}

// ---------------------------------------------------------------- requests-online
pub async fn load_requests_state(state: &AppState) -> Value {
    if !enabled(state) {
        return wb_board::empty_requests_state();
    }
    match kv_raw(state, wb_board::WORLDBOX_REQUESTS_NAMESPACE, "requests").await {
        Some(raw) => wb_board::parse_requests_state(&raw),
        None => wb_board::empty_requests_state(),
    }
}

pub async fn store_requests_state(state: &AppState, req_state: &Value) -> bool {
    if !enabled(state) {
        return false;
    }
    wb_kv_set_string(
        state,
        wb_board::WORLDBOX_REQUESTS_NAMESPACE,
        "requests",
        &wb_board::serialize_requests_state(req_state),
    )
    .await
}

// ---------------------------------------------------------------- fishing-online
pub async fn load_caught_at(state: &AppState, x: i64, y: i64) -> Option<i64> {
    if !enabled(state) {
        return None;
    }
    let raw = kv_raw(state, NS_FISHING, &format!("{x},{y}")).await?;
    let n = match &raw {
        Value::Number(num) => num.as_f64(),
        Value::String(s) => s.parse::<f64>().ok(),
        _ => None,
    };
    n.filter(|n| n.is_finite() && *n > 0.0).map(|n| n as i64)
}

pub async fn store_caught_at(state: &AppState, x: i64, y: i64, at: i64) -> bool {
    if !enabled(state) {
        return false;
    }
    kv_set_raw(
        state,
        NS_FISHING,
        &format!("{x},{y}"),
        Value::String(at.to_string()),
    )
    .await
}

pub async fn load_all_caught_at(state: &AppState) -> HashMap<String, i64> {
    if !enabled(state) {
        return HashMap::new();
    }
    let rows = wb_kv_list(state, NS_FISHING).await;
    crate::weblib::worldbox::g3::fishing::parse_object_states(&rows)
}

// ---------------------------------------------------------------- market-online
pub async fn load_market_snapshot(state: &AppState) -> Option<Value> {
    let raw = kv_raw(
        state,
        wb_market::WORLDBOX_MARKET_NAMESPACE,
        wb_market::MARKET_SNAPSHOT_KEY,
    )
    .await?;
    wb_market::parse_market_snapshot(&raw)
}

/// 保存できたら true（原本は例外を投げる。呼び出し側で捕捉する）。
pub async fn submit_market_op(state: &AppState, op: &Value) -> bool {
    let mut record = op.clone();
    if let Some(obj) = record.as_object_mut() {
        obj.insert("status".to_string(), json!("pending"));
    }
    let id = op.get("id").and_then(|v| v.as_str()).unwrap_or("");
    kv_set_raw(state, wb_market::WORLDBOX_MARKET_NAMESPACE, id, record).await
}

pub async fn load_market_op(state: &AppState, op_id: &str) -> Option<Value> {
    let raw = kv_raw(state, wb_market::WORLDBOX_MARKET_NAMESPACE, op_id).await?;
    wb_market::parse_market_op_record(&raw)
}

/// 原本 waitForMarketOp（10 秒 / 400ms 間隔）。
pub async fn wait_for_market_op(state: &AppState, op_id: &str) -> Option<Value> {
    let deadline = now_ms() + 10_000;
    let mut last: Option<Value>;
    loop {
        last = load_market_op(state, op_id).await;
        if let Some(op) = &last {
            let status = op.get("status").and_then(|v| v.as_str()).unwrap_or("");
            if status == "done" || status == "failed" {
                return last;
            }
        }
        if now_ms() >= deadline {
            return last;
        }
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
    }
}

// ---------------------------------------------------------------- economy-bridge-online
fn balance_of_row(row: &Value) -> Option<i64> {
    // 原本は Number(balance ?? 0) の JS 変換をして有限でなければ null。
    match row.get("balance") {
        None | Some(Value::Null) => Some(0),
        Some(Value::Number(n)) => {
            let f = n.as_f64()?;
            if f.is_finite() {
                Some(f.trunc() as i64)
            } else {
                None
            }
        }
        Some(Value::String(s)) => {
            let t = s.trim();
            if t.is_empty() {
                Some(0)
            } else {
                t.parse::<f64>().ok().map(|f| f.trunc() as i64)
            }
        }
        Some(Value::Bool(b)) => Some(if *b { 1 } else { 0 }),
        _ => None,
    }
}

/// 原本 readUserBalance（users テーブルへの select のみ）。
pub async fn read_user_balance(state: &AppState, discord_id: &str) -> Option<i64> {
    let client = wb_bot_api(state)?;
    let rows = client
        .table_select(
            "users",
            "balance",
            vec![BotApiFilter::eq("user_id", json!(discord_id))],
            1,
        )
        .await
        .ok()?;
    if rows.is_empty() {
        return Some(0);
    }
    balance_of_row(&rows[0])
}

/// 原本 loadAllEconomyOps。
pub async fn load_all_economy_ops(state: &AppState) -> Vec<Value> {
    if !enabled(state) {
        return Vec::new();
    }
    let rows = wb_kv_list(state, wb_bridge::WORLDBOX_ECONOMY_NAMESPACE).await;
    rows.iter()
        .filter_map(|(_, raw)| wb_bridge::parse_economy_op(raw))
        .collect()
}

/// 原本 loadMyEconomyOps。
pub async fn load_my_economy_ops(state: &AppState, user_key: &str) -> Vec<Value> {
    let all = load_all_economy_ops(state).await;
    wb_bridge::recent_economy_ops(&all, user_key, wb_bridge::ECONOMY_RECENT_OPS)
}

/// 原本 findEconomyOp。
pub async fn find_economy_op(state: &AppState, user_key: &str, op_id: &str) -> Option<Value> {
    if !enabled(state) {
        return None;
    }
    let raw = kv_raw(state, wb_bridge::WORLDBOX_ECONOMY_NAMESPACE, op_id).await?;
    let op = wb_bridge::parse_economy_op(&raw)?;
    if op.get("userKey").and_then(|v| v.as_str()) == Some(user_key) {
        Some(op)
    } else {
        None
    }
}

/// 原本 deleteEconomyOp。
pub async fn delete_economy_op(state: &AppState, op_id: &str) -> bool {
    if !enabled(state) {
        return false;
    }
    wb_kv_delete(state, wb_bridge::WORLDBOX_ECONOMY_NAMESPACE, op_id).await
}

/// 原本 deleteEconomyOpLedger。
pub async fn delete_economy_op_ledger(state: &AppState, op_id: &str) -> bool {
    if !enabled(state) {
        return false;
    }
    wb_kv_delete(state, NS_ECONOMY_APPLIED, op_id).await
}

/// 原本 waitForOpDone（既定 3000ms / 200ms）。
pub async fn wait_for_op_done(
    state: &AppState,
    user_key: &str,
    op_id: &str,
    timeout_ms: Option<i64>,
) -> Option<Value> {
    let timeout = timeout_ms.unwrap_or(3_000).max(0);
    let deadline = now_ms() + timeout;
    loop {
        let op = find_economy_op(state, user_key, op_id).await;
        match &op {
            None => return None,
            Some(op) => {
                if op.get("status").and_then(|v| v.as_str()) != Some("pending") {
                    return Some(op.clone());
                }
            }
        }
        let remaining = deadline - now_ms();
        if remaining <= 0 {
            return op;
        }
        tokio::time::sleep(std::time::Duration::from_millis(
            (200i64).min(remaining) as u64
        ))
        .await;
    }
}

async fn queue_economy_op(state: &AppState, op: &Value) -> bool {
    if !enabled(state) {
        return false;
    }
    let id = op.get("id").and_then(|v| v.as_str()).unwrap_or("");
    kv_set_raw(state, wb_bridge::WORLDBOX_ECONOMY_NAMESPACE, id, op.clone()).await
}

// ---- 適用台帳
fn parse_applied_ledger(raw: &Value) -> Option<Value> {
    let value: Value = match raw {
        Value::String(s) => serde_json::from_str(s).ok()?,
        other => other.clone(),
    };
    let record = value.as_object()?;
    let status = record.get("status").and_then(|v| v.as_str())?;
    if !["applying", "applied", "failed"].contains(&status) {
        return None;
    }
    let mut entry = Map::new();
    entry.insert("status".into(), json!(status));
    entry.insert(
        "at".into(),
        json!(record
            .get("at")
            .and_then(|v| v.as_f64())
            .filter(|n| n.is_finite())
            .unwrap_or(0.0) as i64),
    );
    if let Some(applied) = record.get("appliedAmount").and_then(|v| v.as_f64()) {
        if applied.fract() == 0.0 && applied >= 0.0 {
            entry.insert("appliedAmount".into(), json!(applied as i64));
        }
    }
    if let Some(b) = record.get("metricRecorded").and_then(|v| v.as_bool()) {
        entry.insert("metricRecorded".into(), json!(b));
    }
    if let Some(e) = record.get("error").and_then(|v| v.as_str()) {
        if !e.is_empty() {
            entry.insert("error".into(), json!(e));
        }
    }
    Some(Value::Object(entry))
}

async fn load_applied_ledger(state: &AppState, op_id: &str) -> Option<Value> {
    let raw = kv_raw(state, NS_ECONOMY_APPLIED, op_id).await?;
    parse_applied_ledger(&raw)
}

async fn save_applied_ledger(state: &AppState, op_id: &str, entry: Value) -> bool {
    kv_set_raw(state, NS_ECONOMY_APPLIED, op_id, entry).await
}

/// オプ記録を終端状態で書き直す（claim は落とす）。
async fn write_op_terminal(
    state: &AppState,
    op: &Value,
    status: &str,
    applied_amount: Option<i64>,
    error: Option<&str>,
) -> Value {
    let mut record = op.clone();
    if let Some(obj) = record.as_object_mut() {
        obj.insert("status".to_string(), json!(status));
        obj.insert("appliedAt".to_string(), json!(now_ms()));
        if let Some(amount) = applied_amount {
            obj.insert("appliedAmount".to_string(), json!(amount));
        }
        if let Some(error) = error {
            obj.insert("error".to_string(), json!(error));
        }
    }
    let id = op.get("id").and_then(|v| v.as_str()).unwrap_or("");
    let _ = kv_set_raw(
        state,
        wb_bridge::WORLDBOX_ECONOMY_NAMESPACE,
        id,
        record.clone(),
    )
    .await;
    record
}

// ---- 残高 CAS
enum ChangeBalance {
    /// 新残高（呼び出し側は成否だけを使う。値は原本の戻り値との対応のため保持）。
    #[allow(dead_code)]
    Ok(i64),
    Definite(&'static str), // "insufficient_funds" | "balance_update_failed"
    Ambiguous,
}

/// 原本 changeBalanceDirect。
async fn change_balance_direct(
    state: &AppState,
    discord_id: &str,
    delta: i64,
    require_funds: bool,
    create_with: Option<i64>,
) -> ChangeBalance {
    let Some(client) = wb_bot_api(state) else {
        return ChangeBalance::Ambiguous;
    };
    for _attempt in 0..5 {
        let rows = match client
            .table_select(
                "users",
                "balance",
                vec![BotApiFilter::eq("user_id", json!(discord_id))],
                1,
            )
            .await
        {
            Ok(rows) => rows,
            Err(_) => return ChangeBalance::Ambiguous,
        };
        if rows.is_empty() {
            if require_funds {
                return ChangeBalance::Definite("insufficient_funds");
            }
            let Some(create) = create_with else {
                return ChangeBalance::Definite("balance_update_failed");
            };
            let new_balance = create + delta;
            match client
                .table_insert(
                    "users",
                    json!({ "user_id": discord_id, "balance": new_balance, "debt": 0 }),
                )
                .await
            {
                Ok(()) => return ChangeBalance::Ok(new_balance),
                Err(_) => continue,
            }
        }
        let old_balance = match balance_of_row(&rows[0]) {
            Some(b) => b,
            None => return ChangeBalance::Definite("balance_update_failed"),
        };
        let new_balance = old_balance + delta;
        if require_funds && new_balance < 0 {
            return ChangeBalance::Definite("insufficient_funds");
        }
        match client
            .table_update(
                "users",
                json!({ "balance": new_balance }),
                vec![
                    BotApiFilter::eq("user_id", json!(discord_id)),
                    BotApiFilter::eq("balance", json!(old_balance)),
                ],
            )
            .await
        {
            Ok(updated) => {
                if !updated.is_empty() {
                    return ChangeBalance::Ok(new_balance);
                }
            }
            Err(_) => {
                // 応答が失われただけなら残高は既に新しい値になっている
                if read_user_balance(state, discord_id).await == Some(new_balance) {
                    return ChangeBalance::Ok(new_balance);
                }
                return ChangeBalance::Ambiguous;
            }
        }
    }
    ChangeBalance::Definite("balance_update_failed")
}

/// 取引履歴の記録（ベストエフォート）。
async fn record_history_direct(
    state: &AppState,
    sender_id: &str,
    receiver_id: &str,
    amount: i64,
    reason: &str,
) {
    if let Some(client) = wb_bot_api(state) {
        let _ = client
            .table_insert(
                "transaction_history",
                json!({
                    "sender_id": sender_id, "receiver_id": receiver_id,
                    "amount": amount, "reason": reason,
                }),
            )
            .await;
    }
}

// ---- 原資（economy_pool）
static POOL_PROBE: OnceLock<StdMutex<Option<(i64, bool)>>> = OnceLock::new();

async fn is_pool_db_available(state: &AppState) -> bool {
    {
        let cache = POOL_PROBE.get_or_init(|| StdMutex::new(None));
        if let Some((at, available)) = *cache.lock().unwrap() {
            if now_ms() - at < 60_000 {
                return available;
            }
        }
    }
    let available = match wb_bot_api(state) {
        Some(client) => client
            .table_select(
                "economy_pool_state",
                "pool",
                vec![BotApiFilter::eq("id", json!(1))],
                1,
            )
            .await
            .is_ok(),
        None => false,
    };
    let cache = POOL_PROBE.get_or_init(|| StdMutex::new(None));
    *cache.lock().unwrap() = Some((now_ms(), available));
    available
}

async fn read_bankroll_direct(state: &AppState) -> Option<i64> {
    let client = wb_bot_api(state)?;
    let rows = client
        .table_select(
            "economy_pool_state",
            "pool,treasury",
            vec![BotApiFilter::eq("id", json!(1))],
            1,
        )
        .await
        .ok()?;
    if rows.is_empty() {
        return Some(0);
    }
    let pool = rows[0].get("pool").and_then(|v| v.as_f64())?;
    let treasury = rows[0].get("treasury").and_then(|v| v.as_f64())?;
    if !pool.is_finite() || !treasury.is_finite() {
        return None;
    }
    Some(pool.trunc() as i64 + treasury.trunc() as i64)
}

struct PayHouseBreakdown {
    paid: i64,
    pool: i64,
    treasury: i64,
}

fn to_breakdown(raw: &Value) -> Option<PayHouseBreakdown> {
    let row = match raw {
        Value::Array(arr) => arr.first()?,
        other => other,
    };
    let record = row.as_object()?;
    let paid = record.get("paid").and_then(|v| v.as_f64())?;
    let pool = record.get("pool_part").and_then(|v| v.as_f64())?;
    let treasury = record.get("treasury_part").and_then(|v| v.as_f64())?;
    if !paid.is_finite() || !pool.is_finite() || !treasury.is_finite() {
        return None;
    }
    Some(PayHouseBreakdown {
        paid: paid.trunc() as i64,
        pool: pool.trunc() as i64,
        treasury: treasury.trunc() as i64,
    })
}

async fn pay_house_direct(state: &AppState, amount: i64) -> Result<PayHouseBreakdown, ()> {
    let client = wb_bot_api(state).ok_or(())?;
    let raw = client
        .rpc("economy_pool_pay_house", json!({ "p_amount": amount }))
        .await
        .map_err(|_| ())?;
    to_breakdown(&raw).ok_or(())
}

async fn refund_house_direct(state: &AppState, breakdown: &PayHouseBreakdown) {
    if let Some(client) = wb_bot_api(state) {
        let _ = client
            .rpc(
                "economy_pool_refund_house",
                json!({ "p_pool_part": breakdown.pool, "p_treasury_part": breakdown.treasury }),
            )
            .await;
    }
}

async fn add_loss_direct(state: &AppState, amount: i64) {
    if amount <= 0 {
        return;
    }
    if let Some(client) = wb_bot_api(state) {
        let _ = client
            .rpc("economy_pool_add_loss", json!({ "p_amount": amount }))
            .await;
    }
}

// ---- 計測
fn apply_metric_record(record: &Value, op: &Value, applied: i64, bankroll: Option<i64>) -> Value {
    let mut earn: Map<String, Value> = Map::new();
    let mut spend: Map<String, Value> = Map::new();
    let mut out_bankroll: Option<i64> = None;
    if let Some(source) = record.as_object() {
        if let Some(b) = source.get("bankroll").and_then(|v| v.as_f64()) {
            if b.is_finite() {
                out_bankroll = Some(b.trunc() as i64);
            }
        }
        for (key, target) in [("earn", &mut earn), ("spend", &mut spend)] {
            if let Some(part) = source.get(key).and_then(|v| v.as_object()) {
                for (name, value) in part {
                    if let Some(n) = value.as_f64().filter(|n| n.is_finite()) {
                        target.insert(name.clone(), json!(n.trunc() as i64));
                    }
                }
            }
        }
    }
    let kind = op.get("kind").and_then(|v| v.as_str()).unwrap_or("");
    let reason = op.get("reason").and_then(|v| v.as_str()).unwrap_or("");
    let bump = |map: &mut Map<String, Value>, key: &str, by: i64| {
        let cur = map.get(key).and_then(|v| v.as_i64()).unwrap_or(0);
        map.insert(key.to_string(), json!(cur + by));
    };
    match kind {
        "earn" => bump(&mut earn, reason, applied),
        "spend" => bump(&mut spend, reason, applied),
        "gamble" => {
            let amount = op.get("amount").and_then(|v| v.as_i64()).unwrap_or(0);
            bump(&mut spend, "casino_bet", amount);
            bump(&mut earn, "casino_payout", applied);
        }
        _ => {}
    }
    if let Some(b) = bankroll {
        out_bankroll = Some(b);
    }
    json!({
        "earn": earn, "spend": spend,
        "bankroll": out_bankroll.map(Value::from).unwrap_or(Value::Null),
    })
}

async fn record_metric_direct(state: &AppState, op: &Value, applied: i64) -> bool {
    let date = crate::db::bot_api::iso_from_unix_ms(now_ms())[..10].to_string();
    let current = kv_raw(state, NS_ECONOMY_METRICS, &date)
        .await
        .unwrap_or(Value::Null);
    let bankroll = read_bankroll_direct(state).await;
    let next = apply_metric_record(&current, op, applied, bankroll);
    kv_set_raw(state, NS_ECONOMY_METRICS, &date, next).await
}

// ---- 直接適用
enum DirectError {
    Failure(&'static str),
    Ambiguous,
}

fn op_str<'a>(op: &'a Value, key: &str) -> &'a str {
    op.get(key).and_then(|v| v.as_str()).unwrap_or("")
}

fn op_i64(op: &Value, key: &str) -> i64 {
    op.get(key).and_then(|v| v.as_i64()).unwrap_or(0)
}

async fn apply_earn_direct(state: &AppState, op: &Value) -> Result<i64, DirectError> {
    let breakdown = pay_house_direct(state, op_i64(op, "amount"))
        .await
        .map_err(|_| DirectError::Ambiguous)?;
    let paid = breakdown.paid;
    if paid <= 0 {
        return Ok(0);
    }
    match change_balance_direct(
        state,
        op_str(op, "discordId"),
        paid,
        false,
        Some(NEW_USER_BALANCE),
    )
    .await
    {
        ChangeBalance::Ok(_) => {
            record_history_direct(
                state,
                WORLDBOX_HISTORY_ID,
                op_str(op, "discordId"),
                paid,
                op_str(op, "reason"),
            )
            .await;
            Ok(paid)
        }
        ChangeBalance::Definite(_) => {
            refund_house_direct(state, &breakdown).await;
            Err(DirectError::Failure("credit_failed"))
        }
        ChangeBalance::Ambiguous => {
            refund_house_direct(state, &breakdown).await;
            Err(DirectError::Ambiguous)
        }
    }
}

async fn apply_gamble_direct(state: &AppState, op: &Value) -> Result<i64, DirectError> {
    let Some(payout) = op.get("payout").and_then(|v| v.as_i64()) else {
        return Err(DirectError::Failure("invalid_op"));
    };
    let user = op_str(op, "discordId");
    let bet = op_i64(op, "amount");
    let prepaid = op.get("prepaid").and_then(|v| v.as_bool()) == Some(true);
    let profit = (payout - bet).max(0);
    let mut breakdown: Option<PayHouseBreakdown> = None;
    let mut house_paid = 0i64;
    if profit > 0 {
        let b = pay_house_direct(state, profit)
            .await
            .map_err(|_| DirectError::Ambiguous)?;
        house_paid = b.paid;
        breakdown = Some(b);
    }
    if !prepaid {
        match change_balance_direct(state, user, -bet, true, None).await {
            ChangeBalance::Ok(_) => {
                record_history_direct(state, user, WORLDBOX_HISTORY_ID, bet, op_str(op, "reason"))
                    .await;
            }
            ChangeBalance::Definite(code) => {
                if let Some(b) = &breakdown {
                    refund_house_direct(state, b).await;
                }
                return Err(DirectError::Failure(code));
            }
            ChangeBalance::Ambiguous => {
                if let Some(b) = &breakdown {
                    refund_house_direct(state, b).await;
                }
                return Err(DirectError::Ambiguous);
            }
        }
    }
    if payout <= 0 {
        add_loss_direct(state, bet).await;
        return Ok(0);
    }
    if prepaid && payout < bet {
        add_loss_direct(state, bet - payout).await;
    }
    let credit_amount = payout.min(bet) + house_paid;
    match change_balance_direct(state, user, credit_amount, false, Some(NEW_USER_BALANCE)).await {
        ChangeBalance::Ok(_) => {
            record_history_direct(
                state,
                WORLDBOX_HISTORY_ID,
                user,
                credit_amount,
                op_str(op, "reason"),
            )
            .await;
            Ok(credit_amount)
        }
        _ => {
            if let Some(b) = &breakdown {
                refund_house_direct(state, b).await;
            }
            if !prepaid {
                let _ = change_balance_direct(state, user, bet, false, None).await;
            }
            Err(DirectError::Failure("credit_failed"))
        }
    }
}

async fn apply_spend_direct(state: &AppState, op: &Value) -> Result<i64, DirectError> {
    match change_balance_direct(
        state,
        op_str(op, "discordId"),
        -op_i64(op, "amount"),
        true,
        None,
    )
    .await
    {
        ChangeBalance::Ok(_) => {
            record_history_direct(
                state,
                op_str(op, "discordId"),
                WORLDBOX_HISTORY_ID,
                op_i64(op, "amount"),
                op_str(op, "reason"),
            )
            .await;
            Ok(op_i64(op, "amount"))
        }
        ChangeBalance::Definite(code) => Err(DirectError::Failure(code)),
        ChangeBalance::Ambiguous => Err(DirectError::Ambiguous),
    }
}

async fn apply_transfer_direct(state: &AppState, op: &Value) -> Result<i64, DirectError> {
    let to = op.get("toDiscordId").and_then(|v| v.as_str());
    let Some(to) = to else {
        return Err(DirectError::Failure("invalid_op"));
    };
    let Some(client) = wb_bot_api(state) else {
        return Err(DirectError::Ambiguous);
    };
    match client
        .rpc(
            "transfer_coins",
            json!({
                "p_sender_id": op_str(op, "discordId"),
                "p_receiver_id": to,
                "p_amount": op_i64(op, "amount"),
                "p_new_user_balance": NEW_USER_BALANCE,
            }),
        )
        .await
    {
        Ok(_) => {
            record_history_direct(
                state,
                op_str(op, "discordId"),
                to,
                op_i64(op, "amount"),
                op_str(op, "reason"),
            )
            .await;
            Ok(op_i64(op, "amount"))
        }
        Err(e) => {
            if e.status == 400 {
                Err(DirectError::Failure("insufficient_funds"))
            } else {
                Err(DirectError::Ambiguous)
            }
        }
    }
}

async fn apply_steal_direct(state: &AppState, op: &Value) -> Result<i64, DirectError> {
    let Some(victim) = op.get("fromDiscordId").and_then(|v| v.as_str()) else {
        return Err(DirectError::Failure("invalid_op"));
    };
    let victim = victim.to_string();
    let actor = op_str(op, "discordId").to_string();
    let mut applied = 0i64;
    let mut debited = false;
    for _attempt in 0..2 {
        if debited {
            break;
        }
        let balance = read_user_balance(state, &victim)
            .await
            .ok_or(DirectError::Failure("balance_unavailable"))?;
        applied = op_i64(op, "amount").min(balance).max(0);
        if applied <= 0 {
            return Ok(0);
        }
        match change_balance_direct(state, &victim, -applied, true, None).await {
            ChangeBalance::Ok(_) => {
                debited = true;
            }
            ChangeBalance::Definite("balance_update_failed") => {
                return Err(DirectError::Failure("transfer_failed"));
            }
            ChangeBalance::Definite(_) => {
                // insufficient_funds: 読み直して1回だけ再試行
            }
            ChangeBalance::Ambiguous => return Err(DirectError::Ambiguous),
        }
    }
    if !debited {
        return Ok(0);
    }
    match change_balance_direct(state, &actor, applied, false, Some(NEW_USER_BALANCE)).await {
        ChangeBalance::Ok(_) => {
            record_history_direct(state, &victim, &actor, applied, op_str(op, "reason")).await;
            Ok(applied)
        }
        _ => {
            let _ = change_balance_direct(state, &victim, applied, false, None).await;
            Err(DirectError::Failure("transfer_failed"))
        }
    }
}

async fn is_direct_kind(state: &AppState, op: &Value) -> bool {
    match op_str(op, "kind") {
        "spend" | "transfer" | "steal" => true,
        "earn" | "gamble" => is_pool_db_available(state).await,
        _ => false,
    }
}

async fn apply_direct_by_kind(state: &AppState, op: &Value) -> Result<i64, DirectError> {
    match op_str(op, "kind") {
        "spend" => apply_spend_direct(state, op).await,
        "transfer" => apply_transfer_direct(state, op).await,
        "steal" => apply_steal_direct(state, op).await,
        "earn" => apply_earn_direct(state, op).await,
        "gamble" => apply_gamble_direct(state, op).await,
        _ => Err(DirectError::Failure("invalid_op")),
    }
}

/// submitEconomyOp の結果。
pub enum SubmitResult {
    Done(Value),
    Failed(Value),
    Pending(Value),
    Unavailable,
}

/// 原本 submitEconomyOp（直接適用が正、キューはフォールバック）。
pub async fn submit_economy_op(state: &AppState, op: &Value) -> SubmitResult {
    if !enabled(state) {
        return SubmitResult::Unavailable;
    }
    let op_id = op_str(op, "id").to_string();
    // 既存のオプ記録
    let existing_raw = kv_raw(state, wb_bridge::WORLDBOX_ECONOMY_NAMESPACE, &op_id).await;
    if let Some(raw) = &existing_raw {
        if let Some(existing) = wb_bridge::parse_economy_op(raw) {
            return match existing.get("status").and_then(|v| v.as_str()) {
                Some("done") => SubmitResult::Done(existing),
                Some("failed") => SubmitResult::Failed(existing),
                _ => SubmitResult::Pending(existing),
            };
        }
    }
    // 適用台帳
    let ledger = load_applied_ledger(state, &op_id).await;
    if let Some(ledger) = &ledger {
        match ledger.get("status").and_then(|v| v.as_str()) {
            Some("applied") => {
                let applied = ledger
                    .get("appliedAmount")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);
                let record = write_op_terminal(state, op, "done", Some(applied), None).await;
                return SubmitResult::Done(record);
            }
            Some("failed") => {
                let error = ledger
                    .get("error")
                    .and_then(|v| v.as_str())
                    .unwrap_or("apply_failed");
                let record = write_op_terminal(state, op, "failed", None, Some(error)).await;
                return SubmitResult::Failed(record);
            }
            Some("applying") => {
                if queue_economy_op(state, op).await {
                    return SubmitResult::Pending(op.clone());
                }
                return SubmitResult::Unavailable;
            }
            _ => {}
        }
    }
    // 対象外の種別は従来のキューへ
    if !is_direct_kind(state, op).await {
        if queue_economy_op(state, op).await {
            return SubmitResult::Pending(op.clone());
        }
        return SubmitResult::Unavailable;
    }
    // claim
    let token = random_uuid();
    let mut claimed = op.clone();
    if let Some(obj) = claimed.as_object_mut() {
        obj.insert(
            "claim".to_string(),
            json!({ "token": token, "at": now_ms() }),
        );
    }
    let claim_ok = kv_set_raw(
        state,
        wb_bridge::WORLDBOX_ECONOMY_NAMESPACE,
        &op_id,
        claimed,
    )
    .await;
    if claim_ok {
        let current = kv_raw(state, wb_bridge::WORLDBOX_ECONOMY_NAMESPACE, &op_id).await;
        let current_token = current
            .as_ref()
            .and_then(|c| c.get("claim"))
            .and_then(|c| c.get("token"))
            .and_then(|t| t.as_str())
            .map(str::to_string);
        if current_token.as_deref() != Some(token.as_str()) {
            if let Some(current_op) = current.as_ref().and_then(wb_bridge::parse_economy_op) {
                return SubmitResult::Pending(current_op);
            }
            return SubmitResult::Unavailable;
        }
    } else {
        if queue_economy_op(state, op).await {
            return SubmitResult::Pending(op.clone());
        }
        return SubmitResult::Unavailable;
    }
    // 台帳へ applying
    if !save_applied_ledger(
        state,
        &op_id,
        json!({ "status": "applying", "at": now_ms() }),
    )
    .await
    {
        if queue_economy_op(state, op).await {
            return SubmitResult::Pending(op.clone());
        }
        return SubmitResult::Unavailable;
    }
    match apply_direct_by_kind(state, op).await {
        Ok(applied) => {
            let metric_recorded = record_metric_direct(state, op, applied).await;
            let _ = save_applied_ledger(
                state,
                &op_id,
                json!({
                    "status": "applied", "appliedAmount": applied,
                    "metricRecorded": metric_recorded, "at": now_ms(),
                }),
            )
            .await;
            let record = write_op_terminal(state, op, "done", Some(applied), None).await;
            SubmitResult::Done(record)
        }
        Err(DirectError::Failure(code)) => {
            let _ = save_applied_ledger(
                state,
                &op_id,
                json!({ "status": "failed", "error": code, "at": now_ms() }),
            )
            .await;
            let record = write_op_terminal(state, op, "failed", None, Some(code)).await;
            SubmitResult::Failed(record)
        }
        Err(DirectError::Ambiguous) => {
            // 成否曖昧: 台帳は applying のまま、オプは failed(apply_failed)
            let record = write_op_terminal(state, op, "failed", None, Some("apply_failed")).await;
            SubmitResult::Failed(record)
        }
    }
}

/// 原本 enqueueEconomyOp。
pub async fn enqueue_economy_op(state: &AppState, op: &Value) -> bool {
    !matches!(
        submit_economy_op(state, op).await,
        SubmitResult::Unavailable
    )
}

/// 原本 enqueueEconomyOpOnce（冪等登録）。
pub async fn enqueue_economy_op_once(state: &AppState, op: &Value) -> bool {
    enqueue_economy_op(state, op).await
}
