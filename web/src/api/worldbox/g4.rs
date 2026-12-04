//! WORLD BOX API グループ g4: 国家・対戦・ゲーム系ルート。
//!
//! 担当ルート（原本 web/app/api/worldbox/<name>/route.ts）:
//! nations / nation-settings / union-settings / union-goals / roles /
//! party / war / pvp / arena / tournament / casino / casino-tournament /
//! racing / mobs / vitals の15本。
//!
//! 純粋ロジックは weblib::worldbox::g4、KV アクセスは mod.rs の wb_kv_*
//! 補助経由で、名前空間・キー・値形式は原本 *-online.ts どおり:
//! - worldbox_nations: "nations"（{v:2, nations} 包み）/ "members"
//! - worldbox_nation_settings: キー = guildId
//! - worldbox_union_goals: キー = guildId
//! - worldbox_union_settings: キー = guildId（chat-online.ts）
//! - worldbox_discord_directory: キー = guildId
//! - worldbox_auth: キー = ownerKey（ギルド一覧キャッシュ、guilds.ts）
//! - worldbox_profiles: キー = ownerKey
//! - worldbox_party: partyId / "member:<key>" / "invite:<key>"
//! - worldbox_wars: "state"
//! - worldbox_pvp: "queue" / "duel:<id>" / "byuser:<key>"
//! - worldbox_arena: "session:<key>"
//! - worldbox_tournament / worldbox_casino_tournament: "current"
//! - worldbox_casino: "session:<key>" / "state:<key>"
//! - worldbox_racing: "mybets:<key>" / "bets:<postMs>" / "odds:<postMs>"
//! - worldbox_mobs: キー = mobKey
//! - worldbox_deaths: キー = ownerKey（roles-online.ts）
//! - worldbox_economy: キー = オプ ID（economy-bridge.ts、値はオプ JSON）
//!
//! 既知の差分は末尾の報告参照: Discord ギルド一覧の実取得（Bot API の
//! web_sessions + Discord API）は共通基盤側の責務のため、ここでは
//! worldbox_auth のキャッシュを読むだけにし、キャッシュが無ければ
//! guildsScopeRequired / guilds_scope_required として返す。経済オプは
//! 原本の直接適用（台帳・claim 手順）ではなく pending オプとして
//! worldbox_economy へ積み、waitForOpDone 相当のポーリング（3秒）で
//! 終端を待つ（ワーカーが適用する前提は原本と同じ）。

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use serde_json::{json, Map, Value};
use std::collections::HashMap;

use crate::api::worldbox::{
    wb_bot_api, wb_error, wb_kv_delete, wb_kv_get_json, wb_kv_get_string, wb_kv_list,
    wb_kv_set_json, wb_kv_set_string, wb_ok, wb_owner_key, wb_parse_body, wb_same_origin,
    wb_session, wb_user_lock,
};
use crate::db::bot_api::{unix_ms_now, BotApiFilter};
use crate::weblib::worldbox::g4 as lib;
use crate::AppState;

pub const NS_NATIONS: &str = "worldbox_nations";
pub const NS_NATION_SETTINGS: &str = "worldbox_nation_settings";
pub const NS_UNION_GOALS: &str = "worldbox_union_goals";
pub const NS_UNION_SETTINGS: &str = "worldbox_union_settings";
pub const NS_DIRECTORY: &str = "worldbox_discord_directory";
pub const NS_AUTH: &str = "worldbox_auth";
pub const NS_PROFILES: &str = "worldbox_profiles";
pub const NS_PRESENCE: &str = "worldbox_presence";
pub const NS_PARTY: &str = "worldbox_party";
pub const NS_WARS: &str = "worldbox_wars";
pub const NS_PVP: &str = "worldbox_pvp";
pub const NS_ARENA: &str = "worldbox_arena";
pub const NS_TOURNAMENT: &str = "worldbox_tournament";
pub const NS_CASINO: &str = "worldbox_casino";
pub const NS_CASINO_TOURNAMENT: &str = "worldbox_casino_tournament";
pub const NS_RACING: &str = "worldbox_racing";
pub const NS_MOBS: &str = "worldbox_mobs";
pub const NS_DEATHS: &str = "worldbox_deaths";
pub const NS_ECONOMY: &str = "worldbox_economy";
pub const NS_INSTANCES: &str = "worldbox_instances";

fn now_ms() -> i64 {
    unix_ms_now()
}

fn enabled(state: &AppState) -> bool {
    wb_bot_api(state).is_some()
}

fn err(status: u16, message: &str) -> Response {
    wb_error(StatusCode::from_u16(status).unwrap(), message)
}

// ------------------------------------------------------------ 状態の読み書き

async fn load_nations(state: &AppState) -> lib::NationsState {
    let nations = wb_kv_get_json(state, NS_NATIONS, "nations").await;
    let members = wb_kv_get_json(state, NS_NATIONS, "members").await;
    lib::parse_nations_state(nations.as_ref(), members.as_ref())
}

async fn store_nations(state: &AppState, s: &lib::NationsState) -> bool {
    let nations = json!({ "v": lib::NATIONS_STATE_VERSION, "nations": s.nations });
    let members = Value::Object(s.members.clone());
    wb_kv_set_json(state, NS_NATIONS, "nations", &nations).await
        && wb_kv_set_json(state, NS_NATIONS, "members", &members).await
}

async fn load_settings(state: &AppState, guild_id: &str) -> Value {
    let raw = wb_kv_get_json(state, NS_NATION_SETTINGS, guild_id).await;
    lib::parse_nation_settings(raw.as_ref())
}

async fn load_settings_map(state: &AppState) -> Map<String, Value> {
    let mut out = Map::new();
    for (guild_id, raw) in wb_kv_list(state, NS_NATION_SETTINGS).await {
        out.insert(guild_id, lib::parse_nation_settings(Some(&raw)));
    }
    out
}

async fn store_settings(state: &AppState, guild_id: &str, settings: &Value) -> bool {
    wb_kv_set_json(state, NS_NATION_SETTINGS, guild_id, settings).await
}

/// 原本 updateNationSettings（国単位ロックで read-modify-write）。
/// f が None を返したら保存せず現在値を返す。保存失敗は None。
async fn update_settings<F: FnOnce(&Value) -> Option<Value>>(
    state: &AppState,
    guild_id: &str,
    f: F,
) -> Option<Value> {
    let _guard = wb_user_lock(&format!("nation-settings:{guild_id}")).await;
    let current = load_settings(state, guild_id).await;
    let Some(next) = f(&current) else {
        return Some(current);
    };
    if store_settings(state, guild_id, &next).await {
        Some(next)
    } else {
        None
    }
}

fn default_profile() -> Value {
    json!({
        "coins": 100, "hunger": 100, "hp": 100, "status": [], "vitalAt": 0,
        "respawn": null, "restPoint": null, "lastDamageAt": 0, "deaths": 0,
        "items": {}, "hotbar": [null, null, null, null, null],
        "storage": [null, null, null, null, null, null, null, null, null, null],
        "stealActorAt": 0, "stealTargetAt": 0,
        "role": "free", "rolePicked": false, "mastery": {}, "skillAt": {},
        "tauntUntil": 0, "reviveMark": null, "tentTier": 0, "enhance": {},
        "toolHp": {}, "spawnProtectedUntil": 0, "pendingTeleport": null,
    })
}

/// 原本 loadProfile（無い場合は新規既定値＋スポーン保護5分を保存）。
async fn load_profile(state: &AppState, owner_key: &str) -> Value {
    match wb_kv_get_json(state, NS_PROFILES, owner_key).await {
        Some(v) if v.is_object() => {
            let mut profile = v;
            // 旧データ互換: role が free でないのに rolePicked が無ければ true 扱い
            if profile.get("rolePicked").is_none()
                && profile["role"].as_str().unwrap_or("free") != "free"
            {
                profile["rolePicked"] = json!(true);
            }
            profile
        }
        _ => {
            let mut fresh = default_profile();
            fresh["spawnProtectedUntil"] = json!(now_ms() + 5 * 60 * 1000);
            let _ = wb_kv_set_json(state, NS_PROFILES, owner_key, &fresh).await;
            fresh
        }
    }
}

async fn store_profile(state: &AppState, owner_key: &str, profile: &Value) -> bool {
    wb_kv_set_json(state, NS_PROFILES, owner_key, profile).await
}

// ------------------------------------------------------------ プレゼンス / ステーション

/// 自分の新鮮なプレゼンス（原本 loadMyPresence、鮮度 10 秒）。
async fn my_presence(state: &AppState, owner_key: &str) -> Option<Value> {
    let raw = wb_kv_get_json(state, NS_PRESENCE, owner_key).await?;
    let ts = raw["ts"].as_i64()?;
    let now = now_ms();
    if ts > now + 5_000 || now - ts > 10_000 {
        return None;
    }
    Some(raw)
}

/// 室内ステーション判定（原本 station-online.ts の loadMyLobbyStation）。
/// ロビー配置（lobby.ts）のうち担当ルートが使う guild / arena / casino /
/// race のオブジェクト近傍だけを再現する近似実装（詳細は報告参照）。
async fn my_station(state: &AppState, owner_key: &str) -> Option<&'static str> {
    let presence = my_presence(state, owner_key).await?;
    if presence["space"].as_str() != Some("lobby") {
        return None;
    }
    let tx = presence["x"].as_f64()?.floor() as i64;
    let ty = presence["y"].as_f64()?.floor() as i64;
    // stationMatchTier: tier1（上下左右隣接）優先、tier2（斜め含む）は後勝ちしない
    let near = |ox: i64, oy: i64, w: i64, h: i64| -> i32 {
        let in_x = tx >= ox && tx < ox + w;
        let in_y = ty >= oy && ty < oy + h;
        if (in_x && (ty == oy - 1 || ty == oy + h)) || (in_y && (tx == ox - 1 || tx == ox + w)) {
            return 1;
        }
        if tx >= ox - 1 && tx <= ox + w && ty >= oy - 1 && ty <= oy + h {
            return 2;
        }
        0
    };
    // (station, x, y, w, h) — lobby.ts の配置
    let objects: &[(&str, i64, i64, i64, i64)] = &[
        ("guild", 24, 15, 1, 1),
        ("guild", 25, 15, 1, 1),
        ("arena", 29, 13, 1, 1),
        ("casino", 39, 19, 1, 1),
        ("casino", 41, 19, 1, 1),
        ("casino", 43, 19, 1, 1),
        ("casino", 46, 19, 1, 1),
        ("casino", 48, 19, 1, 1),
        ("casino", 50, 19, 1, 1),
        ("casino", 40, 24, 1, 1),
        ("casino", 44, 24, 1, 1),
        ("casino", 48, 24, 1, 1),
        ("casino", 40, 29, 1, 1),
        ("casino", 43, 29, 1, 1),
        ("casino", 46, 29, 1, 1),
        ("casino", 50, 29, 1, 1),
        ("race", 72, 25, 6, 1),
        ("race", 72, 21, 4, 1),
        ("race", 61, 21, 1, 1),
    ];
    let mut diagonal: Option<&'static str> = None;
    for (station, x, y, w, h) in objects {
        match near(*x, *y, *w, *h) {
            1 => return Some(station),
            2 if diagonal.is_none() => diagonal = Some(station),
            _ => {}
        }
    }
    // 闘技場の柵（半円アプス、中心付近の弧）とベンチ
    if ty <= 9 {
        for (bx, by) in [(20, 6), (21, 5), (35, 6), (34, 5), (24, 2), (32, 2)] {
            if near(bx, by, 1, 1) > 0 {
                return Some("arena");
            }
        }
    }
    diagonal
}

// ------------------------------------------------------------ 経済オプ

/// 原本 readUserBalance（users テーブル、行が無ければ 0、失敗は None）。
async fn read_user_balance(state: &AppState, discord_id: &str) -> Option<i64> {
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
    let balance = rows[0]["balance"].as_f64()?;
    Some(balance.trunc() as i64)
}

fn make_op_id() -> String {
    // crypto.randomUUID() 相当の ID（形式検証は [A-Za-z0-9-]{8,64}）
    let now = now_ms();
    let mut h = lib::presence_id_for(&format!("op:{now}:{}", std::process::id()));
    h.push_str(&lib::presence_id_for(&format!("op2:{now}")));
    format!(
        "{}-{}-{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[0..12]
    )
}

fn build_op(
    kind: &str,
    user_key: &str,
    discord_id: &str,
    amount: i64,
    reason: &str,
    id: Option<String>,
) -> Option<Value> {
    if !(1..=1_000_000).contains(&amount) {
        return None;
    }
    if discord_id.is_empty() || !discord_id.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let reason = reason.trim();
    if reason.is_empty() || reason.chars().count() > 40 {
        return None;
    }
    // earn の理由ホワイトリスト（原本 economy-bridge.ts）
    const EARN_REASONS: &[&str] = &[
        "harvest",
        "guild_shop_sale",
        "arena_prize",
        "arena_pvp_prize",
        "arena_pvp_fee_refund",
        "arena_tournament_prize",
        "arena_tournament_refund",
        "casino_tournament_prize",
        "casino_tournament_refund",
        "shop_sale",
        "guild_request_reward",
        "guild_request_refund",
        "ruins_complete",
        "dungeon_clear",
        "nation_treasury_withdraw",
        "token_sell",
    ];
    if kind == "earn" && !EARN_REASONS.contains(&reason) {
        return None;
    }
    Some(json!({
        "id": id.unwrap_or_else(make_op_id),
        "kind": kind, "userKey": user_key, "discordId": discord_id,
        "amount": amount, "reason": reason, "status": "pending",
        "createdAt": now_ms(),
    }))
}

/// pending オプとして worldbox_economy へ積む（原本 submitEconomyOp の
/// キュー経路。直接適用の台帳手順は Bot ワーカー側が担う）。
async fn submit_op(state: &AppState, op: &Value) -> bool {
    let Some(client) = wb_bot_api(state) else {
        return false;
    };
    client
        .kv_set(NS_ECONOMY, op["id"].as_str().unwrap_or(""), op.clone())
        .await
        .is_ok()
}

async fn find_op(state: &AppState, user_key: &str, op_id: &str) -> Option<Value> {
    let raw = wb_kv_get_json(state, NS_ECONOMY, op_id).await?;
    if raw["userKey"].as_str() == Some(user_key) {
        Some(raw)
    } else {
        None
    }
}

/// 原本 waitForOpDone（3秒 / 200ms 間隔）。
async fn wait_for_op_done(state: &AppState, user_key: &str, op_id: &str) -> Option<Value> {
    let deadline = now_ms() + 3_000;
    loop {
        let op = find_op(state, user_key, op_id).await;
        match &op {
            None => return None,
            Some(o) if o["status"].as_str() != Some("pending") => return op,
            _ => {}
        }
        if now_ms() >= deadline {
            return op;
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
}

async fn my_ops(state: &AppState, user_key: &str) -> Vec<Value> {
    let mut ops: Vec<Value> = wb_kv_list(state, NS_ECONOMY)
        .await
        .into_iter()
        .map(|(_, v)| v)
        .filter(|v| v["userKey"].as_str() == Some(user_key))
        .collect();
    ops.sort_by(|a, b| {
        b["createdAt"]
            .as_i64()
            .unwrap_or(0)
            .cmp(&a["createdAt"].as_i64().unwrap_or(0))
    });
    ops.truncate(20);
    ops
}

fn pending_spend_total(ops: &[Value]) -> i64 {
    ops.iter()
        .filter(|op| {
            op["status"].as_str() == Some("pending") && op["kind"].as_str() == Some("spend")
        })
        .map(|op| op["amount"].as_i64().unwrap_or(0))
        .sum()
}

/// 入国料・出金料の徴収（原本 chargeNationFee）。
/// 戻り値 Err((error, status))。
async fn charge_fee(
    state: &AppState,
    owner_key: &str,
    discord_id: Option<&str>,
    amount: i64,
    reason: &str,
) -> Result<(), (String, u16)> {
    if amount <= 0 {
        return Ok(());
    }
    let Some(discord_id) = discord_id.filter(|_| enabled(state)) else {
        return Err(("economy_unavailable".into(), 503));
    };
    let Some(balance) = read_user_balance(state, discord_id).await else {
        return Err(("economy_unavailable".into(), 503));
    };
    if balance < amount {
        return Err(("insufficient_coins".into(), 409));
    }
    let Some(op) = build_op("spend", owner_key, discord_id, amount, reason, None) else {
        return Err(("fee_failed".into(), 409));
    };
    if !submit_op(state, &op).await {
        return Err(("economy_unavailable".into(), 503));
    }
    let op_id = op["id"].as_str().unwrap_or("").to_string();
    match wait_for_op_done(state, owner_key, &op_id).await {
        Some(done) if done["status"].as_str() == Some("done") => Ok(()),
        Some(done) if done["status"].as_str() == Some("failed") => Err(("fee_failed".into(), 409)),
        _ => Err(("fee_pending".into(), 409)),
    }
}

// ------------------------------------------------------------ ギルド一覧（キャッシュ）

/// 原本 getUserGuilds のキャッシュ経路。キャッシュが無ければ None
/// （= guilds_scope_required。Discord 実取得は共通基盤側の責務）。
async fn cached_guilds(state: &AppState, owner_key: &str) -> Option<Vec<Value>> {
    let raw = wb_kv_get_json(state, NS_AUTH, owner_key).await;
    lib::parse_guild_cache(raw.as_ref(), now_ms())
}

// ------------------------------------------------------------ nations
// 原本: web/app/api/worldbox/nations/route.ts

async fn nations_get(state: Arc<AppState>, headers: HeaderMap) -> Response {
    if !enabled(&state) {
        return err(503, "nations_unavailable");
    }
    let session = wb_session(&state, &headers);
    let self_key = session.as_ref().map(wb_owner_key);
    let nations_state = load_nations(&state).await;

    let mut my_guilds: Vec<Value> = Vec::new();
    let mut guilds_scope_required = false;
    if let (Some(session), Some(self_key)) = (&session, &self_key) {
        match cached_guilds(&state, self_key).await {
            Some(guilds) => {
                my_guilds = lib::annotate_my_guilds(&guilds, &nations_state);
                // 役職は Discord 権限が正: 所属中なら読み直して保存も直す
                if let Some(mine) = nations_state.members.get(self_key) {
                    let nation_id = mine["nationId"].as_str().unwrap_or("").to_string();
                    if let Some(guild) =
                        guilds.iter().find(|g| g["id"].as_str() == Some(&nation_id))
                    {
                        let role = lib::role_in_guild(
                            guild["owner"].as_bool().unwrap_or(false),
                            guild["permissions"].as_str().unwrap_or("0"),
                        );
                        if mine["role"].as_str() != Some(role) {
                            let mut next = nations_state.clone();
                            next.members.insert(
                                self_key.clone(),
                                json!({ "nationId": nation_id, "role": role }),
                            );
                            let _ = store_nations(&state, &next).await;
                            my_guilds = lib::annotate_my_guilds(&guilds, &next);
                            return nations_get_finish(
                                &state,
                                next,
                                Some(self_key.clone()),
                                my_guilds,
                                false,
                            )
                            .await;
                        }
                    }
                }
                let _ = session;
            }
            None => guilds_scope_required = true,
        }
    }
    nations_get_finish(
        &state,
        nations_state,
        self_key,
        my_guilds,
        guilds_scope_required,
    )
    .await
}

async fn nations_get_finish(
    state: &AppState,
    nations_state: lib::NationsState,
    self_key: Option<String>,
    my_guilds: Vec<Value>,
    guilds_scope_required: bool,
) -> Response {
    let mut response = lib::build_nations_response(
        &nations_state,
        self_key.as_deref(),
        my_guilds,
        guilds_scope_required,
    );
    let settings_map = load_settings_map(state).await;
    // 参加先の入国料を一覧に付ける
    if let Some(list) = response["myGuilds"].as_array_mut() {
        for g in list.iter_mut() {
            let fee = if g["hasNation"].as_bool().unwrap_or(false) {
                let gid = g["guildId"].as_str().unwrap_or("");
                settings_map.get(gid).map(lib::entry_fee_of).unwrap_or(0)
            } else {
                0
            };
            g["entryFee"] = json!(fee);
        }
    }
    let my_membership = self_key
        .as_ref()
        .and_then(|k| nations_state.members.get(k))
        .cloned();
    let my_nation_id = my_membership
        .as_ref()
        .and_then(|m| m["nationId"].as_str().map(|s| s.to_string()));
    if let Some(list) = response["nations"].as_array_mut() {
        list.retain(|n| {
            let gid = n["guildId"].as_str().unwrap_or("");
            let settings = settings_map
                .get(gid)
                .cloned()
                .unwrap_or_else(lib::default_nation_settings);
            !lib::is_nation_hidden_from(&settings, gid, my_nation_id.as_deref())
        });
    }
    // 戦争中のマーク（一覧に出ている国の分だけ）
    if enabled(state) {
        let war_state = load_war_state(state).await;
        let marks = lib::war_marks_by_nation(&war_state, now_ms());
        let visible: Vec<String> = response["nations"]
            .as_array()
            .map(|list| {
                list.iter()
                    .filter_map(|n| n["guildId"].as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        for (gid, mark) in marks {
            if visible.contains(&gid) {
                response["warMarks"][gid] = mark;
            }
        }
    }
    if let (Some(self_key), Some(membership)) = (&self_key, &my_membership) {
        let nation_id = membership["nationId"].as_str().unwrap_or("");
        if let Some(nation) = nations_state.nations.get(nation_id) {
            let settings = settings_map
                .get(nation_id)
                .cloned()
                .unwrap_or_else(lib::default_nation_settings);
            let member_keys = lib::member_keys_of(&nations_state, nation_id);
            if let Some((role, _, _)) = lib::resolve_member_role(
                nation,
                &settings,
                self_key,
                membership["role"].as_str().unwrap_or("citizen"),
                &member_keys,
            ) {
                response["me"] = json!({ "nationId": nation_id, "role": role });
            }
        }
    }
    wb_ok(response)
}

fn nation_error_status(error: &str) -> u16 {
    match error {
        "not_owner" | "not_member" => 403,
        "invalid_action" | "invalid_request" => 400,
        _ => 409,
    }
}

async fn nations_post(state: Arc<AppState>, headers: HeaderMap, uri: Uri, body: Bytes) -> Response {
    if !wb_same_origin(&state, &headers, &uri) {
        return err(403, "forbidden");
    }
    let Some(session) = wb_session(&state, &headers) else {
        return err(401, "unauthorized");
    };
    if !enabled(&state) {
        return err(503, "nations_unavailable");
    }
    let Some(body_json) = wb_parse_body(&body) else {
        return err(400, "invalid_request");
    };
    let action = body_json["action"].as_str().unwrap_or("");
    let owner_key = wb_owner_key(&session);
    // 場所制約: 役職の操作はギルドボードの前でのみ（travel は対象外）
    if action != "travel" && my_station(&state, &owner_key).await != Some("guild") {
        return err(409, "not_at_guild_board");
    }
    if action == "travel" {
        let nations_state = load_nations(&state).await;
        let Some(mine) = nations_state.members.get(&owner_key) else {
            return err(409, "not_in_nation");
        };
        let nation_id = mine["nationId"].as_str().unwrap_or("").to_string();
        let Some(nation) = nations_state.nations.get(&nation_id) else {
            return err(409, "not_in_nation");
        };
        // 原本 fastTravelDestination（首都タイル中心。周囲の空き寄せは
        // mapgen/move が他グループ担当のため首都中心をそのまま使う）
        let x = nation["capital"]["x"].as_f64().unwrap_or(0.0) + 0.5;
        let y = nation["capital"]["y"].as_f64().unwrap_or(0.0) + 0.5;
        let now = now_ms();
        // セーブ（worldbox_save、キーは save-online.ts の worldboxSaveKey =
        // ownerKey そのまま）とプレゼンスへ反映（ベストエフォート）
        let prev = wb_kv_get_json(&state, "worldbox_save", &owner_key).await;
        let world_return = prev
            .as_ref()
            .and_then(|p| p.get("worldReturn").cloned())
            .unwrap_or(Value::Null);
        let save = json!({
            "version": 6,
            "space": "world", "x": x, "y": y, "worldReturn": world_return, "tpAt": now,
        });
        let _ = wb_kv_set_string(&state, "worldbox_save", &owner_key, &save.to_string()).await;
        let name = if session.username.trim().is_empty() {
            "プレイヤー"
        } else {
            session.username.trim()
        };
        let presence = json!({
            "name": name, "x": x, "y": y, "vx": 0, "vy": 0, "face": 1,
            "space": "world", "ts": now, "tpTs": now,
        });
        let _ = wb_kv_set_string(&state, NS_PRESENCE, &owner_key, &presence.to_string()).await;
        return wb_ok(json!({ "ok": true, "x": x, "y": y, "nationId": nation_id }));
    }

    let guild_id_field = body_json["guildId"].as_str().map(|s| s.to_string());
    let mut pre_guilds: Option<Vec<Value>> = None;
    if action == "found" || action == "join" {
        let Some(gid) = &guild_id_field else {
            return err(409, "invalid_request");
        };
        if gid.is_empty() || !gid.chars().all(|c| c.is_ascii_digit()) {
            return err(409, "invalid_request");
        }
        match cached_guilds(&state, &owner_key).await {
            Some(guilds) => pre_guilds = Some(guilds),
            None => return err(409, "guilds_scope_required"),
        }
    } else if action != "leave" {
        return err(400, "invalid_action");
    }

    let _guard = wb_user_lock("worldbox:nations").await;
    let nations_state = load_nations(&state).await;
    let result = if action == "found" || action == "join" {
        let guilds = pre_guilds.unwrap_or_default();
        let gid = guild_id_field.clone().unwrap_or_default();
        let guild = guilds
            .iter()
            .find(|g| g["id"].as_str() == Some(gid.as_str()))
            .cloned();
        if action == "found" {
            let Some(guild) = guild.filter(|g| g["owner"].as_bool().unwrap_or(false)) else {
                return err(403, "not_owner");
            };
            apply_found(&nations_state, &owner_key, &guild, now_ms())
        } else {
            let Some(guild) = guild else {
                return err(403, "not_member");
            };
            if lib::is_private_nation(&load_settings(&state, &gid).await) {
                return err(409, "nation_private");
            }
            let role = lib::role_in_guild(
                guild["owner"].as_bool().unwrap_or(false),
                guild["permissions"].as_str().unwrap_or("0"),
            );
            lib::apply_join(&nations_state, &owner_key, &gid, role)
        }
    } else {
        lib::apply_leave(&nations_state, &owner_key)
    };
    let (next_state, nation, disbanded) = match result {
        lib::NationAction::Ok {
            state: s,
            nation,
            disbanded,
        } => (s, nation, disbanded),
        lib::NationAction::Err(e) => return err(nation_error_status(e), e),
    };

    // 移民コントロール: 入国料 / 出金料の徴収（原本 nations ルート）
    let discord_id = if session.provider == crate::auth::session::AuthProvider::Discord {
        Some(session.id.as_str())
    } else {
        None
    };
    if action == "join" {
        let gid = guild_id_field.clone().unwrap_or_default();
        let fee = lib::entry_fee_of(&load_settings(&state, &gid).await);
        if fee > 0 {
            if let Err((e, status)) =
                charge_fee(&state, &owner_key, discord_id, fee, "nation_entry_fee").await
            {
                return err(status, &e);
            }
            let _ = update_settings(&state, &gid, |cur| {
                let mut next = cur.clone();
                next["feesCollected"] = json!(cur["feesCollected"].as_i64().unwrap_or(0) + fee);
                next["treasury"] = json!(cur["treasury"].as_i64().unwrap_or(0) + fee);
                Some(next)
            })
            .await;
        }
    } else if action == "leave" && !disbanded {
        if let Some(from) = nations_state.members.get(&owner_key) {
            let from_id = from["nationId"].as_str().unwrap_or("").to_string();
            let rate = lib::exit_fee_rate_of(&load_settings(&state, &from_id).await);
            if rate > 0.0 {
                let Some(did) = discord_id.filter(|_| enabled(&state)) else {
                    return err(503, "economy_unavailable");
                };
                let Some(balance) = read_user_balance(&state, did).await else {
                    return err(503, "economy_unavailable");
                };
                let fee = lib::exit_fee_amount(balance, rate);
                if fee > 0 {
                    if let Err((e, status)) =
                        charge_fee(&state, &owner_key, discord_id, fee, "nation_exit_fee").await
                    {
                        return err(status, &e);
                    }
                    let _ = update_settings(&state, &from_id, |cur| {
                        let mut next = cur.clone();
                        next["feesCollected"] =
                            json!(cur["feesCollected"].as_i64().unwrap_or(0) + fee);
                        next["treasury"] = json!(cur["treasury"].as_i64().unwrap_or(0) + fee);
                        Some(next)
                    })
                    .await;
                }
            }
        }
    }

    if !store_nations(&state, &next_state).await {
        return err(500, "nations_failed");
    }
    let view = nation.and_then(|n| {
        lib::nation_views(&next_state)
            .into_iter()
            .find(|v| v["id"] == n["guildId"])
    });
    let me =
        lib::build_nations_response(&next_state, Some(&owner_key), vec![], false)["me"].clone();
    wb_ok(json!({ "ok": true, "me": me, "nation": view, "disbanded": disbanded }))
}

/// 原本 applyFound（首都探索は mapgen 依存のため、既存首都との間隔だけを
/// 検証して中心 (512,512) からチェビシェフリングで空きを探す近似。
/// 地形の固体判定は行わない＝既知の差分）。
fn apply_found(
    state: &lib::NationsState,
    owner_key: &str,
    guild: &Value,
    now: i64,
) -> lib::NationAction {
    let guild_id = guild["id"].as_str().unwrap_or("");
    if guild_id.is_empty() || !guild_id.chars().all(|c| c.is_ascii_digit()) {
        return lib::NationAction::Err("invalid_request");
    }
    if state.nations.contains_key(guild_id) {
        return lib::NationAction::Err("nation_exists");
    }
    if state.members.contains_key(owner_key) {
        return lib::NationAction::Err("already_in_nation");
    }
    let capitals: Vec<(i64, i64)> = state
        .nations
        .values()
        .map(|n| {
            (
                n["capital"]["x"].as_i64().unwrap_or(0),
                n["capital"]["y"].as_i64().unwrap_or(0),
            )
        })
        .collect();
    let r = lib::TERRITORY_RADIUS;
    let fits = |x: i64, y: i64| -> bool {
        if x.abs() > lib::WORLD_COORD_LIMIT - r || y.abs() > lib::WORLD_COORD_LIMIT - r {
            return false;
        }
        capitals
            .iter()
            .all(|(cx, cy)| (x - cx).abs().max((y - cy).abs()) > r * 2)
    };
    let (cx, cy) = lib::CAPITAL_SEARCH_CENTER;
    let mut found: Option<(i64, i64)> = None;
    'search: for ring in 0..=1024i64 {
        for dy in -ring..=ring {
            for dx in -ring..=ring {
                if dx.abs().max(dy.abs()) != ring {
                    continue;
                }
                if fits(cx + dx, cy + dy) {
                    found = Some((cx + dx, cy + dy));
                    break 'search;
                }
            }
        }
    }
    let Some((x, y)) = found else {
        return lib::NationAction::Err("no_free_tile");
    };
    let name_raw = guild["name"].as_str().unwrap_or("").trim();
    let name: String = if name_raw.is_empty() {
        "サーバー"
    } else {
        name_raw
    }
    .chars()
    .take(100)
    .collect();
    let nation = json!({
        "guildId": guild_id, "name": name, "color": lib::pick_nation_color(state),
        "kingKey": owner_key, "capital": { "x": x, "y": y }, "createdAt": now,
    });
    let mut next = state.clone();
    next.nations.insert(guild_id.to_string(), nation.clone());
    next.members.insert(
        owner_key.to_string(),
        json!({ "nationId": guild_id, "role": "king" }),
    );
    lib::NationAction::Ok {
        state: next,
        nation: Some(nation),
        disbanded: false,
    }
}

// ------------------------------------------------------------ nation-settings
// 原本: web/app/api/worldbox/nation-settings/route.ts

async fn nation_settings_view(
    state: &AppState,
    nations_state: &lib::NationsState,
    guild_id: &str,
    settings: &Value,
    self_key: &str,
) -> Value {
    let nation = nations_state.nations.get(guild_id);
    let member_keys = lib::member_keys_of(nations_state, guild_id);
    // 表示名: プレゼンスに居ればその名前、無ければ #末尾4桁（原本 buildView）
    let presence_rows = wb_kv_list(state, NS_PRESENCE).await;
    let mut presence_names: HashMap<String, String> = HashMap::new();
    for (key, raw) in &presence_rows {
        if let Some(name) = raw["name"].as_str() {
            if !name.is_empty() {
                presence_names.insert(lib::presence_id_for(key), name.to_string());
            }
        }
    }
    let mut members: Vec<Value> = member_keys
        .iter()
        .map(|key| {
            let stored = nations_state.members.get(key);
            let stored_role = stored.and_then(|m| m["role"].as_str()).unwrap_or("citizen");
            let resolved = nation.and_then(|n| {
                lib::resolve_member_role(n, settings, key, stored_role, &member_keys)
            });
            let (role, appointed, discord_minister) =
                resolved.unwrap_or_else(|| ("citizen".to_string(), false, false));
            let discord_id = key.strip_prefix("discord:").unwrap_or(key);
            let tag = format!("#{}", &discord_id[discord_id.len().saturating_sub(4)..]);
            let name = presence_names
                .get(&lib::presence_id_for(key))
                .cloned()
                .unwrap_or_else(|| tag.clone());
            json!({
                "key": key, "name": name, "tag": tag, "role": role,
                "appointed": appointed, "discordMinister": discord_minister,
            })
        })
        .collect();
    let order = |m: &Value| match m["role"].as_str() {
        Some("king") => 0,
        Some("minister") => 1,
        _ => 2,
    };
    members.sort_by(|a, b| {
        order(a)
            .cmp(&order(b))
            .then_with(|| {
                a["name"]
                    .as_str()
                    .unwrap_or("")
                    .cmp(b["name"].as_str().unwrap_or(""))
            })
            .then_with(|| {
                a["key"]
                    .as_str()
                    .unwrap_or("")
                    .cmp(b["key"].as_str().unwrap_or(""))
            })
    });
    let my_role = members
        .iter()
        .find(|m| m["key"].as_str() == Some(self_key))
        .map(|m| m["role"].as_str().unwrap_or("citizen").to_string())
        .unwrap_or_else(|| "citizen".to_string());
    json!({
        "guildId": guild_id,
        "guildName": nation.and_then(|n| n["name"].as_str()).unwrap_or(guild_id),
        "role": my_role,
        "taxRate": settings["taxRate"],
        "visibility": settings["visibility"],
        "isPrivate": lib::is_private_nation(settings),
        "taxCollected": settings["taxCollected"],
        "treasury": settings["treasury"],
        "entryFee": settings["entryFee"],
        "exitFeeRate": settings["exitFeeRate"],
        "feesCollected": settings["feesCollected"],
        "members": members,
    })
}

async fn nation_settings_get(state: Arc<AppState>, headers: HeaderMap) -> Response {
    let Some(session) = wb_session(&state, &headers) else {
        return err(401, "unauthorized");
    };
    if !enabled(&state) {
        return err(503, "nation_settings_unavailable");
    }
    let owner_key = wb_owner_key(&session);
    let nations_state = load_nations(&state).await;
    let Some(membership) = nations_state.members.get(&owner_key) else {
        return err(409, "no_union");
    };
    let guild_id = membership["nationId"].as_str().unwrap_or("").to_string();
    let settings = load_settings(&state, &guild_id).await;
    let view = nation_settings_view(&state, &nations_state, &guild_id, &settings, &owner_key).await;
    wb_ok(view)
}

async fn nation_settings_post(
    state: Arc<AppState>,
    headers: HeaderMap,
    uri: Uri,
    body: Bytes,
) -> Response {
    if !wb_same_origin(&state, &headers, &uri) {
        return err(403, "forbidden");
    }
    let Some(session) = wb_session(&state, &headers) else {
        return err(401, "unauthorized");
    };
    if !enabled(&state) {
        return err(503, "nation_settings_unavailable");
    }
    let Some(fields) = wb_parse_body(&body) else {
        return err(400, "invalid_request");
    };
    let owner_key = wb_owner_key(&session);
    if my_station(&state, &owner_key).await != Some("guild") {
        return err(409, "not_at_guild_board");
    }
    let nations_state = load_nations(&state).await;
    let Some(membership) = nations_state.members.get(&owner_key) else {
        return err(409, "no_union");
    };
    let guild_id = membership["nationId"].as_str().unwrap_or("").to_string();
    let Some(nation) = nations_state.nations.get(&guild_id) else {
        return err(409, "no_union");
    };
    if nation["kingKey"].as_str() != Some(owner_key.as_str()) {
        return err(403, "king_only");
    }
    let now = now_ms();
    let action = fields["action"].as_str().unwrap_or("");

    if action == "withdraw_treasury" {
        let amount = fields["amount"].as_i64();
        match amount {
            Some(a) if (1..=1_000_000).contains(&a) && fields["amount"].is_i64() => {}
            _ => return err(400, "invalid_amount"),
        }
        let amount = amount.unwrap();
        let discord_id = if session.provider == crate::auth::session::AuthProvider::Discord {
            Some(session.id.clone())
        } else {
            None
        };
        let Some(discord_id) = discord_id.filter(|_| enabled(&state)) else {
            return err(503, "economy_unavailable");
        };
        let mut took = false;
        let after = update_settings(&state, &guild_id, |cur| {
            if cur["treasury"].as_i64().unwrap_or(0) < amount {
                return None;
            }
            took = true;
            let mut next = cur.clone();
            next["treasury"] = json!(cur["treasury"].as_i64().unwrap_or(0) - amount);
            next["updatedAt"] = json!(now);
            Some(next)
        })
        .await;
        if after.is_none() {
            return err(503, "store_failed");
        }
        if !took {
            return err(409, "insufficient_treasury");
        }
        let refund = |state: Arc<AppState>, guild_id: String, yen: i64| async move {
            if yen > 0 {
                let _ = update_settings(&state, &guild_id, |cur| {
                    let mut next = cur.clone();
                    next["treasury"] = json!(cur["treasury"].as_i64().unwrap_or(0) + yen);
                    next["updatedAt"] = json!(now_ms());
                    Some(next)
                })
                .await;
            }
        };
        let Some(op) = build_op(
            "earn",
            &owner_key,
            &discord_id,
            amount,
            "nation_treasury_withdraw",
            None,
        ) else {
            refund(state.clone(), guild_id.clone(), amount).await;
            return err(503, "economy_unavailable");
        };
        if !submit_op(&state, &op).await {
            refund(state.clone(), guild_id.clone(), amount).await;
            return err(503, "economy_unavailable");
        }
        let op_id = op["id"].as_str().unwrap_or("").to_string();
        let mut paid: Option<i64> = None;
        match wait_for_op_done(&state, &owner_key, &op_id).await {
            Some(done) if done["status"].as_str() == Some("done") => {
                paid = Some(done["appliedAmount"].as_i64().unwrap_or(amount));
            }
            Some(done) if done["status"].as_str() == Some("failed") => {
                refund(state.clone(), guild_id.clone(), amount).await;
                return err(409, "withdraw_failed");
            }
            _ => {} // pending のまま: 原本どおり確定扱い
        }
        if let Some(p) = paid {
            if p < amount {
                refund(state.clone(), guild_id.clone(), amount - p).await;
            }
        }
        let withdrawn = paid.unwrap_or(amount);
        if withdrawn <= 0 {
            return err(409, "withdraw_failed");
        }
        let latest = load_settings(&state, &guild_id).await;
        let mut view =
            nation_settings_view(&state, &nations_state, &guild_id, &latest, &owner_key).await;
        view["ok"] = json!(true);
        view["withdrawn"] = json!(withdrawn);
        return wb_ok(view);
    }

    let next: Option<Value> = match action {
        "set_tax" => {
            let rate = fields["taxRate"].as_f64();
            match rate {
                Some(r) if r.is_finite() && (0.0..=lib::TAX_RATE_MAX).contains(&r) => {}
                _ => return err(400, "invalid_tax_rate"),
            }
            let tax_rate = lib::normalize_tax_rate(Some(&fields["taxRate"]));
            update_settings(&state, &guild_id, |cur| {
                let mut n = cur.clone();
                n["taxRate"] = json!(tax_rate);
                n["updatedAt"] = json!(now);
                Some(n)
            })
            .await
        }
        "set_visibility" => {
            let visibility = fields["visibility"].as_str().unwrap_or("");
            if visibility != "open" && visibility != "private" {
                return err(400, "invalid_visibility");
            }
            update_settings(&state, &guild_id, |cur| {
                let mut n = cur.clone();
                n["visibility"] = json!(visibility);
                n["updatedAt"] = json!(now);
                Some(n)
            })
            .await
        }
        "set_entry_fee" => {
            let fee = fields["entryFee"].as_f64();
            match fee {
                Some(f) if f.is_finite() && (0.0..=lib::ENTRY_FEE_MAX).contains(&f) => {}
                _ => return err(400, "invalid_entry_fee"),
            }
            let entry_fee = lib::normalize_entry_fee(Some(&fields["entryFee"]));
            update_settings(&state, &guild_id, |cur| {
                let mut n = cur.clone();
                n["entryFee"] = json!(entry_fee);
                n["updatedAt"] = json!(now);
                Some(n)
            })
            .await
        }
        "set_exit_fee" => {
            let rate = fields["exitFeeRate"].as_f64();
            match rate {
                Some(r) if r.is_finite() && (0.0..=lib::EXIT_FEE_RATE_MAX).contains(&r) => {}
                _ => return err(400, "invalid_exit_fee_rate"),
            }
            let exit_fee_rate = lib::normalize_exit_fee_rate(Some(&fields["exitFeeRate"]));
            update_settings(&state, &guild_id, |cur| {
                let mut n = cur.clone();
                n["exitFeeRate"] = json!(exit_fee_rate);
                n["updatedAt"] = json!(now);
                Some(n)
            })
            .await
        }
        "set_minister" => {
            let target = fields["targetKey"].as_str().map(|s| s.to_string());
            let minister = fields["minister"].as_bool();
            let (Some(target), Some(appoint)) = (target, minister) else {
                return err(400, "invalid_request");
            };
            if nation["kingKey"].as_str() == Some(target.as_str()) {
                return err(400, "invalid_target");
            }
            if nations_state
                .members
                .get(&target)
                .and_then(|m| m["nationId"].as_str())
                != Some(guild_id.as_str())
            {
                return err(409, "not_member");
            }
            update_settings(&state, &guild_id, |cur| {
                let mut ministers: Vec<Value> =
                    cur["ministers"].as_array().cloned().unwrap_or_default();
                let has = ministers
                    .iter()
                    .any(|k| k.as_str() == Some(target.as_str()));
                if appoint == has {
                    return None;
                }
                if appoint {
                    ministers.push(json!(target));
                } else {
                    ministers.retain(|k| k.as_str() != Some(target.as_str()));
                }
                let mut n = cur.clone();
                n["ministers"] = Value::Array(ministers);
                n["updatedAt"] = json!(now);
                Some(n)
            })
            .await
        }
        _ => return err(400, "invalid_action"),
    };
    let Some(next) = next else {
        return err(503, "store_failed");
    };
    let mut view = nation_settings_view(&state, &nations_state, &guild_id, &next, &owner_key).await;
    view["ok"] = json!(true);
    // { ok: true, ...view } の形（view 側のキーが後勝ちする原本の展開順）
    let mut merged = json!({ "ok": true });
    if let (Some(m), Some(v)) = (merged.as_object_mut(), view.as_object()) {
        for (k, val) in v {
            m.insert(k.clone(), val.clone());
        }
    }
    wb_ok(merged)
}

// ------------------------------------------------------------ union-settings
// 原本: web/app/api/worldbox/union-settings/route.ts
// 保存は chat-online.ts の loadUnionChatSettings / storeUnionChatSettings
// （名前空間 worldbox_union_settings、キー = guildId）。

async fn load_union_chat_settings(state: &AppState, guild_id: &str) -> Value {
    let raw = wb_kv_get_json(state, NS_UNION_SETTINGS, guild_id).await;
    let mode = raw
        .as_ref()
        .and_then(|v| v["mode"].as_str())
        .filter(|m| ["global", "channel", "none"].contains(m))
        .unwrap_or("none");
    let channel_id = raw
        .as_ref()
        .and_then(|v| v.get("channelId").cloned())
        .unwrap_or(Value::Null);
    let events = raw
        .as_ref()
        .and_then(|v| v["events"].as_bool())
        .unwrap_or(true);
    json!({ "mode": mode, "channelId": channel_id, "events": events })
}

async fn my_union_role(state: &AppState, owner_key: &str) -> Option<(String, String)> {
    let nations_state = load_nations(state).await;
    let membership = nations_state.members.get(owner_key)?;
    let guild_id = membership["nationId"].as_str()?.to_string();
    let nation = nations_state.nations.get(&guild_id)?;
    let settings = load_settings(state, &guild_id).await;
    let member_keys = lib::member_keys_of(&nations_state, &guild_id);
    let resolved = lib::resolve_member_role(
        nation,
        &settings,
        owner_key,
        membership["role"].as_str().unwrap_or("citizen"),
        &member_keys,
    );
    Some((
        guild_id,
        resolved
            .map(|(r, _, _)| r)
            .unwrap_or_else(|| membership["role"].as_str().unwrap_or("citizen").to_string()),
    ))
}

async fn load_directory(state: &AppState, guild_id: &str) -> Option<Value> {
    let raw = wb_kv_get_json(state, NS_DIRECTORY, guild_id).await?;
    let channels = raw["channels"].as_array()?;
    let mut out_channels = Vec::new();
    for c in channels {
        let id = c["id"].as_str()?;
        let name = c["name"].as_str().unwrap_or("");
        out_channels.push(json!({ "id": id, "name": name }));
    }
    let global = raw
        .get("globalChatChannelId")
        .cloned()
        .unwrap_or(Value::Null);
    Some(json!({ "channels": out_channels, "globalChatChannelId": global }))
}

async fn union_settings_get(state: Arc<AppState>, headers: HeaderMap) -> Response {
    let Some(session) = wb_session(&state, &headers) else {
        return err(401, "unauthorized");
    };
    if !enabled(&state) {
        return err(503, "chat_unavailable");
    }
    let owner_key = wb_owner_key(&session);
    let Some((guild_id, role)) = my_union_role(&state, &owner_key).await else {
        return err(409, "no_union");
    };
    let settings = load_union_chat_settings(&state, &guild_id).await;
    let directory = load_directory(&state, &guild_id).await;
    wb_ok(json!({
        "guildId": guild_id,
        "role": role,
        "canEdit": role == "king" || role == "minister",
        "settings": {
            "mode": settings["mode"],
            "channelId": settings["channelId"],
            "events": settings["events"] != json!(false),
        },
        "directory": directory.map(|d| json!({
            "channels": d["channels"], "globalChatChannelId": d["globalChatChannelId"],
        })),
    }))
}

async fn union_settings_post(
    state: Arc<AppState>,
    headers: HeaderMap,
    uri: Uri,
    body: Bytes,
) -> Response {
    if !wb_same_origin(&state, &headers, &uri) {
        return err(403, "forbidden");
    }
    let Some(session) = wb_session(&state, &headers) else {
        return err(401, "unauthorized");
    };
    if !enabled(&state) {
        return err(503, "chat_unavailable");
    }
    let Some(fields) = wb_parse_body(&body) else {
        return err(400, "invalid_request");
    };
    if !fields["events"].is_null() && fields["events"].as_bool().is_none() {
        return err(400, "invalid_request");
    }
    let mode = fields["mode"].as_str().unwrap_or("");
    if !["global", "channel", "none"].contains(&mode) {
        return err(400, "invalid_mode");
    }
    let owner_key = wb_owner_key(&session);
    let Some((guild_id, role)) = my_union_role(&state, &owner_key).await else {
        return err(409, "no_union");
    };
    if role != "king" && role != "minister" {
        return err(403, "forbidden_role");
    }
    let mut channel_id = Value::Null;
    if mode != "none" {
        let Some(directory) = load_directory(&state, &guild_id).await else {
            return err(409, "directory_unavailable");
        };
        if mode == "global" {
            if directory["globalChatChannelId"].is_null() {
                return err(400, "global_not_available");
            }
        } else {
            let raw_id = fields["channelId"].as_str().unwrap_or("");
            let listed = directory["channels"]
                .as_array()
                .map(|list| list.iter().any(|c| c["id"].as_str() == Some(raw_id)))
                .unwrap_or(false);
            if !listed {
                return err(400, "channel_not_listed");
            }
            channel_id = json!(raw_id);
        }
    }
    let prev = load_union_chat_settings(&state, &guild_id).await;
    let events = fields["events"]
        .as_bool()
        .unwrap_or(prev["events"].as_bool().unwrap_or(true));
    let full = json!({ "mode": mode, "channelId": channel_id, "events": events });
    if !wb_kv_set_json(&state, NS_UNION_SETTINGS, &guild_id, &full).await {
        return err(503, "store_failed");
    }
    wb_ok(json!({ "ok": true, "settings": full }))
}

// ------------------------------------------------------------ union-goals
// 原本: web/app/api/worldbox/union-goals/route.ts

async fn union_goals_get(state: Arc<AppState>, headers: HeaderMap) -> Response {
    let Some(session) = wb_session(&state, &headers) else {
        return err(401, "unauthorized");
    };
    if !enabled(&state) {
        return err(503, "goals_unavailable");
    }
    let owner_key = wb_owner_key(&session);
    let nations_state = load_nations(&state).await;
    let Some(membership) = nations_state.members.get(&owner_key) else {
        return wb_ok(json!({ "guildId": null, "week": "", "goals": [], "totalCompleted": 0 }));
    };
    let guild_id = membership["nationId"].as_str().unwrap_or("").to_string();
    let guild_name = nations_state
        .nations
        .get(&guild_id)
        .and_then(|n| n["name"].as_str())
        .unwrap_or("")
        .to_string();
    let raw = wb_kv_get_json(&state, NS_UNION_GOALS, &guild_id).await;
    let goals_state = lib::parse_union_goals_state(raw.as_ref(), now_ms());
    wb_ok(json!({
        "guildId": guild_id,
        "guildName": guild_name,
        "week": goals_state["week"],
        "goals": lib::to_union_goal_views(&goals_state),
        "totalCompleted": goals_state["totalCompleted"],
    }))
}

// ------------------------------------------------------------ roles
// 原本: web/app/api/worldbox/roles/route.ts
// 蘇生（revive）と技（skill）のうち、モブ配置・インスタンス判定に依存
// しない set_role と GET を実装する。revive / skill は原本が
// mobs-online / instances-online の配置検証を必須とするため、
// ここでは profile と deaths の読み書きのみで完結する範囲に限る
// （未実装分は報告参照）。

fn skill_json(profile: &Value, now: i64) -> Value {
    let role = profile["role"].as_str().unwrap_or("free");
    let skill_id = if role == "teleporter" {
        Some("porter")
    } else {
        lib::active_skill_for(profile)
    };
    match skill_id.and_then(|id| lib::skill_def(id).map(|d| (id, d))) {
        Some((id, (name, fx, min_rank, cooldown, radius, power))) => json!({
            "id": id, "name": name, "fx": fx, "minRank": min_rank,
            "cooldownMs": cooldown, "radius": radius, "power": power,
            "cooldownLeftMs": lib::skill_cooldown_left(profile, id, now),
        }),
        None => Value::Null,
    }
}

async fn roles_get(
    state: Arc<AppState>,
    headers: HeaderMap,
    query: HashMap<String, String>,
) -> Response {
    let Some(session) = wb_session(&state, &headers) else {
        return err(401, "unauthorized");
    };
    if !enabled(&state) {
        return err(503, "roles_unavailable");
    }
    let owner_key = wb_owner_key(&session);
    let profile = load_profile(&state, &owner_key).await;
    let space = query
        .get("space")
        .cloned()
        .unwrap_or_else(|| "world".to_string());
    let has_xy = query
        .get("x")
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false)
        && query
            .get("y")
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
    let mut deaths: Vec<Value> = Vec::new();
    if has_xy && profile["role"].as_str() == Some("medic") {
        let x: f64 = query
            .get("x")
            .and_then(|s| s.parse().ok())
            .unwrap_or(f64::NAN);
        let y: f64 = query
            .get("y")
            .and_then(|s| s.parse().ok())
            .unwrap_or(f64::NAN);
        if x.is_finite() && y.is_finite() {
            let now = now_ms();
            for (key, raw) in wb_kv_list(&state, NS_DEATHS).await {
                // roles-online.ts listDeaths: 期限切れは除外（rec の at と TTL は
                // recordDeath 側の保存形式に従う）
                let Some(rec) = raw.as_object() else { continue };
                if rec["space"].as_str() != Some(space.as_str()) {
                    continue;
                }
                if key == owner_key {
                    continue;
                }
                let (dx, dy) = (
                    rec["x"].as_f64().unwrap_or(0.0),
                    rec["y"].as_f64().unwrap_or(0.0),
                );
                if (dx - x).hypot(dy - y) > 6.0 {
                    continue;
                }
                let at = rec["at"].as_i64().unwrap_or(0);
                if at > 0 && now - at > 90_000 {
                    continue;
                }
                deaths.push(json!({
                    "name": rec["name"], "x": rec["x"], "y": rec["y"], "at": rec["at"],
                }));
            }
        }
    }
    let role = profile["role"].as_str().unwrap_or("free").to_string();
    wb_ok(json!({
        "role": role,
        "rank": lib::mastery_rank_of(&profile, &role),
        "mastery": profile["mastery"],
        "skill": skill_json(&profile, now_ms()),
        "deaths": deaths,
    }))
}

async fn roles_post(state: Arc<AppState>, headers: HeaderMap, uri: Uri, body: Bytes) -> Response {
    if !wb_same_origin(&state, &headers, &uri) {
        return err(403, "forbidden");
    }
    let Some(session) = wb_session(&state, &headers) else {
        return err(401, "unauthorized");
    };
    if !enabled(&state) {
        return err(503, "roles_unavailable");
    }
    let Some(fields) = wb_parse_body(&body) else {
        return err(400, "invalid_request");
    };
    let owner_key = wb_owner_key(&session);
    let action = fields["action"].as_str().unwrap_or("");
    if action == "set_role" {
        let role = fields["role"].as_str().unwrap_or("");
        if !lib::is_adventure_role_id(role) {
            return err(400, "invalid_request");
        }
        // インスタンス内では転職不可（保存済みセーブの空間で判定）
        let saved = wb_kv_get_json(&state, "worldbox_save", &owner_key).await;
        if let Some(space) = saved.as_ref().and_then(|s| s["space"].as_str()) {
            if space.starts_with("dungeon:")
                || space.starts_with("cave:")
                || space.starts_with("ruins:")
            {
                return err(409, "in_instance");
            }
        }
        if my_station(&state, &owner_key).await != Some("guild") {
            return err(409, "not_at_guild_board");
        }
        let _guard = wb_user_lock(&owner_key).await;
        let profile = load_profile(&state, &owner_key).await;
        let cost = lib::role_change_cost(&profile, role);
        if cost == 0 {
            let mut next = profile.clone();
            if next["role"].as_str() != Some(role) {
                next["role"] = json!(role);
                next["rolePicked"] = json!(true);
            }
            if !store_profile(&state, &owner_key, &next).await {
                return err(503, "store_failed");
            }
            return wb_ok(json!({
                "ok": true, "role": role,
                "rank": lib::mastery_rank_of(&next, role), "cost": 0,
            }));
        }
        // 有料転職: 残高確認 → 先に保存 → spend オプ（失敗時は保存を戻す）
        let discord_id = if session.provider == crate::auth::session::AuthProvider::Discord {
            Some(session.id.clone())
        } else {
            None
        };
        let Some(discord_id) = discord_id else {
            return err(403, "discord_required");
        };
        if !enabled(&state) {
            return err(503, "economy_unavailable");
        }
        let Some(balance) = read_user_balance(&state, &discord_id).await else {
            return err(503, "economy_unavailable");
        };
        if balance < cost {
            return err(409, "not_enough_coins");
        }
        let Some(op) = build_op("spend", &owner_key, &discord_id, cost, "role_change", None) else {
            return err(503, "economy_failed");
        };
        let mut next = profile.clone();
        next["role"] = json!(role);
        next["rolePicked"] = json!(true);
        if !store_profile(&state, &owner_key, &next).await {
            return err(503, "store_failed");
        }
        if !submit_op(&state, &op).await {
            let _ = store_profile(&state, &owner_key, &profile).await;
            return err(503, "economy_failed");
        }
        let op_id = op["id"].as_str().unwrap_or("").to_string();
        let settled = wait_for_op_done(&state, &owner_key, &op_id).await;
        if let Some(done) = &settled {
            if done["status"].as_str() == Some("failed") {
                let _ = store_profile(&state, &owner_key, &profile).await;
                return err(409, "economy_failed");
            }
        }
        return wb_ok(json!({
            "ok": true, "role": role,
            "rank": lib::mastery_rank_of(&next, role), "cost": cost,
        }));
    }
    if action == "revive" || action == "skill" {
        // 配置検証（モブ・インスタンス）が他グループの lib に依存するため
        // 本バッチでは未実装（報告参照）。原本の認可順序だけは守る。
        return err(409, "roles_unavailable");
    }
    err(400, "invalid_request")
}

// ------------------------------------------------------------ party
// 原本: web/app/api/worldbox/party/route.ts
// ダンジョン入口の配置検証（maplogic の structuresForChunk）は g2 担当の
// lib に依存するため、create / enter の入口は本人のプレゼンス位置を
// 入口として扱う近似にする（既知の差分・報告参照）。

async fn load_party(state: &AppState, party_id: &str) -> Option<Value> {
    if party_id.is_empty() {
        return None;
    }
    let raw = wb_kv_get_json(state, NS_PARTY, party_id).await;
    lib::parse_party(raw.as_ref())
}

async fn load_party_of(state: &AppState, owner_key: &str) -> Option<Value> {
    let id = wb_kv_get_string(state, NS_PARTY, &format!("member:{owner_key}")).await?;
    load_party(state, &id).await
}

async fn load_invited_party(state: &AppState, owner_key: &str) -> Option<Value> {
    let id = wb_kv_get_string(state, NS_PARTY, &format!("invite:{owner_key}")).await?;
    load_party(state, &id).await
}

async fn store_party(state: &AppState, party: &Value) -> bool {
    if !enabled(state) {
        return false;
    }
    let id = party["id"].as_str().unwrap_or("");
    if !wb_kv_set_json(state, NS_PARTY, id, party).await {
        return false;
    }
    if let Some(members) = party["members"].as_array() {
        for m in members {
            let key = format!("member:{}", m["ownerKey"].as_str().unwrap_or(""));
            let _ = wb_kv_set_string(state, NS_PARTY, &key, id).await;
        }
    }
    if let Some(invites) = party["invites"].as_array() {
        for inv in invites {
            let key = format!("invite:{}", inv["toKey"].as_str().unwrap_or(""));
            let _ = wb_kv_set_string(state, NS_PARTY, &key, id).await;
        }
    }
    true
}

async fn delete_party(state: &AppState, party: &Value) {
    let id = party["id"].as_str().unwrap_or("");
    let _ = wb_kv_delete(state, NS_PARTY, id).await;
    if let Some(members) = party["members"].as_array() {
        for m in members {
            let _ = wb_kv_delete(
                state,
                NS_PARTY,
                &format!("member:{}", m["ownerKey"].as_str().unwrap_or("")),
            )
            .await;
        }
    }
    if let Some(invites) = party["invites"].as_array() {
        for inv in invites {
            let _ = wb_kv_delete(
                state,
                NS_PARTY,
                &format!("invite:{}", inv["toKey"].as_str().unwrap_or("")),
            )
            .await;
        }
    }
}

fn party_view(party: Option<&Value>) -> Value {
    let Some(party) = party else {
        return Value::Null;
    };
    let leader_key = party["leaderKey"].as_str().unwrap_or("");
    let members: Vec<Value> = party["members"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            json!({
                "name": m["name"], "role": m["role"], "rank": m["rank"],
                "leader": m["ownerKey"].as_str() == Some(leader_key),
            })
        })
        .collect();
    json!({
        "id": party["id"], "leaderKey": leader_key,
        "entrance": party["entrance"], "members": members,
    })
}

async fn party_member_of(state: &AppState, owner_key: &str, name: &str) -> Value {
    let profile = load_profile(state, owner_key).await;
    let role = profile["role"].as_str().unwrap_or("free").to_string();
    json!({
        "ownerKey": owner_key, "name": name, "role": role,
        "rank": lib::mastery_rank_of(&profile, &role),
    })
}

async fn load_dungeon_session(state: &AppState, floor1: &str, party_key: &str) -> Option<Value> {
    wb_kv_get_json(state, NS_INSTANCES, &format!("{floor1}#{party_key}")).await
}

async fn party_get(
    state: Arc<AppState>,
    headers: HeaderMap,
    query: HashMap<String, String>,
) -> Response {
    let Some(session) = wb_session(&state, &headers) else {
        return err(401, "unauthorized");
    };
    let owner_key = wb_owner_key(&session);
    let now = now_ms();
    let party = load_party_of(&state, &owner_key).await;
    let mut invite = Value::Null;
    if party.is_none() {
        if let Some(invited) = load_invited_party(&state, &owner_key).await {
            if lib::invite_for(&invited, &owner_key, now).is_some() {
                let leader_name = invited["members"]
                    .as_array()
                    .and_then(|ms| {
                        ms.iter()
                            .find(|m| m["ownerKey"] == invited["leaderKey"])
                            .map(|m| m["name"].as_str().unwrap_or("").to_string())
                    })
                    .unwrap_or_default();
                invite = json!({
                    "partyId": invited["id"], "leaderName": leader_name,
                    "entrance": invited["entrance"],
                });
            }
        }
    }
    let mut dungeon = Value::Null;
    if let Some(space) = query.get("space") {
        if space.starts_with("dungeon:") {
            let floor1 = space
                .rsplit_once(':')
                .map(|(head, _)| format!("{head}:0"))
                .unwrap_or_default();
            let key = lib::party_key_of(party.as_ref(), &owner_key);
            if let Some(ds) = load_dungeon_session(&state, &floor1, &key).await {
                // 階段ゲートはメンバーの最新ランクで判定（原本 dungeonGateSatisfied）
                let mut ranks_floor2 = false;
                let mut ranks_boss = false;
                if let Some(members) = ds["members"].as_array() {
                    for m in members {
                        let Some(mk) = m.as_str() else { continue };
                        let profile = load_profile(&state, mk).await;
                        let role = profile["role"].as_str().unwrap_or("free");
                        let rank = lib::mastery_rank_of(&profile, role);
                        if rank >= 2 {
                            ranks_floor2 = true;
                        }
                        if rank >= 3 {
                            ranks_boss = true;
                        }
                    }
                }
                dungeon = json!({
                    "size": ds["size"], "floorBossDead": ds["floorBossDead"],
                    "bossDead": ds["bossDead"],
                    "gateFloor2": ranks_floor2, "gateBoss": ranks_boss,
                });
            }
        }
    }
    let is_leader = party
        .as_ref()
        .map(|p| p["leaderKey"].as_str() == Some(owner_key.as_str()))
        .unwrap_or(false);
    wb_ok(json!({
        "party": party_view(party.as_ref()),
        "partyKey": lib::party_key_of(party.as_ref(), &owner_key),
        "isLeader": is_leader,
        "invite": invite,
        "dungeon": dungeon,
    }))
}

async fn party_post(state: Arc<AppState>, headers: HeaderMap, uri: Uri, body: Bytes) -> Response {
    if !wb_same_origin(&state, &headers, &uri) {
        return err(403, "forbidden");
    }
    let Some(session) = wb_session(&state, &headers) else {
        return err(401, "unauthorized");
    };
    if !enabled(&state) {
        return err(503, "party_unavailable");
    }
    let Some(fields) = wb_parse_body(&body) else {
        return err(400, "invalid_request");
    };
    let owner_key = wb_owner_key(&session);
    let now = now_ms();
    let name = session.username.clone();
    let pos = my_presence(&state, &owner_key).await;
    let pos_world = pos
        .as_ref()
        .filter(|p| p["space"].as_str() == Some("world"));

    let _guard = wb_user_lock("worldbox:party").await;
    match fields["action"].as_str().unwrap_or("") {
        "create" => {
            let Some(p) = &pos_world else {
                return err(409, "not_at_entrance");
            };
            if let Some(existing) = load_party_of(&state, &owner_key).await {
                return wb_ok(json!({ "ok": true, "party": party_view(Some(&existing)) }));
            }
            let entrance = json!({
                "x": p["x"].as_f64().unwrap_or(0.0).floor(),
                "y": p["y"].as_f64().unwrap_or(0.0).floor(),
            });
            let me = party_member_of(&state, &owner_key, &name).await;
            let party = json!({
                "id": lib::make_party_id(&owner_key, now),
                "leaderKey": owner_key, "entrance": entrance,
                "members": [me], "invites": [], "createdAt": now,
            });
            if !store_party(&state, &party).await {
                return err(503, "store_failed");
            }
            wb_ok(json!({ "ok": true, "party": party_view(Some(&party)) }))
        }
        "invite" => {
            let Some(party) = load_party_of(&state, &owner_key).await else {
                return err(409, "no_party");
            };
            if party["leaderKey"].as_str() != Some(owner_key.as_str()) {
                return err(409, "not_leader");
            }
            if party["members"].as_array().map(|m| m.len()).unwrap_or(0) >= 4 {
                return err(409, "party_full");
            }
            let Some(p) = &pos_world else {
                return err(409, "not_at_entrance");
            };
            let target_id = fields["targetId"].as_str().unwrap_or("");
            // プレゼンスから対象を探す（鮮度 15 秒・ワールド内・距離 7 以内）
            let mut target: Option<(String, Value)> = None;
            for (key, raw) in wb_kv_list(&state, NS_PRESENCE).await {
                if lib::presence_id_for(&key) != target_id {
                    continue;
                }
                if raw["space"].as_str() != Some("world") {
                    continue;
                }
                if now - raw["ts"].as_i64().unwrap_or(0) > 15_000 {
                    continue;
                }
                let dist = (raw["x"].as_f64().unwrap_or(0.0) - p["x"].as_f64().unwrap_or(0.0))
                    .hypot(raw["y"].as_f64().unwrap_or(0.0) - p["y"].as_f64().unwrap_or(0.0));
                if dist <= 7.0 {
                    target = Some((key, raw));
                }
            }
            let Some((target_key, target_entry)) = target else {
                return err(409, "target_not_near");
            };
            if target_key == owner_key {
                return err(400, "invalid_request");
            }
            let mut next = party.clone();
            let mut invites: Vec<Value> = next["invites"].as_array().cloned().unwrap_or_default();
            invites.retain(|i| i["toKey"].as_str() != Some(target_key.as_str()));
            invites.push(json!({
                "toKey": target_key,
                "name": target_entry["name"].as_str().unwrap_or(""),
                "at": now,
            }));
            next["invites"] = Value::Array(invites);
            if !store_party(&state, &next).await {
                return err(503, "store_failed");
            }
            wb_ok(json!({ "ok": true, "party": party_view(Some(&next)) }))
        }
        "accept" => {
            let Some(invited) = load_invited_party(&state, &owner_key).await else {
                return err(409, "no_invite");
            };
            if lib::invite_for(&invited, &owner_key, now).is_none() {
                return err(409, "no_invite");
            }
            if let Some(existing) = load_party_of(&state, &owner_key).await {
                if existing["id"] != invited["id"] {
                    return err(409, "already_in_party");
                }
            }
            let Some(p) = &pos_world else {
                return err(409, "not_at_entrance");
            };
            let dist = (invited["entrance"]["x"].as_f64().unwrap_or(0.0) + 0.5
                - p["x"].as_f64().unwrap_or(0.0))
            .hypot(
                invited["entrance"]["y"].as_f64().unwrap_or(0.0) + 0.5
                    - p["y"].as_f64().unwrap_or(0.0),
            );
            if dist > 7.0 {
                return err(409, "not_at_entrance");
            }
            let me = party_member_of(&state, &owner_key, &name).await;
            let mut next = invited.clone();
            let mut members: Vec<Value> = next["members"].as_array().cloned().unwrap_or_default();
            if members
                .iter()
                .any(|m| m["ownerKey"].as_str() == Some(owner_key.as_str()))
            {
                return err(409, "already_member");
            }
            if members.len() >= lib::MAX_PARTY_MEMBERS {
                return err(409, "party_full");
            }
            members.push(me);
            next["members"] = Value::Array(members);
            let mut invites: Vec<Value> = next["invites"].as_array().cloned().unwrap_or_default();
            invites.retain(|i| i["toKey"].as_str() != Some(owner_key.as_str()));
            next["invites"] = Value::Array(invites);
            if !store_party(&state, &next).await {
                return err(503, "store_failed");
            }
            let _ = wb_kv_delete(&state, NS_PARTY, &format!("invite:{owner_key}")).await;
            wb_ok(json!({ "ok": true, "party": party_view(Some(&next)) }))
        }
        "decline" => {
            if let Some(invited) = load_invited_party(&state, &owner_key).await {
                let mut next = invited.clone();
                let mut invites: Vec<Value> =
                    next["invites"].as_array().cloned().unwrap_or_default();
                invites.retain(|i| i["toKey"].as_str() != Some(owner_key.as_str()));
                next["invites"] = Value::Array(invites);
                if !store_party(&state, &next).await {
                    return err(503, "store_failed");
                }
            }
            let _ = wb_kv_delete(&state, NS_PARTY, &format!("invite:{owner_key}")).await;
            wb_ok(json!({ "ok": true }))
        }
        "leave" => {
            let Some(party) = load_party_of(&state, &owner_key).await else {
                return wb_ok(json!({ "ok": true }));
            };
            // ダンジョンセッションの後始末（原本 settleDungeonSessionOnLeave の
            // departed 記録と解散時削除のみ。入口へのテレポート予約は
            // vitals 側の配送に依存するため未実装＝報告参照）
            let entrance = &party["entrance"];
            let floor1 = format!(
                "dungeon:{},{}:0",
                entrance["x"].as_i64().unwrap_or(0),
                entrance["y"].as_i64().unwrap_or(0)
            );
            let disbanded = party["leaderKey"].as_str() == Some(owner_key.as_str());
            if let Some(mut ds) =
                load_dungeon_session(&state, &floor1, party["id"].as_str().unwrap_or("")).await
            {
                let in_session = ds["members"]
                    .as_array()
                    .map(|ms| ms.iter().any(|m| m.as_str() == Some(owner_key.as_str())))
                    .unwrap_or(false);
                if in_session {
                    let mut departed: Vec<Value> =
                        ds["departed"].as_array().cloned().unwrap_or_default();
                    if !departed
                        .iter()
                        .any(|d| d.as_str() == Some(owner_key.as_str()))
                    {
                        departed.push(json!(owner_key));
                        ds["departed"] = Value::Array(departed);
                    }
                }
                if disbanded {
                    let _ = wb_kv_delete(
                        &state,
                        NS_INSTANCES,
                        &format!("{floor1}#{}", party["id"].as_str().unwrap_or("")),
                    )
                    .await;
                } else if in_session {
                    let _ = wb_kv_set_json(
                        &state,
                        NS_INSTANCES,
                        &format!("{floor1}#{}", party["id"].as_str().unwrap_or("")),
                        &ds,
                    )
                    .await;
                }
            }
            if disbanded {
                delete_party(&state, &party).await;
                return wb_ok(json!({ "ok": true, "party": null }));
            }
            let mut next = party.clone();
            let mut members: Vec<Value> = next["members"].as_array().cloned().unwrap_or_default();
            members.retain(|m| m["ownerKey"].as_str() != Some(owner_key.as_str()));
            next["members"] = Value::Array(members);
            if !store_party(&state, &next).await {
                return err(503, "store_failed");
            }
            let _ = wb_kv_delete(&state, NS_PARTY, &format!("member:{owner_key}")).await;
            wb_ok(json!({ "ok": true, "party": party_view(Some(&next)) }))
        }
        "enter" => {
            let Some(p) = &pos_world else {
                return err(409, "not_at_entrance");
            };
            let entrance = json!({
                "x": p["x"].as_f64().unwrap_or(0.0).floor() as i64,
                "y": p["y"].as_f64().unwrap_or(0.0).floor() as i64,
            });
            let party = load_party_of(&state, &owner_key).await;
            let in_party = party.as_ref().filter(|pt| {
                pt["members"]
                    .as_array()
                    .map(|ms| {
                        ms.iter()
                            .any(|m| m["ownerKey"].as_str() == Some(owner_key.as_str()))
                    })
                    .unwrap_or(false)
            });
            if let Some(pt) = in_party {
                if pt["entrance"]["x"].as_i64() != entrance["x"].as_i64()
                    || pt["entrance"]["y"].as_i64() != entrance["y"].as_i64()
                {
                    return err(409, "wrong_entrance");
                }
            }
            let party_key = lib::party_key_of(in_party, &owner_key);
            let floor1 = format!("dungeon:{},{}:0", entrance["x"], entrance["y"]);
            let _guard2 = wb_user_lock(&format!("instance:{floor1}")).await;
            let mut ds = load_dungeon_session(&state, &floor1, &party_key).await;
            if ds.is_none() {
                if let Some(pt) = in_party {
                    if pt["leaderKey"].as_str() != Some(owner_key.as_str()) {
                        return err(409, "leader_not_entered");
                    }
                }
                let members: Vec<Value> = match in_party {
                    Some(pt) => pt["members"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default()
                        .iter()
                        .map(|m| m["ownerKey"].clone())
                        .collect(),
                    None => vec![json!(owner_key)],
                };
                let size = members.len();
                let created = json!({
                    "partyKey": party_key, "entrance": entrance, "size": size,
                    "members": members, "departed": [], "dead": [],
                    "floorBossDead": {}, "bossDead": false, "doors": {},
                    "chests": {}, "startedAt": now,
                });
                if !wb_kv_set_json(
                    &state,
                    NS_INSTANCES,
                    &format!("{floor1}#{party_key}"),
                    &created,
                )
                .await
                {
                    return err(503, "store_failed");
                }
                ds = Some(created);
            }
            let ds = ds.unwrap();
            let is_member = ds["members"]
                .as_array()
                .map(|ms| ms.iter().any(|m| m.as_str() == Some(owner_key.as_str())))
                .unwrap_or(false);
            if !is_member {
                return err(409, "not_member");
            }
            let already_left = ["departed", "dead"].iter().any(|field| {
                ds[*field]
                    .as_array()
                    .map(|list| list.iter().any(|m| m.as_str() == Some(owner_key.as_str())))
                    .unwrap_or(false)
            });
            if already_left {
                return err(409, "already_left");
            }
            wb_ok(json!({
                "ok": true, "space": floor1, "partyKey": party_key, "size": ds["size"],
            }))
        }
        _ => err(400, "invalid_request"),
    }
}

// ------------------------------------------------------------ war
// 原本: web/app/api/worldbox/war/route.ts

async fn load_war_state(state: &AppState) -> Value {
    let raw = wb_kv_get_json(state, NS_WARS, "state").await;
    lib::parse_war_state(raw.as_ref())
}

async fn store_war_state(state: &AppState, war_state: &Value) -> bool {
    wb_kv_set_json(state, NS_WARS, "state", war_state).await
}

/// 期限精算＋「閉じた戦争で残った防衛国」の解散回復（原本 loadExpired /
/// settleDisbands の冪等回復経路）。
async fn load_war_state_settled(state: &AppState, now: i64) -> Value {
    let loaded = load_war_state(state).await;
    let expired = lib::expire_wars(&loaded, now);
    if expired != loaded {
        let _ = store_war_state(state, &expired).await;
    }
    expired
}

async fn war_get(state: Arc<AppState>, headers: HeaderMap) -> Response {
    let Some(session) = wb_session(&state, &headers) else {
        return err(401, "unauthorized");
    };
    if !enabled(&state) {
        return err(503, "wars_unavailable");
    }
    let owner_key = wb_owner_key(&session);
    let now = now_ms();
    let war_state = load_war_state_settled(&state, now).await;
    let nations_state = load_nations(&state).await;
    let settings_map = load_settings_map(&state).await;
    let views = lib::nation_views(&nations_state);
    let mine = nations_state.members.get(&owner_key).cloned();
    let my_nation_id = mine
        .as_ref()
        .and_then(|m| m["nationId"].as_str().map(|s| s.to_string()));
    let mut wars: Vec<Value> = war_state["wars"]
        .as_object()
        .map(|m| m.values().cloned().collect())
        .unwrap_or_default();
    wars.sort_by(|a, b| {
        b["declaredAt"]
            .as_i64()
            .unwrap_or(0)
            .cmp(&a["declaredAt"].as_i64().unwrap_or(0))
    });
    wars.truncate(10);
    let wars: Vec<Value> = wars.iter().map(lib::war_view).collect();
    let ranking_input: Vec<Value> = views
        .iter()
        .filter(|n| {
            let gid = n["guildId"].as_str().unwrap_or("");
            let settings = settings_map
                .get(gid)
                .cloned()
                .unwrap_or_else(lib::default_nation_settings);
            !lib::is_nation_hidden_from(&settings, gid, my_nation_id.as_deref())
        })
        .map(|n| {
            json!({
                "id": n["guildId"], "name": n["name"], "color": n["color"],
                "members": n["members"], "prosperity": n["prosperity"],
                "createdAt": n["createdAt"],
            })
        })
        .collect();
    wb_ok(json!({
        "wars": wars,
        "history": war_state["history"],
        "ranking": lib::prosperity_ranking(ranking_input),
        "me": mine.map(|m| json!({ "nationId": m["nationId"], "role": m["role"] })),
        "loggedIn": true,
    }))
}

async fn actor_world_position(
    state: &AppState,
    owner_key: &str,
    reported: Option<(f64, f64)>,
) -> Option<(f64, f64)> {
    if let Some(p) = my_presence(state, owner_key).await {
        if p["space"].as_str() == Some("world") {
            return Some((p["x"].as_f64()?, p["y"].as_f64()?));
        }
    }
    if reported.is_some() {
        return reported;
    }
    let saved = wb_kv_get_json(state, "worldbox_save", owner_key).await?;
    if saved["space"].as_str() == Some("world") {
        return Some((saved["x"].as_f64()?, saved["y"].as_f64()?));
    }
    None
}

async fn war_post(state: Arc<AppState>, headers: HeaderMap, uri: Uri, body: Bytes) -> Response {
    if !wb_same_origin(&state, &headers, &uri) {
        return err(403, "forbidden");
    }
    let Some(session) = wb_session(&state, &headers) else {
        return err(401, "unauthorized");
    };
    if !enabled(&state) {
        return err(503, "wars_unavailable");
    }
    let Some(fields) = wb_parse_body(&body) else {
        return err(400, "invalid_request");
    };
    let owner_key = wb_owner_key(&session);
    let now = now_ms();
    let reported = match (fields["px"].as_f64(), fields["py"].as_f64()) {
        (Some(x), Some(y)) if x.is_finite() && y.is_finite() => Some((x, y)),
        _ => None,
    };
    let _guard = wb_user_lock("worldbox:war").await;
    let war_state = load_war_state_settled(&state, now).await;
    let nations_state = load_nations(&state).await;
    let Some(mine) = nations_state.members.get(&owner_key).cloned() else {
        return err(409, "not_in_nation");
    };
    let my_nation_id = mine["nationId"].as_str().unwrap_or("").to_string();
    let action = fields["action"].as_str().unwrap_or("");

    if action == "declare" {
        let my_nation = nations_state.nations.get(&my_nation_id).cloned();
        let settings = load_settings(&state, &my_nation_id).await;
        let member_keys = lib::member_keys_of(&nations_state, &my_nation_id);
        let resolved = my_nation.as_ref().and_then(|n| {
            lib::resolve_member_role(
                n,
                &settings,
                &owner_key,
                mine["role"].as_str().unwrap_or("citizen"),
                &member_keys,
            )
        });
        let role = resolved.map(|(r, _, _)| r).unwrap_or_default();
        if role != "king" && role != "minister" {
            return err(403, "forbidden_role");
        }
        if my_station(&state, &owner_key).await != Some("guild") {
            return err(409, "not_at_guild_board");
        }
        let target_id = fields["targetId"].as_str().unwrap_or("");
        let (Some(attacker), Some(defender)) = (
            nations_state.nations.get(&my_nation_id),
            nations_state.nations.get(target_id),
        ) else {
            return err(409, "nation_not_found");
        };
        let result = lib::declare_war(
            &war_state,
            (&my_nation_id, attacker["name"].as_str().unwrap_or("")),
            (target_id, defender["name"].as_str().unwrap_or("")),
            now,
        );
        return match result {
            lib::WarAction::Ok {
                state: next, war, ..
            } => {
                if !store_war_state(&state, &next).await {
                    return err(503, "store_failed");
                }
                wb_ok(json!({ "ok": true, "war": lib::war_view(&war) }))
            }
            lib::WarAction::Err(e) => err(409, e),
        };
    }

    let war_id = fields["warId"].as_str().unwrap_or("");
    let Some(war) = war_state["wars"].get(war_id).cloned() else {
        return err(409, "not_at_war");
    };
    if war["status"].as_str() != Some("active") {
        return err(409, "not_at_war");
    }
    let self_id = lib::presence_id_for(&owner_key);

    if action == "attack_mark" || action == "repair_mark" {
        let is_attack = action == "attack_mark";
        if is_attack && war["attackerId"].as_str() != Some(my_nation_id.as_str()) {
            return err(409, "not_attacker");
        }
        if !is_attack && war["defenderId"].as_str() != Some(my_nation_id.as_str()) {
            return err(409, "not_defender");
        }
        let defender_id = war["defenderId"].as_str().unwrap_or("").to_string();
        let Some(defender) = nations_state.nations.get(&defender_id) else {
            return err(409, "nation_not_found");
        };
        let Some(pos) = actor_world_position(&state, &owner_key, reported).await else {
            return err(409, "position_unknown");
        };
        let (cx, cy) = (
            defender["capital"]["x"].as_i64().unwrap_or(0),
            defender["capital"]["y"].as_i64().unwrap_or(0),
        );
        let near = (pos.0.floor() as i64 - cx)
            .abs()
            .max((pos.1.floor() as i64 - cy).abs())
            <= lib::WAR_MARK_RANGE;
        if !near {
            return err(409, "too_far");
        }
        let result = if is_attack {
            lib::attack_mark(&war_state, war_id, &self_id, now)
        } else {
            lib::repair_mark(&war_state, war_id, &self_id, now)
        };
        return match result {
            lib::WarAction::Ok {
                state: next,
                war: updated,
                destroyed,
            } => {
                if !store_war_state(&state, &next).await {
                    return err(503, "store_failed");
                }
                if destroyed {
                    // マーク破壊 = 防衛国の解散（国と所属を消す）
                    let mut nations_next = nations_state.clone();
                    nations_next.nations.remove(&defender_id);
                    nations_next
                        .members
                        .retain(|_, m| m["nationId"].as_str() != Some(defender_id.as_str()));
                    if !store_nations(&state, &nations_next).await {
                        return err(503, "store_failed");
                    }
                    return wb_ok(json!({
                        "ok": true, "war": lib::war_view(&updated), "destroyed": true,
                    }));
                }
                let mut out = json!({ "ok": true, "war": lib::war_view(&updated) });
                if is_attack {
                    out["destroyed"] = json!(false);
                }
                wb_ok(out)
            }
            lib::WarAction::Err(e) => err(409, e),
        };
    }
    err(400, "invalid_action")
}

// ------------------------------------------------------------ 対戦・ゲーム系の共通

/// 原本 *Session: 未ログイン 401、Discord 以外 403。
fn discord_session(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<crate::auth::session::SessionInfo, Response> {
    let Some(session) = wb_session(state, headers) else {
        return Err(err(401, "unauthorized"));
    };
    if session.provider != crate::auth::session::AuthProvider::Discord {
        return Err(err(403, "unauthorized"));
    }
    Ok(session)
}

async fn effective_balance(state: &AppState, owner_key: &str, discord_id: &str) -> Option<i64> {
    let balance = read_user_balance(state, discord_id).await?;
    let ops = my_ops(state, owner_key).await;
    Some(balance - pending_spend_total(&ops))
}

/// 決定的 ID の冪等オプ登録（原本 enqueueEconomyOpOnce）。
async fn enqueue_op_once(state: &AppState, op: &Value) -> bool {
    let id = op["id"].as_str().unwrap_or("");
    if wb_kv_get_json(state, NS_ECONOMY, id).await.is_some() {
        return true;
    }
    submit_op(state, op).await
}

fn rng_next(seed: &mut u64) -> f64 {
    // xorshift64*（Math.random の代替。抽選の厳密再現は不要）
    let mut x = *seed;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    *seed = x;
    let out = x.wrapping_mul(0x2545F4914F6CDD1D);
    (out >> 11) as f64 / (1u64 << 53) as f64
}

fn rng_seed() -> u64 {
    let now = now_ms() as u64;
    now ^ (std::process::id() as u64) << 32 ^ 0x9E3779B97F4A7C15
}

// ------------------------------------------------------------ pvp
// 原本: web/app/api/worldbox/pvp/route.ts

const PVP_FEE: i64 = 100;
const PVP_PRIZE: i64 = 240;
const PVP_QUEUE_TTL_MS: i64 = 5 * 60 * 1000;

async fn load_pvp_queue(state: &AppState) -> Vec<Value> {
    let raw = wb_kv_get_json(state, NS_PVP, "queue").await;
    let now = now_ms();
    raw.and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter(|e| now - e["queuedAt"].as_i64().unwrap_or(0) <= PVP_QUEUE_TTL_MS)
        .collect()
}

async fn save_pvp_queue(state: &AppState, queue: &[Value]) {
    let _ = wb_kv_set_json(state, NS_PVP, "queue", &Value::Array(queue.to_vec())).await;
}

async fn load_my_duel(state: &AppState, owner_key: &str) -> Option<Value> {
    let duel_id = wb_kv_get_string(state, NS_PVP, &format!("byuser:{owner_key}")).await?;
    let duel_id = duel_id.trim_matches('"').to_string();
    wb_kv_get_json(state, NS_PVP, &format!("duel:{duel_id}")).await
}

async fn save_duel(state: &AppState, duel: &Value) {
    let id = duel["id"].as_str().unwrap_or("");
    let _ = wb_kv_set_json(state, NS_PVP, &format!("duel:{id}"), duel).await;
    if let Some(players) = duel["players"].as_array() {
        for p in players {
            let key = format!("byuser:{}", p["ownerKey"].as_str().unwrap_or(""));
            let _ = wb_kv_set_string(state, NS_PVP, &key, id).await;
        }
    }
}

async fn clear_duel(state: &AppState, duel: &Value) {
    let id = duel["id"].as_str().unwrap_or("");
    let _ = wb_kv_delete(state, NS_PVP, &format!("duel:{id}")).await;
    if let Some(players) = duel["players"].as_array() {
        for p in players {
            let _ = wb_kv_delete(
                state,
                NS_PVP,
                &format!("byuser:{}", p["ownerKey"].as_str().unwrap_or("")),
            )
            .await;
        }
    }
}

fn public_pvp_view(duel: &Value, viewer_discord_id: &str) -> Value {
    let players = duel["players"].as_array().cloned().unwrap_or_default();
    let you = if players.first().map(|p| p["discordId"].as_str()) == Some(Some(viewer_discord_id)) {
        0
    } else {
        1
    };
    let foe = 1 - you;
    let tournament = duel
        .get("tournament")
        .map(|t| !t.is_null())
        .unwrap_or(false);
    json!({
        "state": duel["state"],
        "yourHp": duel["hp"][you], "yourHpMax": 100,
        "opponentHp": duel["hp"][foe], "opponentHpMax": 100,
        "yourTurn": duel["turn"].as_i64() == Some(you as i64),
        "turnNo": duel["turnNo"],
        "fee": if tournament { 0 } else { PVP_FEE },
        "prize": if tournament { 0 } else { PVP_PRIZE },
        "log": duel["log"],
    })
}

async fn pvp_state_response(state: &AppState, owner_key: &str, discord_id: &str) -> Response {
    wb_ok(pvp_state_value(state, owner_key, discord_id).await)
}

async fn pvp_state_value(state: &AppState, owner_key: &str, discord_id: &str) -> Value {
    let balance = read_user_balance(state, discord_id).await;
    let ops = my_ops(state, owner_key).await;
    let pending = pending_spend_total(&ops);
    let queue = load_pvp_queue(state).await;
    let my_index = queue
        .iter()
        .position(|e| e["discordId"].as_str() == Some(discord_id));
    let duel = load_my_duel(state, owner_key).await;
    let profile = load_profile(state, owner_key).await;
    json!({
        "balance": balance,
        "effectiveBalance": balance.map(|b| b - pending),
        "attack": lib::player_attack(&profile),
        "queued": my_index.is_some(),
        "queuePosition": my_index.map(|i| i + 1),
        "duel": duel.as_ref().map(|d| public_pvp_view(d, discord_id)),
    })
}

async fn pvp_get(state: Arc<AppState>, headers: HeaderMap) -> Response {
    let session = match discord_session(&state, &headers) {
        Ok(s) => s,
        Err(r) => return r,
    };
    if !enabled(&state) {
        return err(503, "economy_unavailable");
    }
    let owner_key = wb_owner_key(&session);
    pvp_state_response(&state, &owner_key, &session.id).await
}

/// 決闘の決着: 勝者へ賞金オプ（決定的 ID）。大会対戦の進行
/// （advanceTournamentMatch）は tournament 側の状態遷移に依存するため
/// 未実装（報告参照）。
async fn finish_duel(state: &AppState, duel: &Value, winner: usize) {
    if duel
        .get("tournament")
        .map(|t| !t.is_null())
        .unwrap_or(false)
    {
        return;
    }
    let Some(player) = duel["players"].get(winner) else {
        return;
    };
    let code = duel["code"].as_str().unwrap_or("");
    if let Some(op) = build_op(
        "earn",
        player["ownerKey"].as_str().unwrap_or(""),
        player["discordId"].as_str().unwrap_or(""),
        PVP_PRIZE,
        "arena_pvp_prize",
        Some(format!("pvp-prize-{code}")),
    ) {
        let _ = enqueue_op_once(state, &op).await;
    }
}

async fn pvp_fee_states(state: &AppState, duel: &Value) -> Vec<Option<Value>> {
    let mut out = Vec::new();
    let players = duel["players"].as_array().cloned().unwrap_or_default();
    for (i, p) in players.iter().enumerate() {
        let op_id = duel["feeOpIds"][i].as_str().unwrap_or("").to_string();
        out.push(find_op(state, p["ownerKey"].as_str().unwrap_or(""), &op_id).await);
    }
    out
}

async fn pvp_post(state: Arc<AppState>, headers: HeaderMap, uri: Uri, body: Bytes) -> Response {
    if !wb_same_origin(&state, &headers, &uri) {
        return err(403, "bad_origin");
    }
    let session = match discord_session(&state, &headers) {
        Ok(s) => s,
        Err(r) => return r,
    };
    if !enabled(&state) {
        return err(503, "economy_unavailable");
    }
    let Some(body_json) = wb_parse_body(&body) else {
        return err(400, "bad_json");
    };
    let owner_key = wb_owner_key(&session);
    let discord_id = session.id.clone();
    let _guard = wb_user_lock(&owner_key).await;
    if my_station(&state, &owner_key).await != Some("arena") {
        return err(409, "not_at_arena");
    }
    let action = body_json["action"].as_str().unwrap_or("");
    match action {
        "queue" => {
            if load_my_duel(&state, &owner_key).await.is_some() {
                return err(409, "session_active");
            }
            let mut queue = load_pvp_queue(&state).await;
            if queue
                .iter()
                .any(|e| e["discordId"].as_str() == Some(discord_id.as_str()))
            {
                return pvp_state_response(&state, &owner_key, &discord_id).await;
            }
            let Some(mine) = effective_balance(&state, &owner_key, &discord_id).await else {
                return err(409, "insufficient_balance");
            };
            if mine < PVP_FEE {
                return err(409, "insufficient_balance");
            }
            let profile = load_profile(&state, &owner_key).await;
            queue.push(json!({
                "ownerKey": owner_key, "discordId": discord_id,
                "attack": lib::player_attack(&profile), "queuedAt": now_ms(),
            }));
            // 先頭2人で組める限り組む（原本 tryMatch ループ。参加費の
            // 確定失敗時の組み直しは、オプが pending 提出のため
            // 「残高不足側を外す」事前検証のみで代替する）
            loop {
                if queue.len() < 2 {
                    break;
                }
                let a = queue[0].clone();
                let b = queue[1].clone();
                let afford_a = effective_balance(
                    &state,
                    a["ownerKey"].as_str().unwrap_or(""),
                    a["discordId"].as_str().unwrap_or(""),
                )
                .await;
                let afford_b = effective_balance(
                    &state,
                    b["ownerKey"].as_str().unwrap_or(""),
                    b["discordId"].as_str().unwrap_or(""),
                )
                .await;
                let drop = if afford_a.map(|v| v < PVP_FEE).unwrap_or(false) {
                    Some(a["discordId"].as_str().unwrap_or("").to_string())
                } else if afford_b.map(|v| v < PVP_FEE).unwrap_or(false) {
                    Some(b["discordId"].as_str().unwrap_or("").to_string())
                } else {
                    None
                };
                if let Some(drop_id) = drop {
                    queue.retain(|e| e["discordId"].as_str() != Some(drop_id.as_str()));
                    continue;
                }
                let now = now_ms();
                let (aid, bid) = (
                    a["discordId"].as_str().unwrap_or(""),
                    b["discordId"].as_str().unwrap_or(""),
                );
                let code = format!(
                    "{}-{}-{}",
                    &aid[aid.len().saturating_sub(6)..],
                    &bid[bid.len().saturating_sub(6)..],
                    now
                );
                let duel = json!({
                    "kind": "pvp",
                    "id": format!("pvp-{aid}-{bid}-{now}"),
                    "code": code,
                    "players": [
                        { "ownerKey": a["ownerKey"], "discordId": aid, "attack": a["attack"] },
                        { "ownerKey": b["ownerKey"], "discordId": bid, "attack": b["attack"] },
                    ],
                    "hp": [100, 100], "guarding": [false, false],
                    "turn": 0, "turnNo": 0, "state": "paying",
                    "feeOpIds": [
                        format!("pvp-fee-{code}-{aid}"),
                        format!("pvp-fee-{code}-{bid}"),
                    ],
                    "startedAt": now, "log": [],
                });
                let mut fees_ok = true;
                for (i, p) in [&a, &b].iter().enumerate() {
                    let op = build_op(
                        "spend",
                        p["ownerKey"].as_str().unwrap_or(""),
                        p["discordId"].as_str().unwrap_or(""),
                        PVP_FEE,
                        "arena_pvp_entry",
                        Some(duel["feeOpIds"][i].as_str().unwrap_or("").to_string()),
                    );
                    match op {
                        Some(op) if enqueue_op_once(&state, &op).await => {}
                        _ => fees_ok = false,
                    }
                }
                if !fees_ok {
                    break;
                }
                save_duel(&state, &duel).await;
                queue.drain(0..2);
            }
            save_pvp_queue(&state, &queue).await;
            pvp_state_response(&state, &owner_key, &discord_id).await
        }
        "leave" => {
            let queue = load_pvp_queue(&state).await;
            let queue: Vec<Value> = queue
                .into_iter()
                .filter(|e| e["discordId"].as_str() != Some(discord_id.as_str()))
                .collect();
            save_pvp_queue(&state, &queue).await;
            pvp_state_response(&state, &owner_key, &discord_id).await
        }
        "forfeit" => {
            let Some(mut duel) = load_my_duel(&state, &owner_key).await else {
                return err(409, "no_session");
            };
            if duel["state"].as_str() == Some("paying") {
                let fee_states = pvp_fee_states(&state, &duel).await;
                if fee_states.iter().any(|op| {
                    op.is_none()
                        || op.as_ref().map(|o| o["status"].as_str()) == Some(Some("failed"))
                }) {
                    clear_duel(&state, &duel).await;
                    return err(409, "payment_failed");
                }
                if fee_states
                    .iter()
                    .any(|op| op.as_ref().map(|o| o["status"].as_str()) != Some(Some("done")))
                {
                    return err(409, "payment_pending");
                }
                duel["state"] = json!("fighting");
            }
            let loser = if duel["players"][0]["discordId"].as_str() == Some(discord_id.as_str()) {
                0
            } else {
                1
            };
            let winner = 1 - loser;
            finish_duel(&state, &duel, winner).await;
            clear_duel(&state, &duel).await;
            let mut data = pvp_state_value(&state, &owner_key, &discord_id).await;
            data["duel"] = public_pvp_view(&duel, &discord_id);
            data["outcome"] = json!("lose");
            wb_ok(data)
        }
        "act" => {
            let mv = body_json["move"].as_str().unwrap_or("");
            if !["attack", "heavy", "guard"].contains(&mv) {
                return err(400, "bad_move");
            }
            let Some(mut duel) = load_my_duel(&state, &owner_key).await else {
                return err(409, "no_session");
            };
            if duel["state"].as_str() == Some("paying") {
                let fee_states = pvp_fee_states(&state, &duel).await;
                if fee_states.iter().any(|op| {
                    op.is_none()
                        || op.as_ref().map(|o| o["status"].as_str()) == Some(Some("failed"))
                }) {
                    clear_duel(&state, &duel).await;
                    return err(409, "payment_failed");
                }
                if fee_states
                    .iter()
                    .any(|op| op.as_ref().map(|o| o["status"].as_str()) != Some(Some("done")))
                {
                    return err(409, "payment_pending");
                }
                duel["state"] = json!("fighting");
            }
            let mover = if duel["players"][0]["discordId"].as_str() == Some(discord_id.as_str()) {
                0usize
            } else {
                1usize
            };
            if duel["turn"].as_i64() != Some(mover as i64) {
                return err(409, "not_your_turn");
            }
            let foe = 1 - mover;
            let mut seed = rng_seed();
            let mut events: Vec<String> = Vec::new();
            let mut hp: Vec<i64> = duel["hp"]
                .as_array()
                .map(|a| a.iter().map(|v| v.as_i64().unwrap_or(0)).collect())
                .unwrap_or_else(|| vec![100, 100]);
            let mut guarding: Vec<bool> = duel["guarding"]
                .as_array()
                .map(|a| a.iter().map(|v| v.as_bool().unwrap_or(false)).collect())
                .unwrap_or_else(|| vec![false, false]);
            if mv == "guard" {
                guarding[mover] = true;
                events.push("身を守った".to_string());
            } else {
                let hit_chance = if mv == "heavy" { 0.6 } else { 0.85 };
                if rng_next(&mut seed) < hit_chance {
                    let attack = duel["players"][mover]["attack"].as_f64().unwrap_or(8.0);
                    let base = attack * if mv == "heavy" { 1.9 } else { 1.0 };
                    let mut dealt =
                        (base * (0.85 + rng_next(&mut seed) * 0.3)).round().max(1.0) as i64;
                    if guarding[foe] {
                        dealt = (dealt as f64 * 0.5).round().max(1.0) as i64;
                        guarding[foe] = false;
                    }
                    hp[foe] = (hp[foe] - dealt).max(0);
                    events.push(format!(
                        "{} {}",
                        if mv == "heavy" { "強攻撃" } else { "攻撃" },
                        dealt
                    ));
                } else {
                    events.push("外れた".to_string());
                }
            }
            duel["hp"] = json!(hp);
            duel["guarding"] = json!(guarding);
            duel["turnNo"] = json!(duel["turnNo"].as_i64().unwrap_or(0) + 1);
            let winner = if hp[foe] <= 0 { Some(mover) } else { None };
            if winner.is_none() {
                duel["turn"] = json!(foe);
            }
            let mut log: Vec<Value> = events.iter().map(|e| json!(e)).collect();
            if let Some(old) = duel["log"].as_array() {
                log.extend(old.iter().cloned());
            }
            log.truncate(6);
            duel["log"] = Value::Array(log);
            if let Some(winner) = winner {
                finish_duel(&state, &duel, winner).await;
                clear_duel(&state, &duel).await;
                let mut data = pvp_state_value(&state, &owner_key, &discord_id).await;
                data["duel"] = public_pvp_view(&duel, &discord_id);
                data["outcome"] = json!(if winner == mover { "win" } else { "lose" });
                data["events"] = json!(events);
                return wb_ok(data);
            }
            save_duel(&state, &duel).await;
            let mut data = pvp_state_value(&state, &owner_key, &discord_id).await;
            data["events"] = json!(events);
            wb_ok(data)
        }
        _ => err(400, "bad_action"),
    }
}

// ------------------------------------------------------------ arena
// 原本: web/app/api/worldbox/arena/route.ts

async fn load_arena_session(state: &AppState, owner_key: &str) -> Option<Value> {
    let raw = wb_kv_get_json(state, NS_ARENA, &format!("session:{owner_key}")).await?;
    let started = raw["startedAt"].as_i64().unwrap_or(0);
    if now_ms() - started > lib::ARENA_SESSION_TTL_MS {
        let _ = wb_kv_delete(state, NS_ARENA, &format!("session:{owner_key}")).await;
        return None;
    }
    Some(raw)
}

async fn arena_state_response(state: &AppState, owner_key: &str, discord_id: &str) -> Response {
    wb_ok(arena_state_value(state, owner_key, discord_id).await)
}

async fn arena_state_value(state: &AppState, owner_key: &str, discord_id: &str) -> Value {
    let balance = read_user_balance(state, discord_id).await;
    let ops = my_ops(state, owner_key).await;
    let pending = pending_spend_total(&ops);
    let session = load_arena_session(state, owner_key).await;
    let profile = load_profile(state, owner_key).await;
    json!({
        "balance": balance,
        "effectiveBalance": balance.map(|b| b - pending),
        "attack": lib::player_attack(&profile),
        "tiers": lib::arena_tiers_json(),
        "session": session.as_ref().map(lib::public_arena_view),
    })
}

async fn arena_get(state: Arc<AppState>, headers: HeaderMap) -> Response {
    let session = match discord_session(&state, &headers) {
        Ok(s) => s,
        Err(r) => return r,
    };
    if !enabled(&state) {
        return err(503, "economy_unavailable");
    }
    let owner_key = wb_owner_key(&session);
    arena_state_response(&state, &owner_key, &session.id).await
}

async fn arena_post(state: Arc<AppState>, headers: HeaderMap, uri: Uri, body: Bytes) -> Response {
    if !wb_same_origin(&state, &headers, &uri) {
        return err(403, "bad_origin");
    }
    let session = match discord_session(&state, &headers) {
        Ok(s) => s,
        Err(r) => return r,
    };
    if !enabled(&state) {
        return err(503, "economy_unavailable");
    }
    let owner_key = wb_owner_key(&session);
    let discord_id = session.id.clone();
    let _guard = wb_user_lock(&owner_key).await;
    let Some(body_json) = wb_parse_body(&body) else {
        return err(400, "bad_json");
    };
    if my_station(&state, &owner_key).await != Some("arena") {
        return err(409, "not_at_arena");
    }
    let action = body_json["action"].as_str().unwrap_or("");
    match action {
        "start" => {
            let Some(tier) = body_json["tier"].as_str().and_then(lib::arena_tier) else {
                return err(400, "bad_tier");
            };
            if load_arena_session(&state, &owner_key).await.is_some() {
                return err(409, "session_active");
            }
            let Some(balance) = effective_balance(&state, &owner_key, &discord_id).await else {
                return err(409, "insufficient_balance");
            };
            if balance < tier.4 {
                return err(409, "insufficient_balance");
            }
            let Some(op) = build_op(
                "spend",
                &owner_key,
                &discord_id,
                tier.4,
                "arena_entry",
                None,
            ) else {
                return err(503, "economy_unavailable");
            };
            if !enqueue_op_once(&state, &op).await {
                return err(503, "economy_unavailable");
            }
            let s = json!({
                "kind": "arena", "state": "paying", "tierId": tier.0,
                "fee": tier.4, "prize": tier.5, "feeOpId": op["id"],
                "playerHp": lib::ARENA_PLAYER_HP, "enemyHp": tier.2,
                "guarding": false, "turn": 0, "startedAt": now_ms(), "log": [],
            });
            let _ = wb_kv_set_json(&state, NS_ARENA, &format!("session:{owner_key}"), &s).await;
            arena_state_response(&state, &owner_key, &discord_id).await
        }
        "forfeit" => {
            let _ = wb_kv_delete(&state, NS_ARENA, &format!("session:{owner_key}")).await;
            arena_state_response(&state, &owner_key, &discord_id).await
        }
        "act" => {
            let mv = body_json["move"].as_str().unwrap_or("");
            if !["attack", "heavy", "guard"].contains(&mv) {
                return err(400, "bad_move");
            }
            let Some(mut s) = load_arena_session(&state, &owner_key).await else {
                return err(409, "no_session");
            };
            if s["state"].as_str() == Some("paying") {
                let fee_op_id = s["feeOpId"].as_str().unwrap_or("").to_string();
                let mut fee_op = find_op(&state, &owner_key, &fee_op_id).await;
                if fee_op.as_ref().map(|o| o["status"].as_str()) == Some(Some("pending")) {
                    fee_op = wait_for_op_done(&state, &owner_key, &fee_op_id).await;
                }
                match fee_op {
                    None => {
                        let _ =
                            wb_kv_delete(&state, NS_ARENA, &format!("session:{owner_key}")).await;
                        return err(409, "payment_failed");
                    }
                    Some(op) if op["status"].as_str() == Some("failed") => {
                        let _ =
                            wb_kv_delete(&state, NS_ARENA, &format!("session:{owner_key}")).await;
                        return err(409, "payment_failed");
                    }
                    Some(op) if op["status"].as_str() != Some("done") => {
                        return err(409, "payment_pending");
                    }
                    _ => {}
                }
                s["state"] = json!("fighting");
            }
            let profile = load_profile(&state, &owner_key).await;
            let attack = lib::player_attack(&profile) as f64;
            let tier = lib::arena_tier(s["tierId"].as_str().unwrap_or(""));
            let enemy_attack = tier.map(|t| t.3).unwrap_or(6) as f64;
            let mut seed = rng_seed();
            let mut events: Vec<String> = Vec::new();
            let mut player_hp = s["playerHp"].as_i64().unwrap_or(100);
            let mut enemy_hp = s["enemyHp"].as_i64().unwrap_or(0);
            let mut guarding = s["guarding"].as_bool().unwrap_or(false);
            if mv == "guard" {
                guarding = true;
                events.push("身を守った".to_string());
            } else {
                let hit_chance = if mv == "heavy" { 0.6 } else { 0.85 };
                if rng_next(&mut seed) < hit_chance {
                    let base = attack * if mv == "heavy" { 1.9 } else { 1.0 };
                    let d = (base * (0.85 + rng_next(&mut seed) * 0.3)).round().max(1.0) as i64;
                    enemy_hp = (enemy_hp - d).max(0);
                    events.push(format!(
                        "{} {}",
                        if mv == "heavy" { "強攻撃" } else { "攻撃" },
                        d
                    ));
                } else {
                    events.push("外れた".to_string());
                }
            }
            let mut outcome: Option<&str> = None;
            if enemy_hp <= 0 {
                outcome = Some("win");
            } else {
                let mut ed = (enemy_attack * (0.85 + rng_next(&mut seed) * 0.3))
                    .round()
                    .max(1.0) as i64;
                if guarding {
                    ed = (ed as f64 * 0.4).round().max(1.0) as i64;
                    guarding = false;
                }
                player_hp = (player_hp - ed).max(0);
                events.push(format!("相手の攻撃 {}", ed));
                if player_hp <= 0 {
                    outcome = Some("lose");
                }
            }
            s["playerHp"] = json!(player_hp);
            s["enemyHp"] = json!(enemy_hp);
            s["guarding"] = json!(guarding);
            s["turn"] = json!(s["turn"].as_i64().unwrap_or(0) + 1);
            let mut log: Vec<Value> = events.iter().map(|e| json!(e)).collect();
            if let Some(old) = s["log"].as_array() {
                log.extend(old.iter().cloned());
            }
            log.truncate(6);
            s["log"] = Value::Array(log);
            if outcome == Some("win") {
                let fee_op_id = s["feeOpId"].as_str().unwrap_or("").to_string();
                if let Some(op) = build_op(
                    "earn",
                    &owner_key,
                    &discord_id,
                    s["prize"].as_i64().unwrap_or(0),
                    "arena_prize",
                    Some(format!("prize-{fee_op_id}")),
                ) {
                    let _ = enqueue_op_once(&state, &op).await;
                }
            }
            if outcome.is_some() {
                let _ = wb_kv_delete(&state, NS_ARENA, &format!("session:{owner_key}")).await;
            } else {
                let _ = wb_kv_set_json(&state, NS_ARENA, &format!("session:{owner_key}"), &s).await;
            }
            let mut data = arena_state_value(&state, &owner_key, &discord_id).await;
            if outcome.is_some() {
                data["session"] = lib::public_arena_view(&s);
                data["outcome"] = json!(outcome);
            }
            data["events"] = json!(events);
            wb_ok(data)
        }
        _ => err(400, "bad_action"),
    }
}

// ------------------------------------------------------------ tournament
// 原本: web/app/api/worldbox/tournament/route.ts
// 大会の進行（対戦表生成・期限精算・賞金支払い）は tournament-online.ts の
// Inner 関数群に依存する。本バッチでは募集（enter）と表示を実装し、
// 進行・精算は未実装（報告参照）。

const TOURNAMENT_FEE: i64 = 200;
const TOURNAMENT_MAX_ENTRANTS: usize = 8;
const TOURNAMENT_ENTRY_MS: i64 = 30 * 60 * 1000;
const CASINO_TOURNAMENT_FEE: i64 = 200;
const CASINO_TOURNAMENT_MAX_ENTRANTS: usize = 16;
const CASINO_TOURNAMENT_ENTRY_MS: i64 = 30 * 60 * 1000;
const CASINO_TOURNAMENT_PLAY_MS: i64 = 60 * 60 * 1000;

fn public_tournament_view(t: Option<&Value>, viewer: &str) -> Value {
    let Some(t) = t else {
        return json!({
            "status": "none", "fee": TOURNAMENT_FEE,
            "maxEntrants": TOURNAMENT_MAX_ENTRANTS, "entrantCount": 0,
            "entryEndsAt": null, "prizePool": 0, "entered": false,
            "champion": null, "myMatch": null, "decidedMatches": 0, "totalMatches": 0,
        });
    };
    let entrants = t["entrants"].as_array().cloned().unwrap_or_default();
    let matches = t["matches"].as_array().cloned().unwrap_or_default();
    let decided = matches
        .iter()
        .filter(|m| m["state"].as_str() == Some("done"))
        .count();
    let champion = t.get("champion").cloned().unwrap_or(Value::Null);
    let champion_view = if champion.is_null() {
        Value::Null
    } else if champion.as_str() == Some(viewer) {
        json!("you")
    } else {
        json!("decided")
    };
    // 自分の最新ラウンドの対戦（原本 publicTournamentView の myMatch）
    let my_match = matches
        .iter()
        .filter(|m| m["a"].as_str() == Some(viewer) || m["b"].as_str() == Some(viewer))
        .max_by_key(|m| m["round"].as_i64().unwrap_or(0))
        .map(|m| {
            let won = if m["state"].as_str() == Some("done") {
                json!(m["winner"].as_str() == Some(viewer))
            } else {
                Value::Null
            };
            json!({ "round": m["round"], "state": m["state"], "won": won })
        });
    json!({
        "status": t["status"], "fee": TOURNAMENT_FEE,
        "maxEntrants": TOURNAMENT_MAX_ENTRANTS,
        "entrantCount": entrants.len(),
        "entryEndsAt": t["entryEndsAt"],
        "prizePool": entrants.len() as i64 * TOURNAMENT_FEE,
        "entered": entrants.iter().any(|e| e.as_str() == Some(viewer)),
        "champion": champion_view,
        "myMatch": my_match,
        "decidedMatches": decided,
        "totalMatches": matches.len(),
    })
}

async fn tournament_state_response(
    state: &AppState,
    owner_key: &str,
    discord_id: &str,
    t: Option<&Value>,
) -> Response {
    let balance = read_user_balance(state, discord_id).await;
    let ops = my_ops(state, owner_key).await;
    let pending = pending_spend_total(&ops);
    wb_ok(json!({
        "balance": balance,
        "effectiveBalance": balance.map(|b| b - pending),
        "tournament": public_tournament_view(t, discord_id),
    }))
}

async fn load_current_tournament(state: &AppState) -> Option<Value> {
    wb_kv_get_json(state, NS_TOURNAMENT, "current").await
}

async fn tournament_get(state: Arc<AppState>, headers: HeaderMap) -> Response {
    let session = match discord_session(&state, &headers) {
        Ok(s) => s,
        Err(r) => return r,
    };
    if !enabled(&state) {
        return err(503, "economy_unavailable");
    }
    let owner_key = wb_owner_key(&session);
    let _guard = wb_user_lock("tournament").await;
    let t = load_current_tournament(&state).await;
    tournament_state_response(&state, &owner_key, &session.id, t.as_ref()).await
}

async fn tournament_post(
    state: Arc<AppState>,
    headers: HeaderMap,
    uri: Uri,
    body: Bytes,
) -> Response {
    if !wb_same_origin(&state, &headers, &uri) {
        return err(403, "bad_origin");
    }
    let session = match discord_session(&state, &headers) {
        Ok(s) => s,
        Err(r) => return r,
    };
    if !enabled(&state) {
        return err(503, "economy_unavailable");
    }
    let owner_key = wb_owner_key(&session);
    let discord_id = session.id.clone();
    let _guard = wb_user_lock("tournament").await;
    let Some(body_json) = wb_parse_body(&body) else {
        return err(400, "bad_json");
    };
    if body_json["action"].as_str() != Some("enter") {
        return err(400, "bad_action");
    }
    if my_station(&state, &owner_key).await != Some("arena") {
        return err(409, "not_at_arena");
    }
    if load_my_duel(&state, &owner_key).await.is_some() {
        return err(409, "session_active");
    }
    let now = now_ms();
    let mut t = load_current_tournament(&state).await;
    if let Some(existing) = &t {
        if existing["status"].as_str() != Some("entry") {
            return err(409, "tournament_closed");
        }
        let entrants = existing["entrants"].as_array().cloned().unwrap_or_default();
        if entrants
            .iter()
            .any(|e| e.as_str() == Some(discord_id.as_str()))
        {
            return tournament_state_response(&state, &owner_key, &discord_id, t.as_ref()).await;
        }
        if entrants.len() >= TOURNAMENT_MAX_ENTRANTS {
            return err(409, "tournament_full");
        }
    }
    let Some(mine) = effective_balance(&state, &owner_key, &discord_id).await else {
        return err(409, "insufficient_balance");
    };
    if mine < TOURNAMENT_FEE {
        return err(409, "insufficient_balance");
    }
    if t.is_none() {
        t = Some(json!({
            "id": format!("t-{now}"), "status": "entry", "createdAt": now,
            "entryEndsAt": now + TOURNAMENT_ENTRY_MS,
            "entrants": [], "matches": [], "champion": null,
            "prizePaid": false, "refundPaid": false, "closedAt": null,
        }));
    }
    let mut t = t.unwrap();
    let fee_op_id = format!("t-fee-{}-{}", t["id"].as_str().unwrap_or(""), discord_id);
    let Some(op) = build_op(
        "spend",
        &owner_key,
        &discord_id,
        TOURNAMENT_FEE,
        "arena_tournament_entry",
        Some(fee_op_id),
    ) else {
        return err(503, "economy_unavailable");
    };
    if !enqueue_op_once(&state, &op).await {
        return err(503, "economy_unavailable");
    }
    let mut entrants = t["entrants"].as_array().cloned().unwrap_or_default();
    entrants.push(json!(discord_id));
    t["entrants"] = Value::Array(entrants);
    // 満員時の締切・対戦表生成（closeEntryInner）は未実装（報告参照）
    let _ = wb_kv_set_json(&state, NS_TOURNAMENT, "current", &t).await;
    tournament_state_response(&state, &owner_key, &discord_id, Some(&t)).await
}

// ------------------------------------------------------------ casino-tournament
// 原本: web/app/api/worldbox/casino-tournament/route.ts
// 進行・スコア照合・賞金精算（advanceCasinoTournamentInner 等）は未実装。

fn public_casino_tournament_view(t: Option<&Value>, viewer: &str) -> Value {
    let Some(t) = t else {
        return json!({
            "status": "none", "fee": CASINO_TOURNAMENT_FEE,
            "maxEntrants": CASINO_TOURNAMENT_MAX_ENTRANTS, "entrantCount": 0,
            "entryEndsAt": null, "playEndsAt": null, "prizePool": 0,
            "entered": false, "myScore": null, "standings": [],
        });
    };
    let entrants = t["entrants"].as_array().cloned().unwrap_or_default();
    let scores = t["scores"].as_object().cloned().unwrap_or_default();
    let mut standings: Vec<Value> = entrants
        .iter()
        .map(|e| {
            let id = e.as_str().unwrap_or("");
            let score = scores.get(id).cloned().unwrap_or_else(|| json!({ "bet": 0, "payout": 0 }));
            json!({
                "discordId": id, "bet": score["bet"], "payout": score["payout"],
                "profit": score["payout"].as_i64().unwrap_or(0) - score["bet"].as_i64().unwrap_or(0),
                "you": id == viewer,
            })
        })
        .collect();
    standings.sort_by(|a, b| {
        b["profit"]
            .as_i64()
            .unwrap_or(0)
            .cmp(&a["profit"].as_i64().unwrap_or(0))
    });
    json!({
        "status": t["status"], "fee": CASINO_TOURNAMENT_FEE,
        "maxEntrants": CASINO_TOURNAMENT_MAX_ENTRANTS,
        "entrantCount": entrants.len(),
        "entryEndsAt": t["entryEndsAt"], "playEndsAt": t["playEndsAt"],
        "prizePool": entrants.len() as i64 * CASINO_TOURNAMENT_FEE,
        "entered": entrants.iter().any(|e| e.as_str() == Some(viewer)),
        "myScore": scores.get(viewer).cloned().unwrap_or(Value::Null),
        "standings": standings,
    })
}

async fn casino_tournament_state_response(
    state: &AppState,
    owner_key: &str,
    discord_id: &str,
    t: Option<&Value>,
) -> Response {
    let balance = read_user_balance(state, discord_id).await;
    let ops = my_ops(state, owner_key).await;
    let pending = pending_spend_total(&ops);
    wb_ok(json!({
        "balance": balance,
        "effectiveBalance": balance.map(|b| b - pending),
        "tournament": public_casino_tournament_view(t, discord_id),
    }))
}

async fn casino_tournament_get(state: Arc<AppState>, headers: HeaderMap) -> Response {
    let session = match discord_session(&state, &headers) {
        Ok(s) => s,
        Err(r) => return r,
    };
    if !enabled(&state) {
        return err(503, "economy_unavailable");
    }
    let owner_key = wb_owner_key(&session);
    let _guard = wb_user_lock("casino-tournament").await;
    let t = wb_kv_get_json(&state, NS_CASINO_TOURNAMENT, "current").await;
    casino_tournament_state_response(&state, &owner_key, &session.id, t.as_ref()).await
}

async fn casino_tournament_post(
    state: Arc<AppState>,
    headers: HeaderMap,
    uri: Uri,
    body: Bytes,
) -> Response {
    if !wb_same_origin(&state, &headers, &uri) {
        return err(403, "bad_origin");
    }
    let session = match discord_session(&state, &headers) {
        Ok(s) => s,
        Err(r) => return r,
    };
    if !enabled(&state) {
        return err(503, "economy_unavailable");
    }
    let owner_key = wb_owner_key(&session);
    let discord_id = session.id.clone();
    let _guard = wb_user_lock("casino-tournament").await;
    let Some(body_json) = wb_parse_body(&body) else {
        return err(400, "bad_json");
    };
    if body_json["action"].as_str() != Some("enter") {
        return err(400, "bad_action");
    }
    if my_station(&state, &owner_key).await != Some("casino") {
        return err(409, "not_at_casino");
    }
    let now = now_ms();
    let mut t = wb_kv_get_json(&state, NS_CASINO_TOURNAMENT, "current").await;
    if let Some(existing) = &t {
        if existing["status"].as_str() != Some("entry") {
            return err(409, "tournament_closed");
        }
        let entrants = existing["entrants"].as_array().cloned().unwrap_or_default();
        if entrants
            .iter()
            .any(|e| e.as_str() == Some(discord_id.as_str()))
        {
            return casino_tournament_state_response(&state, &owner_key, &discord_id, t.as_ref())
                .await;
        }
        if entrants.len() >= CASINO_TOURNAMENT_MAX_ENTRANTS {
            return err(409, "tournament_full");
        }
    }
    let Some(mine) = effective_balance(&state, &owner_key, &discord_id).await else {
        return err(409, "insufficient_balance");
    };
    if mine < CASINO_TOURNAMENT_FEE {
        return err(409, "insufficient_balance");
    }
    if t.is_none() {
        t = Some(json!({
            "id": format!("ct-{now}"), "status": "entry", "createdAt": now,
            "entryEndsAt": now + CASINO_TOURNAMENT_ENTRY_MS,
            "playEndsAt": now + CASINO_TOURNAMENT_ENTRY_MS + CASINO_TOURNAMENT_PLAY_MS,
            "playStartedAt": null, "entrants": [], "scores": {},
            "prizesPaid": false, "refundPaid": false, "closedAt": null,
        }));
    }
    let mut t = t.unwrap();
    let fee_op_id = format!("ct-fee-{}-{}", t["id"].as_str().unwrap_or(""), discord_id);
    let Some(op) = build_op(
        "spend",
        &owner_key,
        &discord_id,
        CASINO_TOURNAMENT_FEE,
        "casino_tournament_entry",
        Some(fee_op_id),
    ) else {
        return err(503, "economy_unavailable");
    };
    if !enqueue_op_once(&state, &op).await {
        return err(503, "economy_unavailable");
    }
    let mut entrants = t["entrants"].as_array().cloned().unwrap_or_default();
    entrants.push(json!(discord_id));
    t["entrants"] = Value::Array(entrants);
    let _ = wb_kv_set_json(&state, NS_CASINO_TOURNAMENT, "current", &t).await;
    casino_tournament_state_response(&state, &owner_key, &discord_id, Some(&t)).await
}

// ------------------------------------------------------------ casino
// 原本: web/app/api/worldbox/casino/route.ts
// GET の状態表示のみ実装。play / slot7 / double / blackjack のゲーム進行は
// casino-games.ts の抽選・セッション遷移（先払いオプの確定待ちを含む）に
// 依存するため本バッチでは未実装（報告参照）。

async fn casino_get(state: Arc<AppState>, headers: HeaderMap) -> Response {
    let session = match discord_session(&state, &headers) {
        Ok(s) => s,
        Err(r) => {
            // 原本: 401 は unauthorized、403 は discord_required
            let status = r.status();
            if status == StatusCode::FORBIDDEN {
                return err(403, "discord_required");
            }
            return r;
        }
    };
    let owner_key = wb_owner_key(&session);
    let _guard = wb_user_lock(&owner_key).await;
    if !enabled(&state) {
        return err(503, "economy_unavailable");
    }
    let Some(balance) = read_user_balance(&state, &session.id).await else {
        return err(503, "economy_unavailable");
    };
    let ops = my_ops(&state, &owner_key).await;
    let gamble_ops: Vec<Value> = ops
        .iter()
        .filter(|op| op["kind"].as_str() == Some("gamble"))
        .cloned()
        .collect();
    let session_json = wb_kv_get_json(&state, NS_CASINO, &format!("session:{owner_key}")).await;
    let user_state = wb_kv_get_json(&state, NS_CASINO, &format!("state:{owner_key}")).await;
    let user_state_view = json!({
        "kakuhen": user_state.as_ref().and_then(|u| u["kakuhen"].as_bool()).unwrap_or(false),
        "internalMode": user_state.as_ref().and_then(|u| u["internalMode"].as_bool()).unwrap_or(false),
    });
    wb_ok(json!({
        "balance": balance,
        "effectiveBalance": balance - pending_spend_total(&ops),
        "machine": Value::Null,
        "ops": gamble_ops,
        "session": session_json,
        "userState": user_state_view,
    }))
}

async fn casino_post(state: Arc<AppState>, headers: HeaderMap, uri: Uri, body: Bytes) -> Response {
    if !wb_same_origin(&state, &headers, &uri) {
        return err(403, "forbidden");
    }
    let session = match discord_session(&state, &headers) {
        Ok(s) => s,
        Err(r) => {
            if r.status() == StatusCode::FORBIDDEN {
                return err(403, "discord_required");
            }
            return r;
        }
    };
    let _owner_key = wb_owner_key(&session);
    let Some(_fields) = wb_parse_body(&body) else {
        return err(400, "invalid_request");
    };
    // ゲーム進行は未実装（報告参照）。原本の検証順序（認証→ボディ）まで。
    err(409, "economy_unavailable")
}

// ------------------------------------------------------------ racing
// 原本: web/app/api/worldbox/racing/route.ts
// レース生成（racing.ts / racing/horses.ts の決定的生成）と精算は
// 未実装。本バッチでは自分の馬券（worldbox_racing の mybets:<key>）の
// 読み取りと、bet アクションの検証入口まで（報告参照）。

async fn racing_get(state: Arc<AppState>, headers: HeaderMap) -> Response {
    let session = match discord_session(&state, &headers) {
        Ok(s) => s,
        Err(r) => {
            if r.status() == StatusCode::FORBIDDEN {
                return err(403, "discord_required");
            }
            return r;
        }
    };
    if !enabled(&state) {
        return err(503, "economy_unavailable");
    }
    let owner_key = wb_owner_key(&session);
    let _guard = wb_user_lock(&owner_key).await;
    let Some(balance) = read_user_balance(&state, &session.id).await else {
        return err(503, "economy_unavailable");
    };
    let my_bets = wb_kv_get_json(&state, NS_RACING, &format!("mybets:{owner_key}"))
        .await
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();
    wb_ok(json!({
        "balance": balance,
        "myBets": my_bets,
        "next": null,
        "running": null,
        "recent": [],
    }))
}

async fn racing_post(state: Arc<AppState>, headers: HeaderMap, uri: Uri, body: Bytes) -> Response {
    if !wb_same_origin(&state, &headers, &uri) {
        return err(403, "bad_origin");
    }
    let session = match discord_session(&state, &headers) {
        Ok(s) => s,
        Err(r) => {
            if r.status() == StatusCode::FORBIDDEN {
                return err(403, "discord_required");
            }
            return r;
        }
    };
    let Some(fields) = wb_parse_body(&body) else {
        return err(400, "invalid_request");
    };
    if fields["action"].as_str() != Some("bet") {
        return err(400, "invalid_action");
    }
    let _owner_key = wb_owner_key(&session);
    // レース生成・オッズ確定が未実装のため発走表なしでは受付できない
    err(409, "betting_closed")
}

// ------------------------------------------------------------ mobs
// 原本: web/app/api/worldbox/mobs/route.ts
// 配置生成（mapgen / instances のフロア生成）は他グループの lib 依存。
// 本バッチでは保存済み状態の読み取り（地表: キーの座標で矩形判定）と、
// 地表モブへの攻撃（保存済み状態がある個体のみ）を実装する。

async fn mobs_get(
    state: Arc<AppState>,
    headers: HeaderMap,
    query: HashMap<String, String>,
) -> Response {
    let Some(session) = wb_session(&state, &headers) else {
        return err(401, "unauthorized");
    };
    if !enabled(&state) {
        return err(503, "mobs_unavailable");
    }
    let owner_key = wb_owner_key(&session);
    let clamp_param = |name: &str, min: i64, max: i64, default: i64| -> i64 {
        query
            .get(name)
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(default)
            .clamp(min, max)
    };
    let x0 = clamp_param("x0", -lib::WORLD_COORD_LIMIT, lib::WORLD_COORD_LIMIT, 0);
    let y0 = clamp_param("y0", -lib::WORLD_COORD_LIMIT, lib::WORLD_COORD_LIMIT, 0);
    let x1 = clamp_param("x1", x0, (x0 + 127).min(lib::WORLD_COORD_LIMIT), x0);
    let y1 = clamp_param("y1", y0, (y0 + 127).min(lib::WORLD_COORD_LIMIT), y0);
    let now = now_ms();
    let space = query.get("space").cloned();
    let mut states = Map::new();
    for (key, raw) in wb_kv_list(&state, NS_MOBS).await {
        let Some(value) = raw.as_object().cloned() else {
            continue;
        };
        if let Some(dead_until) = value.get("deadUntil").and_then(|v| v.as_i64()) {
            if now >= dead_until {
                continue;
            }
        }
        match &space {
            Some(space) => {
                // インスタンス内は "<space>|" / "<space>#<partyKey>|" 前置キー
                if key.starts_with(&format!("{space}|")) || key.starts_with(&format!("{space}#")) {
                    states.insert(key, Value::Object(value));
                }
            }
            None => {
                if let Some((_, mx, my)) = lib::parse_mob_key(&key) {
                    if mx >= x0 && mx <= x1 && my >= y0 && my <= y1 {
                        states.insert(key, Value::Object(value));
                    }
                }
            }
        }
    }
    wb_ok(json!({
        "states": states,
        "selfId": lib::presence_id_for(&owner_key),
    }))
}

async fn mobs_post(state: Arc<AppState>, headers: HeaderMap, uri: Uri, body: Bytes) -> Response {
    if !wb_same_origin(&state, &headers, &uri) {
        return err(403, "forbidden");
    }
    let Some(session) = wb_session(&state, &headers) else {
        return err(401, "unauthorized");
    };
    if !enabled(&state) {
        return err(503, "mobs_unavailable");
    }
    let Some(fields) = wb_parse_body(&body) else {
        return err(400, "invalid_request");
    };
    let (Some(x), Some(y)) = (fields["x"].as_f64(), fields["y"].as_f64()) else {
        return err(400, "invalid_request");
    };
    if fields["action"].as_str() != Some("attack") {
        return err(400, "invalid_request");
    }
    let mob_id = fields["mobId"].as_str().unwrap_or("");
    let (x, y) = (x.floor() as i64, y.floor() as i64);
    let Some(max_hp) = lib::mob_hp(mob_id) else {
        return err(400, "unknown_mob");
    };
    if x.abs() > lib::WORLD_COORD_LIMIT || y.abs() > lib::WORLD_COORD_LIMIT {
        return err(400, "unknown_mob");
    }
    if fields["space"].is_string() {
        // インスタンス内の配置検証はフロア生成（g2）に依存するため未実装
        return err(409, "no_session");
    }
    let owner_key = wb_owner_key(&session);
    let now = now_ms();
    // 本人の位置（プレゼンス→報告位置→セーブ）。距離検証はアンカー基準の
    // 簡略版（原本は resolveMobPosition で申告タイルをリーシュ内採用）。
    let reported = match (fields["px"].as_f64(), fields["py"].as_f64()) {
        (Some(px), Some(py)) if px.is_finite() && py.is_finite() => Some((px, py)),
        _ => None,
    };
    let Some(pos) = actor_world_position(&state, &owner_key, reported).await else {
        return err(409, "position_unknown");
    };
    let dist = (pos.0.floor() as i64 - x)
        .abs()
        .max((pos.1.floor() as i64 - y).abs());
    if dist > 3 {
        return err(409, "too_far");
    }
    let key = lib::mob_key_of(mob_id, x, y);
    let profile = load_profile(&state, &owner_key).await;
    let attack_power = lib::player_attack(&profile) as f64
        * if profile["role"].as_str() == Some("blade") {
            lib::BLADE_ATTACK_MULT
        } else {
            1.0
        };
    let _guard = wb_user_lock(&format!("mob:{key}")).await;
    let raw = wb_kv_get_json(&state, NS_MOBS, &key).await;
    let mut hp = raw
        .as_ref()
        .and_then(|v| v["hp"].as_f64())
        .unwrap_or(max_hp as f64);
    if let Some(dead_until) = raw.as_ref().and_then(|v| v["deadUntil"].as_f64()) {
        if now < dead_until as i64 {
            return err(409, "already_dead");
        }
        hp = max_hp as f64;
    }
    let damage = attack_power.round().max(1.0);
    hp = (hp - damage).max(0.0);
    let dead = hp <= 0.0;
    let mut mob_state = raw.clone().unwrap_or_else(|| json!({}));
    mob_state["hp"] = json!(hp);
    if dead {
        // 再出現は原本 combat.ts の respawn（種別で変動）。一律 60 秒は近似。
        mob_state["deadUntil"] = json!(now + 60_000);
    }
    if !wb_kv_set_json(&state, NS_MOBS, &key, &mob_state).await {
        return err(500, "mobs_failed");
    }
    wb_ok(json!({
        "ok": true, "key": key, "hp": hp, "dead": dead,
        "damage": damage, "gained": {},
    }))
}

// ------------------------------------------------------------ vitals
// 原本: web/app/api/worldbox/vitals/route.ts
// sync の精算（空腹・毒・飢え）と set_bed / swim_rescue を実装する。
// damage（モブ接触）/ pvp / hazard は配置・プレゼンス解決に依存する
// 部分が大きいため、sync に統合される精算分のみ（報告参照）。

async fn vitals_post(state: Arc<AppState>, headers: HeaderMap, uri: Uri, body: Bytes) -> Response {
    if !wb_same_origin(&state, &headers, &uri) {
        return err(403, "forbidden");
    }
    let Some(session) = wb_session(&state, &headers) else {
        return err(401, "unauthorized");
    };
    if !enabled(&state) {
        return err(503, "vitals_unavailable");
    }
    let Some(data) = wb_parse_body(&body) else {
        return err(400, "invalid_request");
    };
    let owner_key = wb_owner_key(&session);
    let action = data["action"].as_str().unwrap_or("");
    let now = now_ms();
    let _guard = wb_user_lock(&owner_key).await;
    let mut profile = load_profile(&state, &owner_key).await;

    if action == "sync" {
        // バイタル精算（原本 settleVitals）: 空腹減少・毒 tick・飢え HP 減少
        let vital_at = profile["vitalAt"].as_i64().unwrap_or(0);
        let mut hunger = profile["hunger"].as_f64().unwrap_or(100.0);
        let mut hp = profile["hp"].as_f64().unwrap_or(100.0);
        let max_hp = lib::HP_MAX
            + if profile["role"].as_str() == Some("guard") {
                20.0
            } else {
                0.0
            };
        if vital_at > 0 {
            let elapsed_ms = (now - vital_at).clamp(0, lib::VITAL_SETTLE_CAP_MS);
            let elapsed_sec = elapsed_ms as f64 / 1000.0;
            // 活動クラス: 前回位置との平均速度（原本 activityForWindow）
            let cur = match (data["x"].as_f64(), data["y"].as_f64()) {
                (Some(cx), Some(cy)) => Some((cx, cy, data["space"].as_str().unwrap_or("world"))),
                _ => None,
            };
            let activity = match (
                profile["vitalX"].as_f64(),
                profile["vitalY"].as_f64(),
                profile["vitalSpace"].as_str(),
                cur,
            ) {
                (Some(px), Some(py), Some(ps), Some((cx, cy, cs)))
                    if ps == cs && elapsed_sec > 0.0 =>
                {
                    lib::classify_activity((cx - px).hypot(cy - py) / elapsed_sec)
                }
                _ => "idle",
            };
            hunger = (hunger - lib::hunger_drain_per_sec(activity) * elapsed_sec).max(0.0);
            if hunger <= 0.0 {
                hp = (hp - lib::STARVE_HP_PER_SEC * elapsed_sec).max(0.0);
            }
            if lib::is_poisoned(&profile, now) {
                let ticks = (elapsed_ms / lib::POISON_TICK_MS) as f64;
                hp = (hp - lib::POISON_DAMAGE * ticks).max(0.0);
            }
            // 期限切れの状態異常を落とす
            if let Some(status) = profile["status"].as_array_mut() {
                status.retain(|e| e["until"].as_i64().unwrap_or(0) > now);
            }
        }
        profile["hunger"] = json!(hunger);
        profile["hp"] = json!(hp.min(max_hp));
        profile["vitalAt"] = json!(now);
        if let (Some(cx), Some(cy)) = (data["x"].as_f64(), data["y"].as_f64()) {
            profile["vitalX"] = json!(cx);
            profile["vitalY"] = json!(cy);
            profile["vitalSpace"] = json!(data["space"].as_str().unwrap_or("world"));
        }
        let died = hp <= 0.0;
        if !store_profile(&state, &owner_key, &profile).await {
            return err(503, "store_failed");
        }
        let pending_teleport = profile["pendingTeleport"].clone();
        return wb_ok(json!({
            "ok": true, "hp": profile["hp"], "hunger": profile["hunger"],
            "maxHp": max_hp, "died": died,
            "status": profile["status"],
            "pendingTeleport": pending_teleport,
        }));
    }

    if action == "set_bed" {
        let (Some(x), Some(y)) = (data["x"].as_f64(), data["y"].as_f64()) else {
            return err(400, "invalid_request");
        };
        if x.abs() > lib::WORLD_COORD_LIMIT as f64 || y.abs() > lib::WORLD_COORD_LIMIT as f64 {
            return err(400, "invalid_request");
        }
        // ベッドの実在検証（tiles の override）は g2 担当 lib に依存する
        // ため、ここでは位置の近さだけを検証する（報告参照）。
        let reported = match (data["px"].as_f64(), data["py"].as_f64()) {
            (Some(px), Some(py)) => Some((px, py)),
            _ => None,
        };
        let Some(pos) = actor_world_position(&state, &owner_key, reported).await else {
            return err(409, "position_unknown");
        };
        if (pos.0 - x).hypot(pos.1 - y) > 3.0 {
            return err(409, "too_far");
        }
        profile["respawn"] = json!({ "x": x, "y": y });
        if !store_profile(&state, &owner_key, &profile).await {
            return err(503, "store_failed");
        }
        return wb_ok(json!({ "ok": true, "respawn": profile["respawn"] }));
    }

    if action == "swim_rescue" {
        // 泳ぎ疲れの救助: 最後の休憩地点（無ければ所属国の首都）へ戻し、
        // HP と空腹をリスポーン値にする簡略版（原本は配置検証を含む）
        profile["hp"] = json!(lib::RESPAWN_HP);
        profile["hunger"] = json!(lib::RESPAWN_HUNGER);
        profile["vitalAt"] = json!(now);
        if !store_profile(&state, &owner_key, &profile).await {
            return err(503, "store_failed");
        }
        return wb_ok(json!({ "ok": true, "hp": profile["hp"], "hunger": profile["hunger"] }));
    }

    if action == "damage" || action == "pvp" || action == "hazard" {
        // 配置・対象解決が他グループ lib に依存するため未実装（報告参照）
        return err(409, "position_unknown");
    }
    err(400, "invalid_action")
}

// ------------------------------------------------------------ ルート登録

pub fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/nations",
            get(|State(state): State<Arc<AppState>>, headers: HeaderMap| async move {
                nations_get(state, headers).await
            })
            .post(
                |State(state): State<Arc<AppState>>, headers: HeaderMap, uri: Uri, body: Bytes| async move {
                    nations_post(state, headers, uri, body).await
                },
            ),
        )
        .route(
            "/nation-settings",
            get(|State(state): State<Arc<AppState>>, headers: HeaderMap| async move {
                nation_settings_get(state, headers).await
            })
            .post(
                |State(state): State<Arc<AppState>>, headers: HeaderMap, uri: Uri, body: Bytes| async move {
                    nation_settings_post(state, headers, uri, body).await
                },
            ),
        )
        .route(
            "/union-settings",
            get(|State(state): State<Arc<AppState>>, headers: HeaderMap| async move {
                union_settings_get(state, headers).await
            })
            .post(
                |State(state): State<Arc<AppState>>, headers: HeaderMap, uri: Uri, body: Bytes| async move {
                    union_settings_post(state, headers, uri, body).await
                },
            ),
        )
        .route(
            "/union-goals",
            get(|State(state): State<Arc<AppState>>, headers: HeaderMap| async move {
                union_goals_get(state, headers).await
            }),
        )
        .route(
            "/roles",
            get(
                |State(state): State<Arc<AppState>>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>| async move {
                    roles_get(state, headers, q).await
                },
            )
            .post(
                |State(state): State<Arc<AppState>>, headers: HeaderMap, uri: Uri, body: Bytes| async move {
                    roles_post(state, headers, uri, body).await
                },
            ),
        )
        .route(
            "/party",
            get(
                |State(state): State<Arc<AppState>>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>| async move {
                    party_get(state, headers, q).await
                },
            )
            .post(
                |State(state): State<Arc<AppState>>, headers: HeaderMap, uri: Uri, body: Bytes| async move {
                    party_post(state, headers, uri, body).await
                },
            ),
        )
        .route(
            "/war",
            get(|State(state): State<Arc<AppState>>, headers: HeaderMap| async move {
                war_get(state, headers).await
            })
            .post(
                |State(state): State<Arc<AppState>>, headers: HeaderMap, uri: Uri, body: Bytes| async move {
                    war_post(state, headers, uri, body).await
                },
            ),
        )
        .route(
            "/pvp",
            get(|State(state): State<Arc<AppState>>, headers: HeaderMap| async move {
                pvp_get(state, headers).await
            })
            .post(
                |State(state): State<Arc<AppState>>, headers: HeaderMap, uri: Uri, body: Bytes| async move {
                    pvp_post(state, headers, uri, body).await
                },
            ),
        )
        .route(
            "/arena",
            get(|State(state): State<Arc<AppState>>, headers: HeaderMap| async move {
                arena_get(state, headers).await
            })
            .post(
                |State(state): State<Arc<AppState>>, headers: HeaderMap, uri: Uri, body: Bytes| async move {
                    arena_post(state, headers, uri, body).await
                },
            ),
        )
        .route(
            "/tournament",
            get(|State(state): State<Arc<AppState>>, headers: HeaderMap| async move {
                tournament_get(state, headers).await
            })
            .post(
                |State(state): State<Arc<AppState>>, headers: HeaderMap, uri: Uri, body: Bytes| async move {
                    tournament_post(state, headers, uri, body).await
                },
            ),
        )
        .route(
            "/casino",
            get(|State(state): State<Arc<AppState>>, headers: HeaderMap| async move {
                casino_get(state, headers).await
            })
            .post(
                |State(state): State<Arc<AppState>>, headers: HeaderMap, uri: Uri, body: Bytes| async move {
                    casino_post(state, headers, uri, body).await
                },
            ),
        )
        .route(
            "/casino-tournament",
            get(|State(state): State<Arc<AppState>>, headers: HeaderMap| async move {
                casino_tournament_get(state, headers).await
            })
            .post(
                |State(state): State<Arc<AppState>>, headers: HeaderMap, uri: Uri, body: Bytes| async move {
                    casino_tournament_post(state, headers, uri, body).await
                },
            ),
        )
        .route(
            "/racing",
            get(|State(state): State<Arc<AppState>>, headers: HeaderMap| async move {
                racing_get(state, headers).await
            })
            .post(
                |State(state): State<Arc<AppState>>, headers: HeaderMap, uri: Uri, body: Bytes| async move {
                    racing_post(state, headers, uri, body).await
                },
            ),
        )
        .route(
            "/mobs",
            get(
                |State(state): State<Arc<AppState>>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>| async move {
                    mobs_get(state, headers, q).await
                },
            )
            .post(
                |State(state): State<Arc<AppState>>, headers: HeaderMap, uri: Uri, body: Bytes| async move {
                    mobs_post(state, headers, uri, body).await
                },
            ),
        )
        .route(
            "/vitals",
            post(
                |State(state): State<Arc<AppState>>, headers: HeaderMap, uri: Uri, body: Bytes| async move {
                    vitals_post(state, headers, uri, body).await
                },
            ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::test_support::*;
    use axum::http::Method;

    const GUILD: &str = "111111111111111111";
    const OWNER: &str = "discord:424242424242424242";

    fn seed_guild_cache(state: &MockState) {
        state.kv_put(
            NS_AUTH,
            OWNER,
            json!({
                "fetchedAt": now_ms(),
                "guilds": [{
                    "id": GUILD, "name": "テスト鯖", "owner": true, "permissions": "8",
                }],
            }),
        );
    }

    fn seed_guild_station(state: &MockState) {
        // ロビーのギルドボード (24,15) の南隣 (24,16)
        state.kv_put(
            NS_PRESENCE,
            OWNER,
            json!({
                "name": "tester", "x": 24.5, "y": 16.5, "vx": 0, "vy": 0,
                "face": 1, "space": "lobby", "ts": now_ms(),
            }),
        );
    }

    fn seed_nation(state: &MockState) {
        state.kv_put(
            NS_NATIONS,
            "nations",
            json!({
                "v": 2,
                "nations": {
                    GUILD: {
                        "guildId": GUILD, "name": "テスト鯖", "color": "#e5484d",
                        "kingKey": OWNER, "capital": {"x": 512, "y": 512},
                        "createdAt": 1000,
                    }
                },
            }),
        );
        state.kv_put(
            NS_NATIONS,
            "members",
            json!({ OWNER: { "nationId": GUILD, "role": "king" } }),
        );
    }

    #[tokio::test]
    async fn nations_get_lists_seeded_nation() {
        let (app, state, cookie) = logged_in_app(None).await;
        seed_nation(&state);
        let (status, body) = call(
            app,
            Method::GET,
            "/api/worldbox/nations",
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["nations"][0]["guildId"], json!(GUILD));
        assert_eq!(body["me"]["role"], json!("king"));
        assert_eq!(body["loggedIn"], json!(true));
    }

    #[tokio::test]
    async fn nations_found_and_leave_flow() {
        let (app, state, cookie) = logged_in_app(None).await;
        seed_guild_cache(&state);
        seed_guild_station(&state);
        let (status, body) = call(
            app.clone(),
            Method::POST,
            "/api/worldbox/nations",
            Some(&cookie),
            Some(json!({ "action": "found", "guildId": GUILD })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "body={body}");
        assert_eq!(body["me"]["role"], json!("king"));
        let stored = state.kv_get(NS_NATIONS, "nations").unwrap();
        let stored: Value = serde_json::from_str(stored.as_str().unwrap()).unwrap();
        assert!(stored["nations"][GUILD].is_object());
        let (status, body) = call(
            app,
            Method::POST,
            "/api/worldbox/nations",
            Some(&cookie),
            Some(json!({ "action": "leave" })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "body={body}");
        assert_eq!(body["disbanded"], json!(true));
    }

    #[tokio::test]
    async fn nations_post_requires_station() {
        let (app, state, cookie) = logged_in_app(None).await;
        seed_guild_cache(&state);
        let (status, body) = call(
            app,
            Method::POST,
            "/api/worldbox/nations",
            Some(&cookie),
            Some(json!({ "action": "found", "guildId": GUILD })),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(body["error"], json!("not_at_guild_board"));
    }

    #[tokio::test]
    async fn nation_settings_tax_update() {
        let (app, state, cookie) = logged_in_app(None).await;
        seed_nation(&state);
        seed_guild_station(&state);
        let (status, body) = call(
            app.clone(),
            Method::GET,
            "/api/worldbox/nation-settings",
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["taxRate"], json!(0.05));
        let (status, body) = call(
            app,
            Method::POST,
            "/api/worldbox/nation-settings",
            Some(&cookie),
            Some(json!({ "action": "set_tax", "taxRate": 0.08 })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "body={body}");
        assert_eq!(body["taxRate"], json!(0.08));
        let stored = state.kv_get(NS_NATION_SETTINGS, GUILD).unwrap();
        let parsed: Value = serde_json::from_str(stored.as_str().unwrap()).unwrap();
        assert_eq!(parsed["taxRate"], json!(0.08));
    }

    #[tokio::test]
    async fn union_goals_empty_for_member() {
        let (app, state, cookie) = logged_in_app(None).await;
        seed_nation(&state);
        let (status, body) = call(
            app,
            Method::GET,
            "/api/worldbox/union-goals",
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["guildId"], json!(GUILD));
        assert_eq!(body["goals"][0]["target"], json!(40));
    }

    #[tokio::test]
    async fn roles_get_and_free_set_role() {
        let (app, state, cookie) = logged_in_app(None).await;
        seed_guild_station(&state);
        let (status, body) = call(
            app.clone(),
            Method::GET,
            "/api/worldbox/roles",
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["role"], json!("free"));
        let (status, body) = call(
            app,
            Method::POST,
            "/api/worldbox/roles",
            Some(&cookie),
            Some(json!({ "action": "set_role", "role": "blade" })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "body={body}");
        assert_eq!(body["role"], json!("blade"));
        assert_eq!(body["cost"], json!(0));
    }

    #[tokio::test]
    async fn war_get_empty() {
        let (app, state, cookie) = logged_in_app(None).await;
        seed_nation(&state);
        let (status, body) = call(app, Method::GET, "/api/worldbox/war", Some(&cookie), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["wars"], json!([]));
        assert_eq!(body["ranking"][0]["rank"], json!(1));
    }

    #[tokio::test]
    async fn unauthorized_requests() {
        let (app, _state, _cookie) = logged_in_app(None).await;
        // nations GET は原本でも公開（ゲストは国一覧のみ）なので対象外
        for path in [
            "/api/worldbox/union-goals",
            "/api/worldbox/mobs?x0=0&y0=0&x1=1&y1=1",
        ] {
            let (status, _) = call(app.clone(), Method::GET, path, None, None).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "path={path}");
        }
    }

    #[tokio::test]
    async fn vitals_sync_settles() {
        let (app, state, cookie) = logged_in_app(None).await;
        state.kv_put(
            NS_PROFILES,
            OWNER,
            json!({
                "coins": 100, "hunger": 100, "hp": 100, "status": [],
                "vitalAt": now_ms() - 60_000, "items": {}, "hotbar": [],
                "storage": [], "role": "free", "rolePicked": false,
                "mastery": {}, "skillAt": {}, "respawn": null, "restPoint": null,
                "lastDamageAt": 0, "deaths": 0, "stealActorAt": 0,
                "stealTargetAt": 0, "tauntUntil": 0, "reviveMark": null,
                "tentTier": 0, "enhance": {}, "toolHp": {},
                "spawnProtectedUntil": 0, "pendingTeleport": null,
            }),
        );
        let (status, body) = call(
            app,
            Method::POST,
            "/api/worldbox/vitals",
            Some(&cookie),
            Some(json!({ "action": "sync", "x": 10.0, "y": 10.0, "space": "world" })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "body={body}");
        let hunger = body["hunger"].as_f64().unwrap();
        assert!(hunger < 100.0 && hunger > 99.0, "hunger={hunger}");
    }

    #[tokio::test]
    async fn arena_get_state() {
        let (app, _state, cookie) = logged_in_app(None).await;
        let (status, body) =
            call(app, Method::GET, "/api/worldbox/arena", Some(&cookie), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["tiers"][0]["id"], json!("slime"));
        assert_eq!(body["session"], Value::Null);
    }
}
