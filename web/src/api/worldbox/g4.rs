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
//! - worldbox_pvp: "queue" / "duel:<id>" / "by-user:<key>"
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

use crate::api::worldbox::g3::online as online3;
use crate::api::worldbox::{
    wb_bot_api, wb_error, wb_kv_delete, wb_kv_get_json, wb_kv_get_string, wb_kv_list,
    wb_kv_set_json, wb_kv_set_string, wb_ok, wb_owner_key, wb_parse_body, wb_same_origin,
    wb_session, wb_user_lock,
};
use crate::db::bot_api::{unix_ms_now, BotApiFilter};
use crate::weblib::worldbox::g2::lobby::tables::LOBBY_OBJECTS;
use crate::weblib::worldbox::g3::bridge::{
    build_economy_op, BuildOpInput, ECONOMY_AMOUNT_MAX, GAMBLE_PAYOUT_MAX,
};
use crate::weblib::worldbox::g4 as lib;
use crate::weblib::worldbox::g4::casino as casino_lib;
use crate::weblib::worldbox::g4::combat as combat_lib;
use crate::weblib::worldbox::g4::racing as racing_lib;
use crate::weblib::worldbox::g4::tournament as tourney_lib;
use crate::weblib::worldbox::g4::vitals as vitals_lib;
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
// set_role / revive / skill / GET を実装する。revive は2段階ロック、
// skill は配置再計算（mobsInSpace）で対象を解決する。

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

// ------------------------------------------------------------ roles: 共通ヘルパー
// 原本: web/lib/worldbox/roles-online.ts / vitals.ts / mobs-online.ts。
// revive / skill / vitals / mobs で共有する位置解決・死亡記録・モブ状態。

const NS_WARP: &str = "worldbox_warp";
const NS_TILES: &str = "worldbox_tiles";
const DEATH_TTL_MS: i64 = 90_000;

/// 位置解決（原本 actorWorldPosition）: プレゼンス（同一 space）→
/// 申告 px/py → セーブ（同一 space）の順。
async fn actor_pos_in_space(
    state: &AppState,
    owner_key: &str,
    space: &str,
    reported: Option<(f64, f64)>,
) -> Option<(f64, f64)> {
    if let Some(p) = my_presence(state, owner_key).await {
        if p["space"].as_str() == Some(space) {
            if let (Some(x), Some(y)) = (p["x"].as_f64(), p["y"].as_f64()) {
                return Some((x, y));
            }
        }
    }
    if let Some((x, y)) = reported {
        if x.is_finite() && y.is_finite() {
            return Some((x, y));
        }
    }
    let save = wb_kv_get_json(state, "worldbox_save", owner_key).await?;
    if save["space"].as_str() == Some(space) {
        if let (Some(x), Some(y)) = (save["x"].as_f64(), save["y"].as_f64()) {
            return Some((x, y));
        }
    }
    None
}

/// 死亡記録の一覧（原本 listDeaths、TTL 90秒）。
async fn list_deaths(state: &AppState, now: i64) -> Vec<(String, Value)> {
    wb_kv_list(state, NS_DEATHS)
        .await
        .into_iter()
        .filter(|(_, raw)| raw.is_object() && now - raw["at"].as_i64().unwrap_or(0) <= DEATH_TTL_MS)
        .collect()
}

async fn record_death(
    state: &AppState,
    owner_key: &str,
    name: &str,
    space: &str,
    x: f64,
    y: f64,
    now: i64,
) -> bool {
    wb_kv_set_json(
        state,
        NS_DEATHS,
        owner_key,
        &json!({"name": name, "space": space, "x": x, "y": y, "at": now}),
    )
    .await
}

async fn clear_death(state: &AppState, owner_key: &str) -> bool {
    wb_kv_delete(state, NS_DEATHS, owner_key).await
}

async fn load_mob_state(state: &AppState, key: &str) -> Option<combat_lib::MobState> {
    let raw = wb_kv_get_json(state, NS_MOBS, key).await;
    combat_lib::parse_mob_state(raw.as_ref())
}

async fn store_mob_state(state: &AppState, key: &str, st: Option<&combat_lib::MobState>) -> bool {
    match st {
        Some(s) => wb_kv_set_json(state, NS_MOBS, key, &s.to_value()).await,
        None => wb_kv_delete(state, NS_MOBS, key).await,
    }
}

/// 熟練 XP を加減する（下限 0、原本 addMasteryXp の負数対応版）。
fn add_mastery(profile: &Value, role: &str, delta: i64) -> Value {
    if role == "free" || delta == 0 {
        return profile.clone();
    }
    let mut out = profile.clone();
    let cur = out["mastery"][role].as_i64().unwrap_or(0);
    let next = (cur + delta).max(0);
    if !out["mastery"].is_object() {
        out["mastery"] = json!({});
    }
    out["mastery"][role] = json!(next);
    out
}

/// ダンジョンセッションの読み書き（g2 api と同形式）。
async fn load_dungeon_session_typed(
    state: &AppState,
    floor1_space: &str,
    party_key: &str,
) -> Option<crate::weblib::worldbox::g2::instances::DungeonSession> {
    use crate::weblib::worldbox::g2::instances as inst_lib;
    let key = inst_lib::dungeon_session_key(floor1_space, party_key);
    let raw = wb_kv_get_string(state, NS_INSTANCES, &key)
        .await
        .map(Value::String);
    inst_lib::parse_dungeon_session(raw.as_ref(), party_key)
}

async fn store_dungeon_session_typed(
    state: &AppState,
    floor1_space: &str,
    session: &crate::weblib::worldbox::g2::instances::DungeonSession,
) -> bool {
    use crate::weblib::worldbox::g2::instances as inst_lib;
    let key = inst_lib::dungeon_session_key(floor1_space, &session.party_key);
    wb_kv_set_string(state, NS_INSTANCES, &key, &session.to_value().to_string()).await
}

/// 遺跡の個人状態（g2 api と同形式）。
async fn load_ruins_personal_typed(
    state: &AppState,
    space: &str,
    owner_key: &str,
) -> crate::weblib::worldbox::g2::instances::RuinsPersonal {
    use crate::weblib::worldbox::g2::instances as inst_lib;
    let key = format!("{space}#{owner_key}");
    let raw = wb_kv_get_string(state, NS_INSTANCES, &key)
        .await
        .map(Value::String);
    inst_lib::parse_ruins_personal(raw.as_ref(), &inst_lib::week_key_of(now_ms()))
}

async fn store_ruins_personal_typed(
    state: &AppState,
    space: &str,
    owner_key: &str,
    p: &crate::weblib::worldbox::g2::instances::RuinsPersonal,
) -> bool {
    let key = format!("{space}#{owner_key}");
    wb_kv_set_string(state, NS_INSTANCES, &key, &p.to_value().to_string()).await
}

/// 空間内のモブ配置1件（スキル・モブ攻撃の対象解決用）。
struct MobTarget {
    key: String,
    mob_id: String,
    def: &'static crate::weblib::worldbox::g4::mobs_data::MobDef,
    anchor_x: i64,
    anchor_y: i64,
    /// 実位置のアンカー（クライアント申告をリーシュ内で採用したもの）
    pos_x: i64,
    pos_y: i64,
    size: i64,
    is_boss: bool,
    is_key_holder: bool,
}

impl MobTarget {
    fn center(&self) -> (f64, f64) {
        (
            self.pos_x as f64 + self.size as f64 / 2.0,
            self.pos_y as f64 + self.size as f64 / 2.0,
        )
    }
}

/// ダンジョンのフロア1空間文字列。
fn dungeon_floor1_space(space: &str) -> Option<String> {
    use crate::weblib::worldbox::g2::instances as inst_lib;
    let r = inst_lib::parse_instance_space(space)?;
    if r.kind != "dungeon" {
        return None;
    }
    Some(inst_lib::make_instance_space(
        "dungeon",
        r.entrance_x,
        r.entrance_y,
        0,
    ))
}

/// 空間のモブ配置を列挙する（原本 mobsInSpace の配置側）。
/// ダンジョン/洞窟の雑魚配置は g2 lib が mobs を公開していないため
/// ダンジョンはボス・番人のみ、洞窟は空（既知の差分）。
async fn placed_mobs_in_space(state: &AppState, owner_key: &str, space: &str) -> Vec<MobTarget> {
    use crate::weblib::worldbox::g2::instances as inst_lib;
    use crate::weblib::worldbox::g2::mapgen::MAP_SEED;
    let mut out: Vec<MobTarget> = Vec::new();
    if space == "world" {
        return out; // 地表は呼び出し側が矩形で引く
    }
    if let Some(r) = inst_lib::parse_instance_space(space) {
        match r.kind.as_str() {
            "dungeon" => {
                let floor = inst_lib::build_dungeon_floor(
                    MAP_SEED as i64,
                    r.entrance_x,
                    r.entrance_y,
                    r.layer,
                );
                let party = load_party_of(state, owner_key).await;
                let party_key = lib::party_key_of(party.as_ref(), owner_key);
                let prefix = format!("{space}#{party_key}|");
                for (mob_id, x, y, is_boss, is_key_holder) in [
                    (
                        floor.boss.0.clone(),
                        floor.boss.1,
                        floor.boss.2,
                        true,
                        false,
                    ),
                    (
                        floor.key_holder.0.clone(),
                        floor.key_holder.1,
                        floor.key_holder.2,
                        false,
                        true,
                    ),
                ] {
                    if let Some(def) = crate::weblib::worldbox::g4::mobs_data::mob_by_id(&mob_id) {
                        out.push(MobTarget {
                            key: format!("{prefix}{}", combat_lib::mob_key_of(&mob_id, x, y)),
                            mob_id,
                            def,
                            anchor_x: x,
                            anchor_y: y,
                            pos_x: x,
                            pos_y: y,
                            size: def.size,
                            is_boss,
                            is_key_holder,
                        });
                    }
                }
            }
            "ruins" => {
                let personal = load_ruins_personal_typed(state, space, owner_key).await;
                for s in &personal.summons {
                    let (Some(mob_id), Some(x), Some(y)) =
                        (s["mobId"].as_str(), s["x"].as_i64(), s["y"].as_i64())
                    else {
                        continue;
                    };
                    if let Some(def) = crate::weblib::worldbox::g4::mobs_data::mob_by_id(mob_id) {
                        out.push(MobTarget {
                            key: format!("{space}|{}", combat_lib::mob_key_of(mob_id, x, y)),
                            mob_id: mob_id.to_string(),
                            def,
                            anchor_x: x,
                            anchor_y: y,
                            pos_x: x,
                            pos_y: y,
                            size: def.size,
                            is_boss: false,
                            is_key_holder: false,
                        });
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// 中心・半径でモブ対象を集める（原本 mobsInSpace）。
/// 地表は昼夜両方の配置を重複排除して結合する。
async fn mobs_in_space(
    state: &AppState,
    owner_key: &str,
    space: &str,
    center: (f64, f64),
    radius: f64,
    reported: &std::collections::HashMap<String, (f64, f64)>,
) -> Vec<MobTarget> {
    use crate::weblib::worldbox::g2::mapgen::MAP_SEED;
    if space != "world" {
        let placed = placed_mobs_in_space(state, owner_key, space).await;
        return placed
            .into_iter()
            .filter(|m| {
                let (cx, cy) = (m.anchor_x as f64 + 0.5, m.anchor_y as f64 + 0.5);
                (cx - center.0).hypot(cy - center.1) <= radius + m.size as f64
            })
            .collect();
    }
    let reach = radius + 4.0;
    let (x0, y0, x1, y1) = (
        (center.0 - reach).floor() as i64,
        (center.1 - reach).floor() as i64,
        (center.0 + reach).floor() as i64,
        (center.1 + reach).floor() as i64,
    );
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for night in [false, true] {
        for m in combat_lib::visible_mobs(MAP_SEED as i64, x0, y0, x1, y1, night) {
            let key = combat_lib::mob_key_of(m.mob_id, m.x, m.y);
            if !seen.insert(key.clone()) {
                continue;
            }
            let Some(def) = crate::weblib::worldbox::g4::mobs_data::mob_by_id(m.mob_id) else {
                continue;
            };
            let resolved = combat_lib::resolve_mob_position(
                m.mob_id,
                m.x,
                m.y,
                m.size,
                m.biome,
                reported.get(&key).copied(),
            );
            out.push(MobTarget {
                key,
                mob_id: m.mob_id.to_string(),
                def,
                anchor_x: m.x,
                anchor_y: m.y,
                pos_x: resolved.x,
                pos_y: resolved.y,
                size: m.size,
                is_boss: false,
                is_key_holder: false,
            });
        }
    }
    out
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
        let mut next = profile.clone();
        next["role"] = json!(role);
        next["rolePicked"] = json!(true);
        if cost == 0 {
            if !store_profile(&state, &owner_key, &next).await {
                return err(503, "store_failed");
            }
            return wb_ok(json!({"ok": true, "profile": next, "cost": 0}));
        }
        // 有料転職: Discord 必須 → 残高確認 → 先に保存 → submitEconomyOp
        // （原本 applyRoleChange + submitEconomyOp、失敗時は保存を戻す）
        if session.provider != crate::auth::session::AuthProvider::Discord {
            return err(403, "discord_required");
        }
        let discord_id = session.id.clone();
        let Some(balance) = read_user_balance(&state, &discord_id).await else {
            return err(503, "economy_unavailable");
        };
        if balance < cost {
            return err(409, "not_enough_coins");
        }
        let op_id = make_op_id();
        let Some(op) = casino_build_op(
            "spend",
            &owner_key,
            &discord_id,
            cost,
            "role_change",
            None,
            None,
            &op_id,
        ) else {
            return err(503, "economy_failed");
        };
        if !store_profile(&state, &owner_key, &next).await {
            return err(503, "store_failed");
        }
        match online3::submit_economy_op(&state, &op).await {
            online3::SubmitResult::Unavailable => {
                let _ = store_profile(&state, &owner_key, &profile).await;
                return err(503, "economy_failed");
            }
            online3::SubmitResult::Failed(_) => {
                let _ = store_profile(&state, &owner_key, &profile).await;
                return err(409, "economy_failed");
            }
            online3::SubmitResult::Pending(_) => {
                let settled =
                    online3::wait_for_op_done(&state, &owner_key, &op_id, Some(3_000)).await;
                if let Some(done) = &settled {
                    if done["status"].as_str() == Some("failed") {
                        let _ = store_profile(&state, &owner_key, &profile).await;
                        return err(409, "economy_failed");
                    }
                }
            }
            online3::SubmitResult::Done(_) => {}
        }
        return wb_ok(json!({"ok": true, "profile": next, "cost": cost}));
    }
    if action != "revive" && action != "skill" {
        return err(400, "invalid_request");
    }
    // revive / skill 共通: 空間と自分の位置を解決する（原本 actorPos）
    let space = fields["space"].as_str().unwrap_or("world").to_string();
    let reported = match (fields["px"].as_f64(), fields["py"].as_f64()) {
        (Some(x), Some(y)) => Some((x, y)),
        _ => None,
    };
    let Some(pos) = actor_pos_in_space(&state, &owner_key, &space, reported).await else {
        return err(409, "position_unknown");
    };
    let now = now_ms();
    if action == "revive" {
        return roles_revive(&state, &owner_key, &space, pos, now).await;
    }
    roles_skill(&state, &owner_key, &fields, &space, pos, now).await
}

/// 蘇生（原本 revive）: 薬師側で使用権を確保 → 対象側で回復を適用する
/// 2段階ロック。適用できなければ薬師側を取り消す。
async fn roles_revive(
    state: &AppState,
    owner_key: &str,
    space: &str,
    pos: (f64, f64),
    now: i64,
) -> Response {
    // Phase 1: 薬師ロック内
    let (target_key, target_rec, medic_next, prev_mark) = {
        let _guard = wb_user_lock(owner_key).await;
        let profile = load_profile(state, owner_key).await;
        if profile["role"].as_str() != Some("medic") {
            return err(409, "not_medic");
        }
        let mark = &profile["reviveMark"];
        if mark["space"].as_str() == Some(space)
            && now - mark["at"].as_i64().unwrap_or(0) < 30 * 60 * 1000
        {
            return err(409, "revive_used");
        }
        let deaths = list_deaths(state, now).await;
        let Some((tkey, trec)) = deaths.iter().find(|(k, rec)| {
            k != owner_key
                && rec["space"].as_str() == Some(space)
                && (rec["x"].as_f64().unwrap_or(0.0) - pos.0)
                    .hypot(rec["y"].as_f64().unwrap_or(0.0) - pos.1)
                    <= 2.5
        }) else {
            return err(409, "no_fallen");
        };
        let prev_mark = profile["reviveMark"].clone();
        let mut next = add_mastery(&profile, "medic", 10);
        next["reviveMark"] = json!({"space": space, "at": now});
        if !store_profile(state, owner_key, &next).await {
            return err(503, "store_failed");
        }
        (tkey.clone(), trec.clone(), next, prev_mark)
    };
    // Phase 2: 対象ロック内
    let applied = {
        let _guard = wb_user_lock(&target_key).await;
        let still_there = wb_kv_get_json(state, NS_DEATHS, &target_key)
            .await
            .map(|rec| now - rec["at"].as_i64().unwrap_or(0) <= DEATH_TTL_MS)
            .unwrap_or(false);
        if !still_there {
            false
        } else {
            let tprofile = load_profile(state, &target_key).await;
            let max_hp = crate::weblib::worldbox::g3::profile::max_hp_for(&tprofile);
            let cur_hp = tprofile["hp"].as_f64().unwrap_or(0.0);
            let mut tnext = tprofile.clone();
            tnext["hp"] = json!(cur_hp.max((max_hp * 0.3).floor()));
            tnext["pendingTeleport"] = json!({
                "space": target_rec["space"],
                "x": target_rec["x"],
                "y": target_rec["y"],
            });
            let stored = store_profile(state, &target_key, &tnext).await;
            if stored {
                clear_death(state, &target_key).await;
                // ダンジョン内死亡ならセッションの dead から外す（best-effort）
                let tsp = target_rec["space"].as_str().unwrap_or("");
                if let Some(floor1) = dungeon_floor1_space(tsp) {
                    let party = load_party_of(state, &target_key).await;
                    let pkey = lib::party_key_of(party.as_ref(), &target_key);
                    if let Some(mut ds) = load_dungeon_session_typed(state, &floor1, &pkey).await {
                        if ds.dead.iter().any(|k| k == &target_key) {
                            ds.dead.retain(|k| k != &target_key);
                            store_dungeon_session_typed(state, &floor1, &ds).await;
                        }
                    }
                }
            }
            stored
        }
    };
    if !applied {
        // 薬師側の取り消し: XP を戻し、自分が立てた mark のときだけ戻す
        let _guard = wb_user_lock(owner_key).await;
        let cur = load_profile(state, owner_key).await;
        let mut back = add_mastery(&cur, "medic", -10);
        if back["reviveMark"]["space"].as_str() == Some(space)
            && back["reviveMark"]["at"].as_i64() == Some(now)
        {
            back["reviveMark"] = prev_mark;
        }
        let _ = store_profile(state, owner_key, &back).await;
        return err(409, "no_fallen");
    }
    wb_ok(json!({
        "ok": true,
        "profile": medic_next,
        "revivedName": target_rec["name"],
    }))
}
/// 役職スキル（原本 skill）。検証・適用はユーザー単位ロック内で行い、
/// エラー経路では skillAt を保存しない（成功経路だけ storeProfile）。
#[allow(clippy::too_many_arguments)]
async fn roles_skill(
    state: &AppState,
    owner_key: &str,
    fields: &Value,
    space: &str,
    pos: (f64, f64),
    now: i64,
) -> Response {
    let _guard = wb_user_lock(owner_key).await;
    let profile = load_profile(state, owner_key).await;
    let skill_id = fields["skill"].as_str().unwrap_or("");
    let Some((_, fx, min_rank, _cd, radius, power)) = lib::skill_def(skill_id) else {
        return err(400, "invalid_request");
    };
    let role = profile["role"].as_str().unwrap_or("free").to_string();
    let rank = lib::mastery_rank_of(&profile, &role);
    let owned = lib::active_skill_for(&profile) == Some(skill_id);
    let is_taunt = skill_id == "taunt" && role == "guard";
    let is_porter = skill_id == "porter" && role == "teleporter";
    if !owned && !is_taunt && !is_porter {
        return err(409, "skill_locked");
    }
    if (is_taunt || is_porter) && rank < min_rank {
        return err(409, "skill_locked");
    }
    if lib::skill_cooldown_left(&profile, skill_id, now) > 0 {
        return err(409, "cooldown");
    }
    let tx = fields["tx"].as_f64().unwrap_or(pos.0);
    let ty = fields["ty"].as_f64().unwrap_or(pos.1);
    // クライアント申告のモブ現在位置（mobKey → (mx, my)、最大32件）
    let mut reported: std::collections::HashMap<String, (f64, f64)> =
        std::collections::HashMap::new();
    if let Some(mobs) = fields["mobs"].as_array() {
        for m in mobs.iter().take(32) {
            let (Some(mid), Some(x), Some(y), Some(mx), Some(my)) = (
                m["mobId"].as_str(),
                m["x"].as_i64(),
                m["y"].as_i64(),
                m["mx"].as_f64(),
                m["my"].as_f64(),
            ) else {
                continue;
            };
            if mx.is_finite()
                && my.is_finite()
                && mx.abs() <= 1_000_000.0
                && my.abs() <= 1_000_000.0
            {
                reported.insert(combat_lib::mob_key_of(mid, x, y), (mx, my));
            }
        }
    }
    let mut next = profile.clone();
    if !next["skillAt"].is_object() {
        next["skillAt"] = json!({});
    }
    next["skillAt"][skill_id] = json!(now);
    let mut rng_state = rng_seed();
    let mut rng = move || rng_next(&mut rng_state);

    match skill_id {
        "taunt" => {
            next["tauntUntil"] = json!(now + 5_000);
            next = add_mastery(&next, "guard", 2);
            if !store_profile(state, owner_key, &next).await {
                return err(503, "store_failed");
            }
            wb_ok(json!({
                "ok": true, "skill": skill_id, "profile": next, "results": [],
            }))
        }
        "porter" => {
            use crate::weblib::worldbox::g2::mapgen::{is_solid_map_tile, tile_at, MAP_SEED};
            use crate::weblib::worldbox::g2::tiles::tile_key;
            use crate::weblib::worldbox::g2::warp::{porter_in_range, UnionPorter};
            if space != "world" {
                return err(409, "not_in_world");
            }
            let nations_state = load_nations(state).await;
            let Some(membership) = nations_state.members.get(owner_key).cloned() else {
                return err(409, "not_in_union");
            };
            let guild_id = membership["nationId"].as_str().unwrap_or("").to_string();
            if guild_id.is_empty() {
                return err(409, "not_in_union");
            }
            let (gx, gy) = (tx.floor() as i64, ty.floor() as i64);
            let (my_tx, my_ty) = (pos.0.floor() as i64, pos.1.floor() as i64);
            if !porter_in_range(my_tx, my_ty, gx, gy) {
                return err(409, "too_far");
            }
            let ov_raw = wb_kv_get_json(state, NS_TILES, &tile_key(gx, gy)).await;
            let has_block = ov_raw
                .as_ref()
                .map(|v| v.get("block").map(|b| !b.is_null()).unwrap_or(false))
                .unwrap_or(false);
            if has_block || is_solid_map_tile(tile_at(gx, gy, MAP_SEED as i64)) {
                return err(409, "blocked_tile");
            }
            let porter = UnionPorter {
                x: gx,
                y: gy,
                by: owner_key.to_string(),
                at: now,
            };
            if !wb_kv_set_json(state, NS_WARP, &guild_id, &porter.to_value()).await {
                return err(503, "store_failed");
            }
            next = add_mastery(&next, "teleporter", 2);
            if !store_profile(state, owner_key, &next).await {
                return err(503, "store_failed");
            }
            wb_ok(json!({
                "ok": true, "skill": skill_id, "fx": fx,
                "cx": gx as f64 + 0.5, "cy": gy as f64 + 0.5,
                "profile": next, "results": [], "porter": porter.to_value(),
            }))
        }
        "heal_zone" => {
            let max_hp = crate::weblib::worldbox::g3::profile::max_hp_for(&next);
            let cur_hp = next["hp"].as_f64().unwrap_or(0.0);
            next["hp"] = json!((cur_hp + power).min(max_hp));
            next = add_mastery(&next, "medic", 2);
            if !store_profile(state, owner_key, &next).await {
                return err(503, "store_failed");
            }
            // 半径内の味方を1人ずつ相手のロックで回復する
            let mut healed = 1;
            let allies = online3::list_presence_with_owners(state).await;
            for (ally_key, entry) in allies {
                if ally_key == owner_key || entry["space"].as_str() != Some(space) {
                    continue;
                }
                let (ax, ay) = (
                    entry["x"].as_f64().unwrap_or(0.0),
                    entry["y"].as_f64().unwrap_or(0.0),
                );
                if (ax - pos.0).hypot(ay - pos.1) > radius {
                    continue;
                }
                let _ally_guard = wb_user_lock(&ally_key).await;
                let ally = load_profile(state, &ally_key).await;
                let ally_hp = ally["hp"].as_f64().unwrap_or(0.0);
                if ally_hp <= 0.0 {
                    continue;
                }
                let ally_max = crate::weblib::worldbox::g3::profile::max_hp_for(&ally);
                let mut ally_next = ally.clone();
                ally_next["hp"] = json!((ally_hp + power).min(ally_max));
                if store_profile(state, &ally_key, &ally_next).await {
                    healed += 1;
                }
            }
            wb_ok(json!({
                "ok": true, "skill": "heal_zone", "profile": next,
                "results": [], "healedCount": healed,
            }))
        }
        _ => {
            // 攻撃系スキル
            let base_attack = lib::player_attack(&profile) as f64
                * if role == "blade" {
                    lib::BLADE_ATTACK_MULT
                } else {
                    1.0
                };
            let (cx, cy, targets): (f64, f64, Vec<MobTarget>) = match skill_id {
                "sweep" | "whirlwind" => {
                    let gathered =
                        mobs_in_space(state, owner_key, space, pos, radius + 2.0 + 13.0, &reported)
                            .await;
                    let targets: Vec<MobTarget> = gathered
                        .into_iter()
                        .filter(|m| {
                            let (mcx, mcy) = m.center();
                            (mcx - pos.0).hypot(mcy - pos.1) <= radius + m.size as f64 * 0.5
                        })
                        .collect();
                    (pos.0, pos.1, targets)
                }
                "ice_lance" | "thunder_strike" => {
                    let (tap_limit, gather_r) = if skill_id == "ice_lance" {
                        (4.5, 3.0)
                    } else {
                        (5.5, 3.0)
                    };
                    if (tx - pos.0).hypot(ty - pos.1) > tap_limit + 1.5 {
                        return err(409, "too_far");
                    }
                    let gathered = mobs_in_space(
                        state,
                        owner_key,
                        space,
                        (tx, ty),
                        gather_r + 13.0,
                        &reported,
                    )
                    .await;
                    let mut sorted: Vec<MobTarget> = gathered
                        .into_iter()
                        .filter(|m| {
                            let (mcx, mcy) = m.center();
                            (mcx - tx).hypot(mcy - ty) <= 3.5
                        })
                        .collect();
                    sorted.sort_by(|a, b| {
                        let (ax, ay) = a.center();
                        let (bx, by) = b.center();
                        (ax - tx)
                            .hypot(ay - ty)
                            .partial_cmp(&(bx - tx).hypot(by - ty))
                            .unwrap_or(std::cmp::Ordering::Equal)
                    });
                    match sorted.into_iter().next() {
                        Some(primary) => {
                            let c = primary.center();
                            (c.0, c.1, vec![primary])
                        }
                        None => return err(409, "no_target"),
                    }
                }
                "fireball" => {
                    if (tx - pos.0).hypot(ty - pos.1) > 5.5 + 1.5 {
                        return err(409, "too_far");
                    }
                    let gathered =
                        mobs_in_space(state, owner_key, space, (tx, ty), 3.0 + 13.0, &reported)
                            .await;
                    let mut sorted: Vec<MobTarget> = gathered
                        .into_iter()
                        .filter(|m| {
                            let (mcx, mcy) = m.center();
                            (mcx - tx).hypot(mcy - ty) <= 3.5
                        })
                        .collect();
                    sorted.sort_by(|a, b| {
                        let (ax, ay) = a.center();
                        let (bx, by) = b.center();
                        (ax - tx)
                            .hypot(ay - ty)
                            .partial_cmp(&(bx - tx).hypot(by - ty))
                            .unwrap_or(std::cmp::Ordering::Equal)
                    });
                    let Some(primary) = sorted.into_iter().next() else {
                        return err(409, "no_target");
                    };
                    let pc = primary.center();
                    let splash =
                        mobs_in_space(state, owner_key, space, pc, radius + 1.5 + 13.0, &reported)
                            .await;
                    let mut targets: Vec<MobTarget> = splash
                        .into_iter()
                        .filter(|m| {
                            let (mcx, mcy) = m.center();
                            (mcx - pc.0).hypot(mcy - pc.1) <= radius + m.size as f64 * 0.5
                        })
                        .collect();
                    if !targets.iter().any(|m| m.key == primary.key) {
                        targets.insert(0, primary);
                    }
                    (pc.0, pc.1, targets)
                }
                _ => {
                    // meteor / arrow_rain / poison_field: タップ地点中心
                    if (tx - pos.0).hypot(ty - pos.1) > 6.5 {
                        return err(409, "too_far");
                    }
                    let gathered =
                        mobs_in_space(state, owner_key, space, (tx, ty), radius + 13.0, &reported)
                            .await;
                    let targets: Vec<MobTarget> = gathered
                        .into_iter()
                        .filter(|m| {
                            let (mcx, mcy) = m.center();
                            (mcx - tx).hypot(mcy - ty) <= radius + m.size as f64 * 0.5
                        })
                        .collect();
                    if targets.is_empty() {
                        return err(409, "no_target");
                    }
                    (tx, ty, targets)
                }
            };
            // ダンジョンのフロアボスは技の対象にしない
            let targets: Vec<MobTarget> = targets.into_iter().filter(|m| !m.is_boss).collect();
            if targets.is_empty() {
                return err(409, "no_target");
            }
            // ダンジョンでは HP スケール適用
            let hp_scale = if space.starts_with("dungeon:") {
                let party = load_party_of(state, owner_key).await;
                let pkey = lib::party_key_of(party.as_ref(), owner_key);
                let session_size = match dungeon_floor1_space(space) {
                    Some(f1) => load_dungeon_session_typed(state, &f1, &pkey)
                        .await
                        .map(|ds| ds.size),
                    None => None,
                };
                let party_size = session_size.unwrap_or_else(|| {
                    party
                        .as_ref()
                        .and_then(|p| p["members"].as_array().map(|a| a.len() as i64))
                        .unwrap_or(1)
                });
                crate::weblib::worldbox::g2::instances::dungeon_hp_scale(party_size)
            } else {
                1.0
            };
            let mut results: Vec<Value> = Vec::new();
            let mut gained = std::collections::BTreeMap::new();
            let mut any_kill = false;
            for target in &targets {
                let _mob_guard = wb_user_lock(&format!("mob:{}", target.key)).await;
                let eff_def;
                let def_ref = if (hp_scale - 1.0).abs() > f64::EPSILON {
                    let mut d = *target.def;
                    d.hp = ((target.def.hp as f64 * hp_scale).round() as i64).max(1);
                    eff_def = d;
                    &eff_def
                } else {
                    target.def
                };
                let mstate = load_mob_state(state, &target.key).await;
                let outcome = combat_lib::apply_mob_attack(
                    def_ref,
                    mstate.as_ref(),
                    base_attack * power,
                    now,
                    &mut rng,
                    Some(&target.key),
                    None,
                );
                let Ok(outcome) = outcome else {
                    continue;
                };
                let mut st = outcome.state.clone();
                if skill_id == "ice_lance" && !outcome.dead {
                    st.frozen_until = Some(now + 3_000);
                }
                if !store_mob_state(state, &target.key, Some(&st)).await {
                    return err(503, "store_failed");
                }
                if outcome.dead {
                    any_kill = true;
                    if target.is_key_holder {
                        *gained.entry("dungeon_key".to_string()).or_insert(0) += 1;
                    }
                    for (item, n) in &outcome.gained {
                        *gained.entry(item.clone()).or_insert(0) += n;
                    }
                    // 遺跡の召喚モブは個人状態から除く
                    if space.starts_with("ruins:") {
                        let mut personal = load_ruins_personal_typed(state, space, owner_key).await;
                        let before = personal.summons.len();
                        personal.summons.retain(|s| {
                            !(s["mobId"].as_str() == Some(target.mob_id.as_str())
                                && s["x"].as_i64() == Some(target.anchor_x)
                                && s["y"].as_i64() == Some(target.anchor_y))
                        });
                        if personal.summons.len() != before
                            && !store_ruins_personal_typed(state, space, owner_key, &personal).await
                        {
                            return err(503, "store_failed");
                        }
                    }
                }
                results.push(json!({
                    "key": target.key, "hp": outcome.hp, "dead": outcome.dead,
                }));
            }
            if results.is_empty() {
                return err(409, "no_target");
            }
            for (item, n) in &gained {
                next = crate::weblib::worldbox::g3::profile::add_item(&next, item, *n);
            }
            if any_kill && role != "free" {
                next = add_mastery(&next, &role, 3);
            }
            if !store_profile(state, owner_key, &next).await {
                return err(503, "store_failed");
            }
            let gained_json = Value::Object(
                gained
                    .iter()
                    .map(|(k, v)| (k.clone(), json!(v)))
                    .collect::<Map<String, Value>>(),
            );
            wb_ok(json!({
                "ok": true, "skill": skill_id, "fx": fx, "cx": cx, "cy": cy,
                "results": results, "gained": gained_json, "profile": next,
            }))
        }
    }
}
// ------------------------------------------------------------ party
// 原本: web/app/api/worldbox/party/route.ts
// 入口は maplogic の structuresForChunk で生成される dungeon_entrance
// 構造そのもので検証する（weblib g4::maplogic、範囲 5）。

/// 近くのダンジョン入口構造の座標（原本 dungeonEntranceNear、範囲 5）。
fn party_entrance_near(pos: (f64, f64)) -> Option<(i64, i64)> {
    crate::weblib::worldbox::g4::maplogic::dungeon_entrance_near(pos.0, pos.1, 5.0)
        .map(|st| (st.x, st.y))
}

/// ダンジョン退出時の入口前テレポート予約（原本 queueDungeonExitTeleport）。
/// 対象のセーブが同じ入口のダンジョン内を指していて、予約が無ければ
/// pendingTeleport を立てる（best-effort、vitals の sync が配送する）。
async fn queue_dungeon_exit_teleport(state: &AppState, target_key: &str, entrance: &Value) {
    let (ex, ey) = (
        entrance["x"].as_i64().unwrap_or(0),
        entrance["y"].as_i64().unwrap_or(0),
    );
    let Some(sv) = load_save_typed(state, target_key).await else {
        return;
    };
    if !sv.space.starts_with(&format!("dungeon:{ex},{ey}:")) {
        return;
    }
    let _guard = wb_user_lock(target_key).await;
    let profile = load_profile(state, target_key).await;
    if !profile["pendingTeleport"].is_null() {
        return;
    }
    let dest = sv
        .world_return
        .map(|p| (p.x, p.y))
        .unwrap_or((ex as f64 + 0.5, ey as f64 + 0.5));
    let mut next = profile.clone();
    next["pendingTeleport"] = json!({"space": "world", "x": dest.0, "y": dest.1});
    let _ = store_profile(state, target_key, &next).await;
}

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
            let (px, py) = (
                p["x"].as_f64().unwrap_or(0.0),
                p["y"].as_f64().unwrap_or(0.0),
            );
            let Some((ex, ey)) = party_entrance_near((px, py)) else {
                return err(409, "not_at_entrance");
            };
            if let Some(existing) = load_party_of(&state, &owner_key).await {
                return wb_ok(json!({ "ok": true, "party": party_view(Some(&existing)) }));
            }
            let entrance = json!({ "x": ex, "y": ey });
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
            // ダンジョンセッションの後始末（原本 settleDungeonSessionOnLeave）
            let entrance = party["entrance"].clone();
            let floor1 = format!(
                "dungeon:{},{}:0",
                entrance["x"].as_i64().unwrap_or(0),
                entrance["y"].as_i64().unwrap_or(0)
            );
            let disbanded = party["leaderKey"].as_str() == Some(owner_key.as_str());
            let mut leave_targets: Vec<String> = Vec::new();
            if let Some(mut ds) =
                load_dungeon_session(&state, &floor1, party["id"].as_str().unwrap_or("")).await
            {
                let members: Vec<String> = ds["members"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|m| m.as_str().map(|s| s.to_string()))
                    .collect();
                let in_session = members.iter().any(|m| m == &owner_key);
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
                // テレポート予約の対象: 解散時は中にいる全員（departed/dead
                // を除く）、通常退出は退出者本人（dead でないとき）
                let departed_now: Vec<String> = ds["departed"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|d| d.as_str().map(|s| s.to_string()))
                    .collect();
                let dead_now: Vec<String> = ds["dead"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|d| d.as_str().map(|s| s.to_string()))
                    .collect();
                if disbanded {
                    leave_targets = members
                        .iter()
                        .filter(|m| !departed_now.contains(m) && !dead_now.contains(m))
                        .cloned()
                        .collect();
                } else if in_session && !dead_now.contains(&owner_key) {
                    leave_targets = vec![owner_key.clone()];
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
            for target in &leave_targets {
                queue_dungeon_exit_teleport(&state, target, &entrance).await;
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
            let (px, py) = (
                p["x"].as_f64().unwrap_or(0.0),
                p["y"].as_f64().unwrap_or(0.0),
            );
            let Some((ex, ey)) = party_entrance_near((px, py)) else {
                return err(409, "not_at_entrance");
            };
            let entrance = json!({ "x": ex, "y": ey });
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
                // Discord イベント通知（原本 war route の enqueueUnionDiscordEvent）
                let war_id = war["id"].as_str().unwrap_or("").to_string();
                let atk_name = attacker["name"].as_str().unwrap_or("");
                let def_name = defender["name"].as_str().unwrap_or("");
                online3::enqueue_union_discord_event(
                    &state,
                    Some(target_id),
                    "戦争宣言",
                    &format!("{atk_name} から宣戦布告されました"),
                    Some(format!("war-dec-def-{war_id}")),
                )
                .await;
                online3::enqueue_union_discord_event(
                    &state,
                    Some(&my_nation_id),
                    "戦争宣言",
                    &format!("{def_name} へ宣戦布告しました"),
                    Some(format!("war-dec-atk-{war_id}")),
                )
                .await;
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
                // Discord イベント通知（防衛国へ。repair では送らない）
                if is_attack {
                    let atk_id = war["attackerId"].as_str().unwrap_or("");
                    let atk_name = nations_state
                        .nations
                        .get(atk_id)
                        .and_then(|n| n["name"].as_str())
                        .unwrap_or("");
                    let def_name = defender["name"].as_str().unwrap_or("");
                    if destroyed {
                        online3::enqueue_union_discord_event(
                            &state,
                            Some(&defender_id),
                            "国崩壊",
                            &format!("{atk_name} によりマークが破壊されました"),
                            Some(format!("war-end-def-{war_id}")),
                        )
                        .await;
                        online3::enqueue_union_discord_event(
                            &state,
                            Some(atk_id),
                            "戦争勝利",
                            &format!("{def_name} のマークを破壊しました"),
                            Some(format!("war-end-atk-{war_id}")),
                        )
                        .await;
                    } else {
                        let mark_hp = updated["markHp"].as_i64().unwrap_or(0);
                        let mark_max = updated["markMax"].as_i64().unwrap_or(0);
                        online3::enqueue_union_discord_event(
                            &state,
                            Some(&defender_id),
                            "防衛警報",
                            &format!("{atk_name} がマークを攻撃（残り {mark_hp}/{mark_max}）"),
                            Some(format!("war-atk-{war_id}-{mark_hp}-{now}")),
                        )
                        .await;
                    }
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
/// 原本 PVP_DUEL_TTL_MS（pvp-online.ts）。
const PVP_DUEL_TTL_MS: i64 = 10 * 60 * 1000;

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
    let duel_id = wb_kv_get_string(state, NS_PVP, &format!("by-user:{owner_key}")).await?;
    let duel_id = duel_id.trim_matches('"').to_string();
    let duel = wb_kv_get_json(state, NS_PVP, &format!("duel:{duel_id}")).await?;
    // 原本 loadPvpDuel: 期限切れの決闘は索引ごと消して null
    if now_ms() - duel["startedAt"].as_i64().unwrap_or(0) > PVP_DUEL_TTL_MS {
        clear_duel(state, &duel).await;
        return None;
    }
    Some(duel)
}

/// ID 指定で決闘を読む（期限切れは掃除して None）。
async fn load_duel_by_id(state: &AppState, duel_id: &str) -> Option<Value> {
    let duel = wb_kv_get_json(state, NS_PVP, &format!("duel:{duel_id}")).await?;
    if now_ms() - duel["startedAt"].as_i64().unwrap_or(0) > PVP_DUEL_TTL_MS {
        clear_duel(state, &duel).await;
        return None;
    }
    Some(duel)
}

async fn save_duel(state: &AppState, duel: &Value) {
    let id = duel["id"].as_str().unwrap_or("");
    let _ = wb_kv_set_json(state, NS_PVP, &format!("duel:{id}"), duel).await;
    if let Some(players) = duel["players"].as_array() {
        for p in players {
            let key = format!("by-user:{}", p["ownerKey"].as_str().unwrap_or(""));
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
                &format!("by-user:{}", p["ownerKey"].as_str().unwrap_or("")),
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

/// 決闘の決着: 勝者へ賞金オプ（決定的 ID）。大会対戦は賞金の代わりに
/// 大会側へ進行を返す（原本 finishPvpDuel → advanceTournamentMatch、
/// clearPvpDuel より前。失敗しても決闘の決着は壊さない）。
async fn finish_duel(state: &AppState, duel: &Value, winner: usize) {
    let Some(player) = duel["players"].get(winner) else {
        return;
    };
    if let Some(t) = duel.get("tournament").filter(|t| !t.is_null()) {
        let tournament_id = t["tournamentId"].as_str().unwrap_or("");
        let match_id = t["matchId"].as_str().unwrap_or("");
        let winner_id = player["discordId"].as_str().unwrap_or("");
        if !tournament_id.is_empty() && !match_id.is_empty() && !winner_id.is_empty() {
            tourney_advance_match(state, tournament_id, match_id, winner_id).await;
        }
        return;
    }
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
// 募集（enter）と lazy 進行・精算は下の tournament 節（weblib の
// 状態遷移を使う）で実装する。

const TOURNAMENT_FEE: i64 = 200;
const TOURNAMENT_MAX_ENTRANTS: usize = 8;
const CASINO_TOURNAMENT_FEE: i64 = 200;
const CASINO_TOURNAMENT_MAX_ENTRANTS: usize = 16;

// ------------------------------------------------------------ tournament
// 原本: web/app/api/worldbox/tournament/route.ts + tournament-online.ts。
// 進行は lazy: 読み込みのたびに closeEntryInner → settleExpiredMatchesInner
// → payChampionPrizeInner を進める。純粋な状態遷移は weblib tournament。

/// 参加費オプの状態（無ければ unknown）。
async fn tourney_fee_status(state: &AppState, op_id: &str, discord_id: &str) -> &'static str {
    let user_key = format!("discord:{discord_id}");
    match online3::find_economy_op(state, &user_key, op_id).await {
        None => "unknown",
        Some(op) => match op["status"].as_str() {
            Some("done") => "done",
            Some("failed") => "failed",
            _ => "pending",
        },
    }
}

/// earn オプを決定的 ID で一度だけ積む（原本 enqueueEconomyOpOnce）。
async fn tourney_enqueue_earn_once(
    state: &AppState,
    user_key: &str,
    discord_id: &str,
    amount: i64,
    reason: &str,
    op_id: &str,
) -> bool {
    if online3::find_economy_op(state, user_key, op_id)
        .await
        .is_some()
    {
        return true;
    }
    let Some(op) = casino_build_op(
        "earn", user_key, discord_id, amount, reason, None, None, op_id,
    ) else {
        return false;
    };
    !matches!(
        online3::submit_economy_op(state, &op).await,
        online3::SubmitResult::Unavailable
    )
}

/// 大会決闘を1件作る（原本 createTournamentDuel、state は fighting で開始）。
async fn tourney_create_duel(state: &AppState, t: &Value, m: &Value, now: i64) -> Option<Value> {
    let a = m["a"].as_str()?;
    let b = m["b"].as_str()?;
    let a_key = format!("discord:{a}");
    let b_key = format!("discord:{b}");
    let a_profile = load_profile(state, &a_key).await;
    let b_profile = load_profile(state, &b_key).await;
    let code = format!(
        "{}-{}-{}",
        &a[a.len().saturating_sub(6)..],
        &b[b.len().saturating_sub(6)..],
        now
    );
    let duel = json!({
        "kind": "pvp",
        "id": format!("pvp-{a}-{b}-{now}"),
        "code": code,
        "players": [
            { "ownerKey": a_key, "discordId": a, "attack": lib::player_attack(&a_profile) },
            { "ownerKey": b_key, "discordId": b, "attack": lib::player_attack(&b_profile) },
        ],
        "hp": [100, 100], "guarding": [false, false],
        "turn": 0, "turnNo": 0, "state": "fighting",
        "feeOpIds": [
            format!("pvp-fee-{code}-{a}"),
            format!("pvp-fee-{code}-{b}"),
        ],
        "startedAt": now, "log": [],
        "tournament": { "tournamentId": t["id"], "matchId": m["id"] },
    });
    save_duel(state, &duel).await;
    Some(duel)
}

/// 対戦可能な試合に決闘を割り当てる（原本 startReadyMatchesInner）。
async fn tourney_start_ready_matches(state: &AppState, t: &mut Value, now: i64) -> bool {
    let mut changed = false;
    for m in tourney_lib::ready_matches(t) {
        let (Some(a), Some(b)) = (m["a"].as_str(), m["b"].as_str()) else {
            continue;
        };
        let a_key = format!("discord:{a}");
        let b_key = format!("discord:{b}");
        if load_my_duel(state, &a_key).await.is_some()
            || load_my_duel(state, &b_key).await.is_some()
        {
            continue;
        }
        let Some(duel) = tourney_create_duel(state, t, &m, now).await else {
            continue;
        };
        let duel_id = duel["id"].as_str().unwrap_or("").to_string();
        if let Some(matches) = t["matches"].as_array_mut() {
            for mm in matches.iter_mut() {
                if mm["id"] == m["id"] {
                    mm["state"] = json!("dueling");
                    mm["duelId"] = json!(duel_id);
                }
            }
        }
        changed = true;
    }
    changed
}

/// 決闘が消えた（期限切れ）試合を不戦勝で進める（原本 settleExpiredMatchesInner）。
async fn tourney_settle_expired(state: &AppState, t: &mut Value, now: i64) -> bool {
    let mut changed = false;
    let dueling: Vec<Value> = t["matches"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|m| m["state"].as_str() == Some("dueling") && m["duelId"].is_string())
        .collect();
    for m in dueling {
        let duel_id = m["duelId"].as_str().unwrap_or("");
        if load_duel_by_id(state, duel_id).await.is_some() {
            continue;
        }
        if let Some(winner) = tourney_lib::timeout_winner(t, &m) {
            if let Some(next) =
                tourney_lib::advance_match(t, m["id"].as_str().unwrap_or(""), &winner, now)
            {
                *t = next;
                changed = true;
            }
        }
    }
    if changed {
        tourney_start_ready_matches(state, t, now).await;
    }
    changed
}

/// 優勝賞金の支払い（原本 payChampionPrizeInner）。
async fn tourney_pay_champion(state: &AppState, t: &mut Value) -> bool {
    if t["status"].as_str() != Some("done") || t["prizePaid"].as_bool() == Some(true) {
        return false;
    }
    let Some(champion) = t["champion"].as_str().map(|s| s.to_string()) else {
        return false;
    };
    let t_id = t["id"].as_str().unwrap_or("").to_string();
    let entrants: Vec<String> = t["entrants"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|e| e.as_str().map(|s| s.to_string()))
        .collect();
    let mut paid_count: i64 = 0;
    let mut champion_paid = false;
    for e in &entrants {
        match tourney_fee_status(state, &tourney_lib::tournament_fee_op_id(&t_id, e), e).await {
            "done" => {
                paid_count += 1;
                if *e == champion {
                    champion_paid = true;
                }
            }
            "failed" => {}
            _ => return false, // 終端するまで待つ
        }
    }
    if champion_paid && paid_count > 0 {
        let ok = tourney_enqueue_earn_once(
            state,
            &format!("discord:{champion}"),
            &champion,
            paid_count * tourney_lib::TOURNAMENT_FEE,
            tourney_lib::TOURNAMENT_PRIZE_REASON,
            &tourney_lib::tournament_prize_op_id(&t_id),
        )
        .await;
        if !ok {
            return false;
        }
    }
    t["prizePaid"] = json!(true);
    true
}

/// 不成立時の参加費返金（原本 payRefundsInner）。
async fn tourney_pay_refunds(state: &AppState, t: &mut Value) -> bool {
    if t["status"].as_str() != Some("done")
        || !t["champion"].is_null()
        || t["refundPaid"].as_bool() == Some(true)
    {
        return false;
    }
    let t_id = t["id"].as_str().unwrap_or("").to_string();
    let entrants: Vec<String> = t["entrants"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|e| e.as_str().map(|s| s.to_string()))
        .collect();
    let mut all_terminal = true;
    for e in &entrants {
        match tourney_fee_status(state, &tourney_lib::tournament_fee_op_id(&t_id, e), e).await {
            "done" => {
                let ok = tourney_enqueue_earn_once(
                    state,
                    &format!("discord:{e}"),
                    e,
                    tourney_lib::TOURNAMENT_FEE,
                    tourney_lib::TOURNAMENT_REFUND_REASON,
                    &tourney_lib::tournament_refund_op_id(&t_id, e),
                )
                .await;
                if !ok {
                    all_terminal = false;
                }
            }
            "failed" => {}
            _ => all_terminal = false,
        }
    }
    if all_terminal {
        t["refundPaid"] = json!(true);
        return true;
    }
    false
}

/// 募集締切の処理（原本 closeEntryInner）。
async fn tourney_close_entry_inner(state: &AppState, t: &mut Value, now: i64) -> bool {
    if t["status"].as_str() != Some("entry") {
        return false;
    }
    let entrants: Vec<String> = t["entrants"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|e| e.as_str().map(|s| s.to_string()))
        .collect();
    let due = now >= t["entryEndsAt"].as_i64().unwrap_or(i64::MAX);
    if !due && entrants.len() < tourney_lib::TOURNAMENT_MAX_ENTRANTS {
        return false;
    }
    let t_id = t["id"].as_str().unwrap_or("").to_string();
    let mut kept: Vec<Value> = Vec::new();
    let mut changed = false;
    for e in &entrants {
        if tourney_fee_status(state, &tourney_lib::tournament_fee_op_id(&t_id, e), e).await
            == "failed"
        {
            changed = true;
        } else {
            kept.push(json!(e));
        }
    }
    if changed {
        t["entrants"] = Value::Array(kept);
    }
    let closed = tourney_lib::close_entry(t, now);
    if closed != *t {
        *t = closed;
        changed = true;
    }
    if t["status"].as_str() == Some("done") {
        tourney_pay_refunds(state, t).await;
    }
    if t["status"].as_str() == Some("running") {
        tourney_start_ready_matches(state, t, now).await;
    }
    changed
}

/// 現在の大会を読み、lazy 進行を済ませて返す（原本 loadCurrentTournament）。
async fn load_current_tournament(state: &AppState) -> Option<Value> {
    let raw = wb_kv_get_json(state, NS_TOURNAMENT, "current").await;
    let mut t = tourney_lib::parse_tournament(raw.as_ref())?;
    let now = now_ms();
    let before = t.clone();
    tourney_close_entry_inner(state, &mut t, now).await;
    tourney_settle_expired(state, &mut t, now).await;
    tourney_pay_champion(state, &mut t).await;
    if t != before {
        let _ = wb_kv_set_json(state, NS_TOURNAMENT, "current", &t).await;
    }
    Some(t)
}

/// 決闘の決着を大会へ返す（原本 advanceTournamentMatch）。
async fn tourney_advance_match(
    state: &AppState,
    tournament_id: &str,
    match_id: &str,
    winner_discord_id: &str,
) {
    let _guard = wb_user_lock("tournament").await;
    let raw = wb_kv_get_json(state, NS_TOURNAMENT, "current").await;
    let Some(mut t) = tourney_lib::parse_tournament(raw.as_ref()) else {
        return;
    };
    if t["id"].as_str() != Some(tournament_id) {
        return;
    }
    let now = now_ms();
    if let Some(next) = tourney_lib::advance_match(&t, match_id, winner_discord_id, now) {
        t = next;
        tourney_start_ready_matches(state, &mut t, now).await;
        tourney_pay_champion(state, &mut t).await;
        let _ = wb_kv_set_json(state, NS_TOURNAMENT, "current", &t).await;
    }
}

fn public_tournament_view(t: Option<&Value>, viewer: &str) -> Value {
    tourney_lib::public_tournament_view(t, viewer)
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
        t = Some(tourney_lib::new_tournament(now));
    }
    let mut t = t.unwrap();
    let fee_op_id = tourney_lib::tournament_fee_op_id(t["id"].as_str().unwrap_or(""), &discord_id);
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
    // 満員なら即締切して対戦表を作る（原本 closeEntryInner）
    tourney_close_entry_inner(&state, &mut t, now).await;
    let _ = wb_kv_set_json(&state, NS_TOURNAMENT, "current", &t).await;
    tournament_state_response(&state, &owner_key, &discord_id, Some(&t)).await
}

// ------------------------------------------------------------ casino-tournament
// 原本: web/app/api/worldbox/casino-tournament/route.ts +
// casino-tournament-online.ts。進行は lazy（advanceCasinoTournamentInner）:
// 募集締切 → 参加費 failed の除外 → 対局終了時に全参加者の確定 gamble
// オプを横断精算（sweep）→ 賞金 / 返金。カジノ本体からのスコア照合は
// casino_tourney_reconcile（reconcileCasinoTournamentScores）。

fn public_casino_tournament_view(t: Option<&Value>, viewer: &str) -> Value {
    tourney_lib::public_casino_tournament_view(t, viewer)
}

async fn casino_tourney_load_scored(state: &AppState, t_id: &str) -> Vec<String> {
    wb_kv_get_json(state, NS_CASINO_TOURNAMENT, &format!("scored-{t_id}"))
        .await
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|v| v.as_str().map(|s| s.to_string()))
        .collect()
}

async fn casino_tourney_save_scored(state: &AppState, t_id: &str, scored: &[String]) {
    let _ = wb_kv_set_json(
        state,
        NS_CASINO_TOURNAMENT,
        &format!("scored-{t_id}"),
        &json!(scored),
    )
    .await;
}

/// 確定 gamble オプを大会スコアへ反映する（原本 applyDoneGambleOpsInner）。
/// 窓は { from: playStartedAt ?? entryEndsAt, to: playEndsAt }。
fn casino_tourney_apply_ops(
    t: &mut Value,
    user_key: &str,
    discord_id: &str,
    ops: &[Value],
    scored: &mut Vec<String>,
) -> bool {
    if t["status"].as_str() != Some("running") {
        return false;
    }
    let from = t["playStartedAt"]
        .as_i64()
        .unwrap_or_else(|| t["entryEndsAt"].as_i64().unwrap_or(0));
    let to = t["playEndsAt"].as_i64().unwrap_or(0);
    let mut changed = false;
    for op in ops {
        if op["userKey"].as_str() != Some(user_key)
            || op["kind"].as_str() != Some("gamble")
            || op["status"].as_str() != Some("done")
        {
            continue;
        }
        let created = op["createdAt"].as_i64().unwrap_or(0);
        if created < from || created > to {
            continue;
        }
        let op_id = op["id"].as_str().unwrap_or("");
        if op_id.is_empty() || scored.iter().any(|s| s == op_id) {
            continue;
        }
        let bet = op["amount"].as_i64().unwrap_or(0);
        let payout = op["payout"].as_i64().unwrap_or(0);
        *t = tourney_lib::record_score(t, discord_id, bet, payout);
        scored.push(op_id.to_string());
        changed = true;
    }
    changed
}

/// カジノ大会の賞金支払い（原本 payCasinoPrizesInner）。
async fn casino_tourney_pay_prizes(state: &AppState, t: &mut Value) -> bool {
    if t["status"].as_str() != Some("done") || t["prizesPaid"].as_bool() == Some(true) {
        return false;
    }
    let t_id = t["id"].as_str().unwrap_or("").to_string();
    let entrants: Vec<String> = t["entrants"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|e| e.as_str().map(|s| s.to_string()))
        .collect();
    let mut paid_entrants: Vec<Value> = Vec::new();
    for e in &entrants {
        match tourney_fee_status(
            state,
            &tourney_lib::casino_tournament_fee_op_id(&t_id, e),
            e,
        )
        .await
        {
            "done" => paid_entrants.push(json!(e)),
            "failed" => {}
            _ => return false,
        }
    }
    let mut paid_view = t.clone();
    paid_view["entrants"] = Value::Array(paid_entrants);
    let split = tourney_lib::casino_prize_split(&paid_view);
    for (rank, discord_id, amount) in &split {
        let ok = tourney_enqueue_earn_once(
            state,
            &format!("discord:{discord_id}"),
            discord_id,
            *amount,
            tourney_lib::CASINO_TOURNAMENT_PRIZE_REASON,
            &tourney_lib::casino_tournament_prize_op_id(&t_id, *rank),
        )
        .await;
        if !ok {
            return false;
        }
    }
    t["prizesPaid"] = json!(true);
    true
}

/// カジノ大会の返金（原本 payCasinoRefundsInner、参加者2人未満の不成立時）。
async fn casino_tourney_pay_refunds(state: &AppState, t: &mut Value) -> bool {
    if t["status"].as_str() != Some("done")
        || t["prizesPaid"].as_bool() == Some(true)
        || t["refundPaid"].as_bool() == Some(true)
    {
        return false;
    }
    let entrants: Vec<String> = t["entrants"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|e| e.as_str().map(|s| s.to_string()))
        .collect();
    if entrants.len() >= 2 {
        return false;
    }
    let t_id = t["id"].as_str().unwrap_or("").to_string();
    let mut all_terminal = true;
    for e in &entrants {
        match tourney_fee_status(
            state,
            &tourney_lib::casino_tournament_fee_op_id(&t_id, e),
            e,
        )
        .await
        {
            "done" => {
                let ok = tourney_enqueue_earn_once(
                    state,
                    &format!("discord:{e}"),
                    e,
                    tourney_lib::CASINO_TOURNAMENT_FEE,
                    tourney_lib::CASINO_TOURNAMENT_REFUND_REASON,
                    &tourney_lib::casino_tournament_refund_op_id(&t_id, e),
                )
                .await;
                if !ok {
                    all_terminal = false;
                }
            }
            "failed" => {}
            _ => all_terminal = false,
        }
    }
    if all_terminal {
        t["refundPaid"] = json!(true);
        return true;
    }
    false
}

/// 大会の lazy 進行（原本 advanceCasinoTournamentInner）。
async fn casino_tourney_advance(state: &AppState, t: &mut Value, now: i64) -> bool {
    let mut changed = false;
    if t["status"].as_str() == Some("entry") {
        let closed = tourney_lib::close_casino_entry(t, now);
        if closed != *t {
            *t = closed;
            changed = true;
            if t["status"].as_str() == Some("running") {
                // entry→running 遷移時のみ参加費 failed の参加者を除外する
                let t_id = t["id"].as_str().unwrap_or("").to_string();
                let entrants: Vec<String> = t["entrants"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|e| e.as_str().map(|s| s.to_string()))
                    .collect();
                let mut kept: Vec<Value> = Vec::new();
                let mut dropped: Vec<String> = Vec::new();
                for e in &entrants {
                    if tourney_fee_status(
                        state,
                        &tourney_lib::casino_tournament_fee_op_id(&t_id, e),
                        e,
                    )
                    .await
                        == "failed"
                    {
                        dropped.push(e.clone());
                    } else {
                        kept.push(json!(e));
                    }
                }
                if !dropped.is_empty() {
                    t["entrants"] = Value::Array(kept);
                    if let Some(scores) = t["scores"].as_object_mut() {
                        for d in &dropped {
                            scores.remove(d);
                        }
                    }
                    if t["entrants"].as_array().map(|a| a.len()).unwrap_or(0) < 2 {
                        t["status"] = json!("done");
                        t["closedAt"] = json!(now);
                    }
                }
            }
        }
    }
    if t["status"].as_str() == Some("running") && now >= t["playEndsAt"].as_i64().unwrap_or(0) {
        // sweep: 全参加者の確定 gamble オプを横断精算する
        let t_id = t["id"].as_str().unwrap_or("").to_string();
        let all_ops = online3::load_all_economy_ops(state).await;
        let mut scored = casino_tourney_load_scored(state, &t_id).await;
        let scored_len = scored.len();
        let entrants: Vec<String> = t["entrants"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .filter_map(|e| e.as_str().map(|s| s.to_string()))
            .collect();
        for e in &entrants {
            let user_key = format!("discord:{e}");
            let user_ops: Vec<Value> = all_ops
                .iter()
                .filter(|o| o["userKey"].as_str() == Some(user_key.as_str()))
                .cloned()
                .collect();
            if casino_tourney_apply_ops(t, &user_key, e, &user_ops, &mut scored) {
                changed = true;
            }
        }
        if scored.len() != scored_len {
            casino_tourney_save_scored(state, &t_id, &scored).await;
        }
        let closed = tourney_lib::close_casino_play(t, now);
        if closed != *t {
            *t = closed;
            changed = true;
        }
    }
    if t["status"].as_str() == Some("done") && t["closedAt"].is_number() {
        let entrant_count = t["entrants"].as_array().map(|a| a.len()).unwrap_or(0);
        if entrant_count < 2 {
            if casino_tourney_pay_refunds(state, t).await {
                changed = true;
            }
        } else if casino_tourney_pay_prizes(state, t).await {
            changed = true;
        }
    }
    changed
}

/// 現在のカジノ大会を読み、lazy 進行を済ませて返す。
async fn casino_tourney_load_current(state: &AppState) -> Option<Value> {
    let raw = wb_kv_get_json(state, NS_CASINO_TOURNAMENT, "current").await;
    let mut t = tourney_lib::parse_casino_tournament(raw.as_ref())?;
    let before = t.clone();
    casino_tourney_advance(state, &mut t, now_ms()).await;
    if t != before {
        let _ = wb_kv_set_json(state, NS_CASINO_TOURNAMENT, "current", &t).await;
    }
    Some(t)
}

/// カジノ利用時のスコア照合（原本 reconcileCasinoTournamentScores）。
/// 失敗してもカジノの決済は変えない。
async fn casino_tourney_reconcile(
    state: &AppState,
    owner_key: &str,
    discord_id: &str,
    ops: &[Value],
) {
    let _guard = wb_user_lock("casino-tournament").await;
    let raw = wb_kv_get_json(state, NS_CASINO_TOURNAMENT, "current").await;
    let Some(mut t) = tourney_lib::parse_casino_tournament(raw.as_ref()) else {
        return;
    };
    let before = t.clone();
    casino_tourney_advance(state, &mut t, now_ms()).await;
    let t_id = t["id"].as_str().unwrap_or("").to_string();
    let mut scored = casino_tourney_load_scored(state, &t_id).await;
    let scored_len = scored.len();
    casino_tourney_apply_ops(&mut t, owner_key, discord_id, ops, &mut scored);
    if scored.len() != scored_len {
        casino_tourney_save_scored(state, &t_id, &scored).await;
    }
    if t != before {
        let _ = wb_kv_set_json(state, NS_CASINO_TOURNAMENT, "current", &t).await;
    }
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
    let t = casino_tourney_load_current(&state).await;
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
    // 原本: station ではなくカジノ機器の近傍判定
    if casino_machine_here(&state, &owner_key).await.is_none() {
        return err(409, "not_at_casino");
    }
    let now = now_ms();
    let mut t = casino_tourney_load_current(&state).await;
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
        t = Some(tourney_lib::new_casino_tournament(now));
    }
    let mut t = t.unwrap();
    let fee_op_id =
        tourney_lib::casino_tournament_fee_op_id(t["id"].as_str().unwrap_or(""), &discord_id);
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
    // 満員なら即締切（原本 advanceCasinoTournamentInner）
    casino_tourney_advance(&state, &mut t, now).await;
    let _ = wb_kv_set_json(&state, NS_CASINO_TOURNAMENT, "current", &t).await;
    casino_tournament_state_response(&state, &owner_key, &discord_id, Some(&t)).await
}

// ------------------------------------------------------------ casino
// 原本: web/app/api/worldbox/casino/route.ts + casino-session-online.ts。
// 機器判定・単発ゲーム・セッション制ゲーム（slot7 / double / blackjack）を
// 実装する。経済は g3::online::submit_economy_op（原本 submitEconomyOp の
// 移植）経由で、先払い spend の確定待ち・決定的 ID の精算オプ
// （settle-<先払いID> / penalty-<先払いID> / refund-<先払いID>）も原本どおり。
// カジノ大会のスコア照合（reconcileCasinoTournamentScores）は
// casino-tournament 節の casino_tourney_reconcile が担う。

use casino_lib::{CasinoSession, CasinoUserState};

/// プレゼンス位置から最寄りのカジノ機器種別を返す（原本 casinoMachineNear）。
async fn casino_machine_here(state: &AppState, owner_key: &str) -> Option<&'static str> {
    let p = my_presence(state, owner_key).await?;
    if p["space"].as_str() != Some("lobby") {
        return None;
    }
    let tx = p["x"].as_f64()?.floor() as i64;
    let ty = p["y"].as_f64()?.floor() as i64;
    casino_lib::casino_machine_near(LOBBY_OBJECTS, tx, ty)
}

async fn casino_load_user_state(state: &AppState, owner_key: &str) -> CasinoUserState {
    let raw = wb_kv_get_json(state, NS_CASINO, &format!("state:{owner_key}")).await;
    casino_lib::clean_casino_user_state(raw.as_ref())
}

async fn casino_store_user_state(state: &AppState, owner_key: &str, st: &CasinoUserState) -> bool {
    wb_kv_set_string(
        state,
        NS_CASINO,
        &format!("state:{owner_key}"),
        &casino_lib::casino_user_state_value(st).to_string(),
    )
    .await
}

async fn casino_load_session_raw(state: &AppState, owner_key: &str) -> Option<CasinoSession> {
    let raw = wb_kv_get_json(state, NS_CASINO, &format!("session:{owner_key}")).await;
    casino_lib::clean_casino_session(raw.as_ref())
}

async fn casino_store_session(
    state: &AppState,
    owner_key: &str,
    session: Option<&CasinoSession>,
) -> bool {
    match session {
        Some(s) => {
            wb_kv_set_string(
                state,
                NS_CASINO,
                &format!("session:{owner_key}"),
                &s.to_value().to_string(),
            )
            .await
        }
        None => wb_kv_delete(state, NS_CASINO, &format!("session:{owner_key}")).await,
    }
}

/// オプ1件を組み立てる（gamble は payout / prepaid 付き）。
#[allow(clippy::too_many_arguments)]
fn casino_build_op(
    kind: &str,
    owner_key: &str,
    discord_id: &str,
    amount: i64,
    reason: &str,
    payout: Option<i64>,
    prepaid: Option<Vec<String>>,
    id: &str,
) -> Option<Value> {
    let did = json!(discord_id);
    let amount_v = json!(amount);
    let reason_v = json!(reason);
    let payout_v = payout.map(|p| json!(p));
    let prepaid_v = prepaid.map(|ids| json!(ids));
    build_economy_op(
        &BuildOpInput {
            kind,
            user_key: owner_key,
            discord_id: &did,
            amount: &amount_v,
            reason: &reason_v,
            to_discord_id: None,
            from_discord_id: None,
            payout: payout_v.as_ref(),
            prepaid: prepaid_v.as_ref(),
        },
        id,
        now_ms(),
    )
}

/// spend を submitEconomyOp する。戻り値は (状態, オプ)。
async fn casino_submit_spend(
    state: &AppState,
    owner_key: &str,
    discord_id: &str,
    amount: i64,
    reason: &str,
) -> (&'static str, Option<Value>) {
    let id = make_op_id();
    let Some(op) = casino_build_op(
        "spend", owner_key, discord_id, amount, reason, None, None, &id,
    ) else {
        return ("unavailable", None);
    };
    match online3::submit_economy_op(state, &op).await {
        online3::SubmitResult::Done(op) => ("done", Some(op)),
        online3::SubmitResult::Failed(op) => ("failed", Some(op)),
        online3::SubmitResult::Pending(op) => ("pending", Some(op)),
        online3::SubmitResult::Unavailable => ("unavailable", None),
    }
}

/// 先払いオプの状態を、残り待ち予算の範囲で待ってから返す。
async fn casino_spend_status(
    state: &AppState,
    owner_key: &str,
    op_id: &str,
    deadline: i64,
) -> &'static str {
    let mut op = online3::find_economy_op(state, owner_key, op_id).await;
    if op.as_ref().and_then(|o| o["status"].as_str()) == Some("pending") {
        let remain = deadline - now_ms();
        if remain > 0 {
            if let Some(done) =
                online3::wait_for_op_done(state, owner_key, op_id, Some(remain)).await
            {
                op = Some(done);
            }
        }
    }
    match op {
        None => "missing",
        Some(o) => match o["status"].as_str() {
            Some("done") => "done",
            Some("failed") => "failed",
            _ => "pending",
        },
    }
}

/// 精算 gamble オプを決定的 ID で一度だけ積む（原本 enqueueSettleOnce）。
#[allow(clippy::too_many_arguments)]
async fn casino_settle_once(
    state: &AppState,
    owner_key: &str,
    discord_id: &str,
    settle_id: &str,
    amount: i64,
    payout: i64,
    reason: &str,
    prepaid: Vec<String>,
) -> bool {
    if online3::find_economy_op(state, owner_key, settle_id)
        .await
        .is_some()
    {
        return true;
    }
    let Some(op) = casino_build_op(
        "gamble",
        owner_key,
        discord_id,
        amount,
        reason,
        Some(payout),
        Some(prepaid),
        settle_id,
    ) else {
        return false;
    };
    !matches!(
        online3::submit_economy_op(state, &op).await,
        online3::SubmitResult::Unavailable
    )
}

/// 先払い全件の状態を集約する: (全 done, いずれか failed/missing)。
async fn casino_spend_gate(
    state: &AppState,
    owner_key: &str,
    ids: &[String],
    deadline: i64,
) -> (bool, bool) {
    let mut all_done = true;
    let mut any_failed = false;
    for id in ids {
        match casino_spend_status(state, owner_key, id, deadline).await {
            "done" => {}
            "failed" | "missing" => {
                any_failed = true;
                all_done = false;
            }
            _ => all_done = false,
        }
    }
    (all_done, any_failed)
}

/// slot7 の集計精算（原本 settleSlot7）。精算できたら true。
#[allow(clippy::too_many_arguments)]
async fn casino_settle_slot7(
    state: &AppState,
    owner_key: &str,
    discord_id: &str,
    bet: i64,
    total: i64,
    prepay_op_id: &str,
    pending_reward: i64,
    pending_penalty: i64,
    remaining: i64,
) -> bool {
    let prepay_total = bet * total;
    let net = pending_reward - pending_penalty + remaining * bet;
    if net > 0 {
        let payout = net.min(GAMBLE_PAYOUT_MAX);
        return casino_settle_once(
            state,
            owner_key,
            discord_id,
            &format!("settle-{prepay_op_id}"),
            prepay_total,
            payout,
            casino_lib::SLOT7_SETTLE_REASON,
            vec![prepay_op_id.to_string()],
        )
        .await;
    }
    if net < 0 {
        // 払い過ぎ分は penalty spend で回収する（失敗しても精算自体は終える）
        let pen = (-net).min(ECONOMY_AMOUNT_MAX);
        let pen_id = format!("penalty-{prepay_op_id}");
        if online3::find_economy_op(state, owner_key, &pen_id)
            .await
            .is_none()
        {
            if let Some(op) = casino_build_op(
                "spend",
                owner_key,
                discord_id,
                pen,
                casino_lib::SLOT7_PENALTY_REASON,
                None,
                None,
                &pen_id,
            ) {
                let _ = online3::submit_economy_op(state, &op).await;
            }
        }
    }
    true
}

/// セッションの終了処理（原本 tryFinishSession）。force は期限切れ精算。
/// 終了しなければセッションをそのまま返す。
async fn casino_finish_session(
    state: &AppState,
    owner_key: &str,
    discord_id: &str,
    session: CasinoSession,
    user_state: &mut CasinoUserState,
    deadline: i64,
    force: bool,
) -> Option<CasinoSession> {
    let finishable = match &session {
        CasinoSession::Slot7 { remaining, .. } => force || *remaining <= 0,
        CasinoSession::Double { busted, .. } => force || *busted,
        CasinoSession::Blackjack { bj, .. } => {
            force || (bj["phase"].as_str() == Some("settled") && !bj["result"].is_null())
        }
    };
    if !finishable {
        return Some(session);
    }
    let ids = session.spend_ids();
    let (all_done, any_failed) = casino_spend_gate(state, owner_key, &ids, deadline).await;
    if any_failed {
        return None; // 配当なしで破棄
    }
    if !all_done {
        return Some(session); // 次回に持ち越し
    }
    // 種別ごとの精算。登録に失敗したらセッションを保持して次回再試行する。
    let settled = match &session {
        CasinoSession::Slot7 {
            bet,
            total,
            remaining,
            prepay_op_id,
            pending_reward,
            pending_penalty,
            ..
        } => {
            casino_settle_slot7(
                state,
                owner_key,
                discord_id,
                *bet,
                *total,
                prepay_op_id,
                *pending_reward,
                *pending_penalty,
                *remaining,
            )
            .await
        }
        CasinoSession::Double {
            bet,
            multiplier,
            prepay_op_id,
            busted,
            ..
        } => {
            if *busted {
                true // バーストは配当 0
            } else {
                // 期限切れ: キャッシュアウト相当を精算する
                let payout_raw = (*bet as f64 * *multiplier).floor() as i64;
                let payout = payout_raw.min(GAMBLE_PAYOUT_MAX);
                let ok = if payout > 0 {
                    casino_settle_once(
                        state,
                        owner_key,
                        discord_id,
                        &format!("settle-{prepay_op_id}"),
                        *bet,
                        payout,
                        casino_lib::DOUBLE_SETTLE_REASON,
                        vec![prepay_op_id.clone()],
                    )
                    .await
                } else {
                    true
                };
                if ok && payout_raw > 500 {
                    user_state.internal_mode = "HELL".to_string();
                }
                ok
            }
        }
        CasinoSession::Blackjack {
            bet,
            spend_op_ids,
            bj,
            ..
        } => {
            let is_settled = bj["phase"].as_str() == Some("settled") && !bj["result"].is_null();
            if is_settled {
                let delta = bj["result"]["delta"].as_i64().unwrap_or(0);
                let payout = (*bet + delta).clamp(0, GAMBLE_PAYOUT_MAX);
                if payout > 0 {
                    casino_settle_once(
                        state,
                        owner_key,
                        discord_id,
                        &format!("settle-{}", spend_op_ids[0]),
                        *bet * spend_op_ids.len() as i64,
                        payout,
                        casino_lib::BLACKJACK_SETTLE_REASON,
                        spend_op_ids.clone(),
                    )
                    .await
                } else {
                    true
                }
            } else {
                // プレイ中の期限切れ: 払った分を返金する
                let paid = *bet * spend_op_ids.len() as i64;
                if paid > 0 {
                    casino_settle_once(
                        state,
                        owner_key,
                        discord_id,
                        &format!("refund-{}", spend_op_ids[0]),
                        *bet,
                        paid.min(GAMBLE_PAYOUT_MAX),
                        casino_lib::BLACKJACK_SETTLE_REASON,
                        spend_op_ids.clone(),
                    )
                    .await
                } else {
                    true
                }
            }
        }
    };
    if settled {
        None
    } else {
        Some(session)
    }
}

/// セッションを読み、期限切れ精算と終了精算を済ませた状態で返す
/// （原本 loadSessionFor）。変化があれば保存する。
async fn casino_load_session_for(
    state: &AppState,
    owner_key: &str,
    discord_id: &str,
    wait_ms: i64,
) -> (Option<CasinoSession>, CasinoUserState) {
    let mut user_state = casino_load_user_state(state, owner_key).await;
    let user_state_before = casino_lib::casino_user_state_value(&user_state);
    let Some(session) = casino_load_session_raw(state, owner_key).await else {
        return (None, user_state);
    };
    let now = now_ms();
    let deadline = now + wait_ms.max(0);
    let expired = now - session.created_at() > casino_lib::CASINO_SESSION_TTL_MS;
    let before = session.to_value();
    let result = casino_finish_session(
        state,
        owner_key,
        discord_id,
        session,
        &mut user_state,
        deadline,
        expired,
    )
    .await;
    let after = result.as_ref().map(|s| s.to_value());
    if after.as_ref() != Some(&before) {
        casino_store_session(state, owner_key, result.as_ref()).await;
    }
    if casino_lib::casino_user_state_value(&user_state) != user_state_before {
        casino_store_user_state(state, owner_key, &user_state).await;
    }
    (result, user_state)
}
/// pending な gamble 全額 + pending な casino_* spend の合計（原本 pendingCasinoTotal）。
fn casino_pending_total(ops: &[Value]) -> i64 {
    ops.iter()
        .filter(|op| op["status"].as_str() == Some("pending"))
        .filter(|op| {
            op["kind"].as_str() == Some("gamble")
                || (op["kind"].as_str() == Some("spend")
                    && op["reason"]
                        .as_str()
                        .map(|r| r.starts_with("casino_"))
                        .unwrap_or(false))
        })
        .map(|op| op["amount"].as_i64().unwrap_or(0))
        .sum()
}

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
    let machine = casino_machine_here(&state, &owner_key).await;
    let (loaded, user_state) =
        casino_load_session_for(&state, &owner_key, &session.id, 1_000).await;
    let ops = online3::load_my_economy_ops(&state, &owner_key).await;
    casino_tourney_reconcile(&state, &owner_key, &session.id, &ops).await;
    let Some(balance) = read_user_balance(&state, &session.id).await else {
        return err(503, "economy_unavailable");
    };
    let gamble_ops: Vec<Value> = ops
        .iter()
        .filter(|op| op["kind"].as_str() == Some("gamble"))
        .cloned()
        .collect();
    wb_ok(json!({
        "balance": balance,
        "effectiveBalance": balance - casino_pending_total(&ops),
        "machine": machine,
        "ops": gamble_ops,
        "session": loaded.as_ref().map(casino_lib::public_session_view),
        "userState": casino_lib::public_user_state_view(&user_state),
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
    let owner_key = wb_owner_key(&session);
    let discord_id = session.id.clone();
    let Some(fields) = wb_parse_body(&body) else {
        return err(400, "invalid_request");
    };
    let _guard = wb_user_lock(&owner_key).await;
    if !enabled(&state) {
        return err(503, "economy_unavailable");
    }
    let action = fields["action"].as_str().unwrap_or("play").to_string();
    let machine = casino_machine_here(&state, &owner_key).await;
    let Some(balance) = read_user_balance(&state, &discord_id).await else {
        return err(503, "economy_unavailable");
    };
    let ops = online3::load_my_economy_ops(&state, &owner_key).await;
    casino_tourney_reconcile(&state, &owner_key, &discord_id, &ops).await;
    let effective = balance - casino_pending_total(&ops);
    let (loaded, mut user_state) =
        casino_load_session_for(&state, &owner_key, &discord_id, 3_000).await;
    let mut rng_state = rng_seed();
    let mut rng = move || rng_next(&mut rng_state);

    // 機器チェック: 無ければ not_at_casino、違う機器なら wrong_machine。
    let check_machine = |want: &str| -> Result<(), Response> {
        match machine {
            None => Err(err(409, "not_at_casino")),
            Some(m) if m != want => Err(err(409, "wrong_machine")),
            _ => Ok(()),
        }
    };
    // セッションの先払いゲート（原本 prepayGate）。
    macro_rules! prepay_gate {
        ($ids:expr) => {{
            let deadline = now_ms() + 3_000;
            let mut gate_err: Option<Response> = None;
            for id in $ids {
                match casino_spend_status(&state, &owner_key, id, deadline).await {
                    "pending" => {
                        gate_err = Some(err(409, "bet_pending"));
                        break;
                    }
                    "failed" | "missing" => {
                        casino_store_session(&state, &owner_key, None).await;
                        gate_err = Some(err(409, "bet_failed"));
                        break;
                    }
                    _ => {}
                }
            }
            if let Some(e) = gate_err {
                return e;
            }
        }};
    }

    match action.as_str() {
        "play" => {
            let game = fields["game"].as_str().unwrap_or("");
            let want = match game {
                "slot" => "slot",
                "roulette" => "roulette",
                "dice" => "dice",
                _ => return err(400, "invalid_game"),
            };
            if let Err(r) = check_machine(want) {
                return r;
            }
            let Some(bet) = casino_lib::validate_casino_bet(&fields["bet"]) else {
                return err(400, "invalid_bet");
            };
            if bet > effective {
                return err(409, "not_enough_coins");
            }
            let (result, payout) = match game {
                "slot" => {
                    let r = casino_lib::play_slot(bet, &mut rng);
                    let p = r["payout"].as_i64().unwrap_or(0);
                    (r, p)
                }
                "roulette" => {
                    let pick = fields["pick"].as_str().unwrap_or("");
                    if pick != "red" && pick != "black" {
                        return err(400, "invalid_pick");
                    }
                    let r = casino_lib::play_roulette(bet, pick, &mut rng);
                    let p = r["payout"].as_i64().unwrap_or(0);
                    (r, p)
                }
                _ => {
                    let max_value = fields["maxValue"].as_f64().unwrap_or(0.0);
                    let number = fields["number"].as_f64().unwrap_or(0.0);
                    if let Some(e) = casino_lib::validate_dice(max_value, number) {
                        return err(400, e);
                    }
                    let max_i = max_value as i64;
                    let num_i = number as i64;
                    if bet.saturating_mul(max_i) > GAMBLE_PAYOUT_MAX {
                        return err(400, "invalid_bet");
                    }
                    let rolled = casino_lib::roll_dice(max_i, &mut rng);
                    let hit = rolled == num_i;
                    let payout = if hit { bet * max_i } else { 0 };
                    (
                        json!({"rolled": rolled, "hit": hit, "maxValue": max_i, "number": num_i}),
                        payout,
                    )
                }
            };
            let op_id = make_op_id();
            let Some(op) = casino_build_op(
                "gamble",
                &owner_key,
                &discord_id,
                bet,
                casino_lib::casino_reason(game),
                Some(payout),
                None,
                &op_id,
            ) else {
                return err(503, "economy_failed");
            };
            if matches!(
                online3::submit_economy_op(&state, &op).await,
                online3::SubmitResult::Unavailable
            ) {
                return err(503, "economy_failed");
            }
            wb_ok(json!({
                "ok": true, "game": game, "bet": bet, "payout": payout,
                "result": result, "opId": op_id,
            }))
        }
        "slot7_start" | "double_start" | "bj_start" => {
            if loaded.is_some() {
                return err(409, "session_active");
            }
            let (want, reason) = match action.as_str() {
                "slot7_start" => ("slot7", casino_lib::SLOT7_PREPAY_REASON),
                "double_start" => ("double", casino_lib::DOUBLE_BET_REASON),
                _ => ("blackjack", casino_lib::BLACKJACK_BET_REASON),
            };
            if let Err(r) = check_machine(want) {
                return r;
            }
            let Some(bet) = casino_lib::validate_casino_bet(&fields["bet"]) else {
                return err(400, "invalid_bet");
            };
            if bet > effective {
                return err(409, "not_enough_coins");
            }
            let (status, op) =
                casino_submit_spend(&state, &owner_key, &discord_id, bet, reason).await;
            match status {
                "unavailable" => return err(503, "economy_failed"),
                "failed" => return err(409, "bet_failed"),
                _ => {}
            }
            let prepay_id = op
                .as_ref()
                .and_then(|o| o["id"].as_str())
                .unwrap_or("")
                .to_string();
            let now = now_ms();
            let new_session = match action.as_str() {
                "slot7_start" => CasinoSession::Slot7 {
                    bet,
                    total: 1,
                    remaining: 1,
                    prepay_op_id: prepay_id,
                    pending_reward: 0,
                    pending_penalty: 0,
                    last_reels: None,
                    last_events: Vec::new(),
                    created_at: now,
                },
                "double_start" => CasinoSession::Double {
                    bet,
                    multiplier: 1.0,
                    streak: 0,
                    prepay_op_id: prepay_id,
                    busted: false,
                    created_at: now,
                },
                _ => {
                    let seed = (rng() * 2_147_483_647.0).floor() as i64;
                    let bj = casino_lib::bj_create_game(seed, effective);
                    let bj = casino_lib::bj_start_round(&bj, bet);
                    CasinoSession::Blackjack {
                        bet,
                        spend_op_ids: vec![prepay_id],
                        bj,
                        created_at: now,
                    }
                }
            };
            casino_store_session(&state, &owner_key, Some(&new_session)).await;
            // ブラックジャックは開始直後に決着することがある
            if let CasinoSession::Blackjack { bj, .. } = &new_session {
                if bj["phase"].as_str() == Some("settled") && !bj["result"].is_null() {
                    let final_view = casino_lib::public_session_view(&new_session);
                    let finished = casino_finish_session(
                        &state,
                        &owner_key,
                        &discord_id,
                        new_session.clone(),
                        &mut user_state,
                        now_ms() + 3_000,
                        false,
                    )
                    .await;
                    if finished.is_none() {
                        casino_store_session(&state, &owner_key, None).await;
                        return wb_ok(json!({
                            "ok": true, "session": Value::Null, "final": final_view,
                        }));
                    }
                }
            }
            wb_ok(json!({
                "ok": true,
                "session": casino_lib::public_session_view(&new_session),
            }))
        }
        "slot7_spin" => {
            let Some(CasinoSession::Slot7 {
                bet,
                total,
                remaining,
                prepay_op_id,
                pending_reward,
                pending_penalty,
                created_at,
                ..
            }) = loaded.clone()
            else {
                return if loaded.is_none() {
                    err(409, "no_session")
                } else {
                    err(409, "wrong_session")
                };
            };
            if let Err(r) = check_machine("slot7") {
                return r;
            }
            if remaining <= 0 {
                return err(409, "no_spins_left");
            }
            prepay_gate!([&prepay_op_id]);
            let spin = casino_lib::spin_slot7(&mut user_state, bet, &mut rng);
            let next = CasinoSession::Slot7 {
                bet,
                total,
                remaining: remaining - 1,
                prepay_op_id,
                pending_reward: pending_reward + spin["reward"].as_i64().unwrap_or(0),
                pending_penalty: pending_penalty + spin["penalty"].as_i64().unwrap_or(0),
                last_reels: spin["reels"]
                    .as_array()
                    .map(|a| a.iter().filter_map(|v| v.as_i64()).collect()),
                last_events: spin["events"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|v| v.as_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_default(),
                created_at,
            };
            casino_store_user_state(&state, &owner_key, &user_state).await;
            casino_store_session(&state, &owner_key, Some(&next)).await;
            let finished = casino_finish_session(
                &state,
                &owner_key,
                &discord_id,
                next.clone(),
                &mut user_state,
                now_ms() + 3_000,
                false,
            )
            .await;
            let settled = finished.is_none();
            if settled {
                casino_store_session(&state, &owner_key, None).await;
                casino_store_user_state(&state, &owner_key, &user_state).await;
            }
            wb_ok(json!({
                "ok": true,
                "spin": spin,
                "session": if settled { Value::Null } else { casino_lib::public_session_view(&next) },
                "settled": settled,
            }))
        }
        "double_go" => {
            let Some(CasinoSession::Double {
                bet,
                multiplier,
                streak,
                prepay_op_id,
                busted,
                created_at,
            }) = loaded.clone()
            else {
                return if loaded.is_none() {
                    err(409, "no_session")
                } else {
                    err(409, "wrong_session")
                };
            };
            if let Err(r) = check_machine("double") {
                return r;
            }
            if busted {
                return err(409, "session_finished");
            }
            prepay_gate!([&prepay_op_id]);
            let mut ds = casino_lib::DoubleState {
                bet,
                multiplier,
                streak,
            };
            let go = casino_lib::double_go(&mut ds, &mut user_state, &mut rng);
            let finished_now = go["finished"].as_bool().unwrap_or(false);
            let next = CasinoSession::Double {
                bet,
                multiplier: ds.multiplier,
                streak: ds.streak,
                prepay_op_id,
                busted: finished_now,
                created_at,
            };
            casino_store_user_state(&state, &owner_key, &user_state).await;
            casino_store_session(&state, &owner_key, Some(&next)).await;
            if finished_now {
                let finished = casino_finish_session(
                    &state,
                    &owner_key,
                    &discord_id,
                    next.clone(),
                    &mut user_state,
                    now_ms() + 3_000,
                    false,
                )
                .await;
                if finished.is_none() {
                    casino_store_session(&state, &owner_key, None).await;
                }
            }
            wb_ok(json!({
                "ok": true,
                "go": go,
                "session": if finished_now { Value::Null } else { casino_lib::public_session_view(&next) },
            }))
        }
        "double_cashout" => {
            let Some(CasinoSession::Double {
                bet,
                multiplier,
                streak,
                prepay_op_id,
                busted,
                ..
            }) = loaded.clone()
            else {
                return if loaded.is_none() {
                    err(409, "no_session")
                } else {
                    err(409, "wrong_session")
                };
            };
            if let Err(r) = check_machine("double") {
                return r;
            }
            if busted {
                return err(409, "session_finished");
            }
            prepay_gate!([&prepay_op_id]);
            let ds = casino_lib::DoubleState {
                bet,
                multiplier,
                streak,
            };
            let payout = casino_lib::double_cashout(&ds, &mut user_state).min(GAMBLE_PAYOUT_MAX);
            if payout > 0 {
                let ok = casino_settle_once(
                    &state,
                    &owner_key,
                    &discord_id,
                    &format!("settle-{prepay_op_id}"),
                    bet,
                    payout,
                    casino_lib::DOUBLE_SETTLE_REASON,
                    vec![prepay_op_id.clone()],
                )
                .await;
                if !ok {
                    return err(503, "economy_failed");
                }
            }
            casino_store_user_state(&state, &owner_key, &user_state).await;
            casino_store_session(&state, &owner_key, None).await;
            wb_ok(json!({"ok": true, "payout": payout, "session": Value::Null}))
        }
        "bj_hit" | "bj_stand" => {
            let Some(CasinoSession::Blackjack {
                bet,
                spend_op_ids,
                bj,
                created_at,
            }) = loaded.clone()
            else {
                return if loaded.is_none() {
                    err(409, "no_session")
                } else {
                    err(409, "wrong_session")
                };
            };
            if let Err(r) = check_machine("blackjack") {
                return r;
            }
            prepay_gate!(spend_op_ids.iter());
            if bj["phase"].as_str() != Some("player") {
                return err(409, "not_in_play");
            }
            let next_bj = if action == "bj_hit" {
                casino_lib::bj_hit(&bj)
            } else {
                casino_lib::bj_stand(&bj)
            };
            let next = CasinoSession::Blackjack {
                bet,
                spend_op_ids,
                bj: next_bj.clone(),
                created_at,
            };
            casino_store_session(&state, &owner_key, Some(&next)).await;
            let player_total = casino_lib::bj_hand_value(&next_bj["playerHand"]).0;
            let is_settled =
                next_bj["phase"].as_str() == Some("settled") && !next_bj["result"].is_null();
            let final_view = if is_settled {
                casino_lib::public_session_view(&next)
            } else {
                Value::Null
            };
            let mut session_view = casino_lib::public_session_view(&next);
            if is_settled {
                let finished = casino_finish_session(
                    &state,
                    &owner_key,
                    &discord_id,
                    next.clone(),
                    &mut user_state,
                    now_ms() + 3_000,
                    false,
                )
                .await;
                if finished.is_none() {
                    casino_store_session(&state, &owner_key, None).await;
                    session_view = Value::Null;
                }
            }
            wb_ok(json!({
                "ok": true, "session": session_view, "final": final_view,
                "playerTotal": player_total,
            }))
        }
        "bj_double" => {
            let Some(CasinoSession::Blackjack {
                bet,
                mut spend_op_ids,
                bj,
                created_at,
            }) = loaded.clone()
            else {
                return if loaded.is_none() {
                    err(409, "no_session")
                } else {
                    err(409, "wrong_session")
                };
            };
            if let Err(r) = check_machine("blackjack") {
                return r;
            }
            if bj["phase"].as_str() != Some("player") || !casino_lib::bj_can_double(&bj) {
                return err(409, "cannot_double");
            }
            prepay_gate!([&spend_op_ids[0].clone()]);
            if bet > effective {
                return err(409, "not_enough_coins");
            }
            if bet.saturating_mul(2) > ECONOMY_AMOUNT_MAX {
                return err(409, "bet_too_large_to_double");
            }
            let (status, op) = casino_submit_spend(
                &state,
                &owner_key,
                &discord_id,
                bet,
                casino_lib::BLACKJACK_BET_REASON,
            )
            .await;
            match status {
                "unavailable" => return err(503, "economy_failed"),
                "failed" => return err(409, "bet_failed"),
                _ => {}
            }
            let new_id = op
                .as_ref()
                .and_then(|o| o["id"].as_str())
                .unwrap_or("")
                .to_string();
            spend_op_ids.push(new_id);
            let next_bj = casino_lib::bj_double_down(&bj);
            let next = CasinoSession::Blackjack {
                bet,
                spend_op_ids,
                bj: next_bj,
                created_at,
            };
            casino_store_session(&state, &owner_key, Some(&next)).await;
            let view = casino_lib::public_session_view(&next);
            wb_ok(json!({"ok": true, "session": view.clone(), "final": view}))
        }
        _ => err(400, "invalid_action"),
    }
}

// ------------------------------------------------------------ racing
// 原本: web/app/api/worldbox/racing/route.ts + racing-online.ts。
// レースは postMs から決定的に生成され保存しない（weblib racing）。
// オッズだけを odds:<postMs> にキャッシュし、馬券は mybets:<key>、
// 人気集計は bets:<postMs> に置く。精算は GET のたびに自分の分を行う。

fn racing_clean_bet(raw: &Value) -> Option<Value> {
    let bet_id = raw["betId"].as_str()?;
    let post_ms = raw["postMs"].as_i64()?;
    let horse_id = raw["horseId"].as_i64()?;
    let bet_type = raw["type"].as_str()?;
    if bet_type != "win" && bet_type != "place" {
        return None;
    }
    let amount = raw["amount"].as_i64()?;
    let spend_op_id = raw["spendOpId"].as_str()?;
    let settle = match raw["settle"].as_str() {
        Some("settled") => "settled",
        Some("void") => "void",
        _ => "open",
    };
    Some(json!({
        "betId": bet_id, "postMs": post_ms, "horseId": horse_id, "type": bet_type,
        "amount": amount,
        "oddsWin": raw["oddsWin"].as_f64().unwrap_or(0.0),
        "oddsPlace": raw["oddsPlace"].as_f64().unwrap_or(0.0),
        "spendOpId": spend_op_id, "settle": settle,
        "payout": if raw["payout"].is_number() { raw["payout"].clone() } else { Value::Null },
        "createdAt": raw["createdAt"].as_i64().unwrap_or(0),
    }))
}

fn racing_public_bet(bet: &Value) -> Value {
    let bet_type = bet["type"].as_str().unwrap_or("win");
    json!({
        "betId": bet["betId"],
        "postMs": bet["postMs"],
        "horseId": bet["horseId"],
        "horseName": racing_lib::horse_name(bet["horseId"].as_i64().unwrap_or(0)).unwrap_or(""),
        "type": bet_type,
        "amount": bet["amount"],
        "odds": if bet_type == "place" { bet["oddsPlace"].clone() } else { bet["oddsWin"].clone() },
        "settle": bet["settle"],
        "payout": bet["payout"],
    })
}

async fn racing_load_my_bets(state: &AppState, owner_key: &str) -> Vec<Value> {
    wb_kv_get_json(state, NS_RACING, &format!("mybets:{owner_key}"))
        .await
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(racing_clean_bet)
        .collect()
}

async fn racing_save_my_bets(state: &AppState, owner_key: &str, bets: &[Value]) -> bool {
    let mut sorted: Vec<Value> = bets.to_vec();
    sorted.sort_by(|a, b| {
        b["createdAt"]
            .as_i64()
            .unwrap_or(0)
            .cmp(&a["createdAt"].as_i64().unwrap_or(0))
    });
    sorted.truncate(60);
    wb_kv_set_string(
        state,
        NS_RACING,
        &format!("mybets:{owner_key}"),
        &Value::Array(sorted).to_string(),
    )
    .await
}

/// オッズをキャッシュから読む。壊れていれば推定し直して保存する。
async fn racing_load_odds(
    state: &AppState,
    post_ms: i64,
    core: &racing_lib::RaceCore,
) -> std::collections::HashMap<i64, racing_lib::HorseOdds> {
    if let Some(raw) = wb_kv_get_json(state, NS_RACING, &format!("odds:{post_ms}")).await {
        if let Some(obj) = raw.as_object() {
            let mut out = std::collections::HashMap::new();
            let mut valid = !obj.is_empty();
            for (k, v) in obj {
                let (Ok(id), Some(w), Some(p)) =
                    (k.parse::<i64>(), v["win"].as_f64(), v["place"].as_f64())
                else {
                    valid = false;
                    break;
                };
                out.insert(id, racing_lib::HorseOdds { win: w, place: p });
            }
            if valid {
                return out;
            }
        }
    }
    let odds = racing_lib::estimate_odds(core);
    let mut obj = Map::new();
    for (id, o) in &odds {
        obj.insert(id.to_string(), json!({"win": o.win, "place": o.place}));
    }
    wb_kv_set_string(
        state,
        NS_RACING,
        &format!("odds:{post_ms}"),
        &Value::Object(obj).to_string(),
    )
    .await;
    odds
}

async fn racing_load_popularity(state: &AppState, post_ms: i64) -> Vec<Value> {
    wb_kv_get_json(state, NS_RACING, &format!("bets:{post_ms}"))
        .await
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter(|row| {
            row["horseId"].is_number()
                && matches!(row["type"].as_str(), Some("win") | Some("place"))
                && row["amount"].is_number()
        })
        .collect()
}

/// 自分の馬券の精算（原本 settleMyBets）。変化があれば true。
async fn racing_settle_my_bets(
    state: &AppState,
    owner_key: &str,
    discord_id: &str,
    bets: &mut [Value],
    now: i64,
) -> bool {
    let mut changed = false;
    for bet in bets.iter_mut() {
        if bet["settle"].as_str() != Some("open") {
            continue;
        }
        let post_ms = bet["postMs"].as_i64().unwrap_or(0);
        if now < post_ms + racing_lib::RACE_DURATION_MS {
            continue;
        }
        let spend_op_id = bet["spendOpId"].as_str().unwrap_or("").to_string();
        let Some(op) = online3::find_economy_op(state, owner_key, &spend_op_id).await else {
            continue;
        };
        match op["status"].as_str() {
            Some("pending") => continue,
            Some("failed") => {
                bet["settle"] = json!("void");
                bet["payout"] = json!(0);
                changed = true;
            }
            Some("done") => {
                let core = racing_lib::generate_race_core(post_ms);
                let odds = racing_lib::HorseOdds {
                    win: bet["oddsWin"].as_f64().unwrap_or(0.0),
                    place: bet["oddsPlace"].as_f64().unwrap_or(0.0),
                };
                let payout = racing_lib::payout_for(
                    bet["type"].as_str().unwrap_or("win"),
                    bet["horseId"].as_i64().unwrap_or(0),
                    bet["amount"].as_i64().unwrap_or(0),
                    odds,
                    &core,
                );
                if payout > 0 {
                    let bet_id = bet["betId"].as_str().unwrap_or("").to_string();
                    let settle_id = format!("race-settle-{bet_id}");
                    if online3::find_economy_op(state, owner_key, &settle_id)
                        .await
                        .is_none()
                    {
                        let Some(op) = casino_build_op(
                            "gamble",
                            owner_key,
                            discord_id,
                            bet["amount"].as_i64().unwrap_or(0),
                            "horse_racing",
                            Some(payout.min(GAMBLE_PAYOUT_MAX)),
                            Some(vec![spend_op_id.clone()]),
                            &settle_id,
                        ) else {
                            continue;
                        };
                        if matches!(
                            online3::submit_economy_op(state, &op).await,
                            online3::SubmitResult::Unavailable
                        ) {
                            continue;
                        }
                    }
                }
                bet["settle"] = json!("settled");
                bet["payout"] = json!(payout);
                changed = true;
            }
            _ => continue,
        }
    }
    changed
}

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
    let now = now_ms();
    let mut bets = racing_load_my_bets(&state, &owner_key).await;
    if racing_settle_my_bets(&state, &owner_key, &session.id, &mut bets, now).await {
        racing_save_my_bets(&state, &owner_key, &bets).await;
    }
    let Some(balance) = read_user_balance(&state, &session.id).await else {
        return err(503, "economy_unavailable");
    };
    let sched = racing_lib::schedule_at(now);
    // 次レース
    let next_core = racing_lib::generate_race_core(sched.next_post_ms);
    let next_odds = racing_load_odds(&state, sched.next_post_ms, &next_core).await;
    let popularity = racing_load_popularity(&state, sched.next_post_ms).await;
    let mut pop_counts: std::collections::HashMap<i64, (i64, i64)> =
        std::collections::HashMap::new();
    for row in &popularity {
        let id = row["horseId"].as_i64().unwrap_or(0);
        let entry = pop_counts.entry(id).or_default();
        if row["type"].as_str() == Some("place") {
            entry.1 += 1;
        } else {
            entry.0 += 1;
        }
    }
    let next_entries: Vec<Value> = next_core
        .entries
        .iter()
        .map(|e| {
            let (win_pop, place_pop) = pop_counts.get(&e.horse.id).copied().unwrap_or((0, 0));
            let odds = next_odds
                .get(&e.horse.id)
                .copied()
                .unwrap_or(racing_lib::HorseOdds {
                    win: 0.0,
                    place: 0.0,
                });
            json!({
                "gate": e.gate,
                "horseId": e.horse.id,
                "name": e.horse.name,
                "sex": e.horse.sex,
                "age": e.horse.age,
                "coat": e.horse.coat,
                "style": e.horse.style,
                "form": racing_lib::recent_form(e.horse.id, sched.next_post_ms, 3)
                    .iter()
                    .map(|f| json!([f.placing, f.field_size]))
                    .collect::<Vec<_>>(),
                "popularity": {"win": win_pop, "place": place_pop},
                "odds": {"win": odds.win, "place": odds.place},
            })
        })
        .collect();
    let next = json!({
        "postMs": sched.next_post_ms,
        "closesAtMs": sched.next_post_ms - racing_lib::BET_CLOSE_BEFORE_MS,
        "bettingOpen": racing_lib::is_betting_open(sched.next_post_ms, now),
        "track": next_core.track.name,
        "surface": next_core.surface,
        "distanceM": next_core.distance_m,
        "going": next_core.going,
        "entries": next_entries,
    });
    // 進行中レース
    let running = sched.running_post_ms.map(|post_ms| {
        let core = racing_lib::generate_race_core(post_ms);
        json!({
            "postMs": post_ms,
            "endsAtMs": post_ms + racing_lib::RACE_DURATION_MS,
            "track": core.track.name,
            "entries": core.entries.iter().map(|e| json!({
                "gate": e.gate, "horseId": e.horse.id, "name": e.horse.name, "coat": e.horse.coat,
            })).collect::<Vec<_>>(),
        })
    });
    // 直近レース結果
    let last_core = racing_lib::generate_race_core(sched.last_post_ms);
    let last = json!({
        "postMs": sched.last_post_ms,
        "track": last_core.track.name,
        "surface": last_core.surface,
        "distanceM": last_core.distance_m,
        "going": last_core.going,
        "placings": last_core.placings.iter().enumerate().map(|(i, id)| json!({
            "place": i + 1,
            "horseId": id,
            "name": racing_lib::horse_name(*id).unwrap_or(""),
            "margin": if i == 0 { String::new() } else { last_core.margins.get(id).cloned().unwrap_or_default() },
        })).collect::<Vec<_>>(),
    });
    let my_bets: Vec<Value> = bets.iter().take(20).map(racing_public_bet).collect();
    wb_ok(json!({
        "balance": balance,
        "serverNow": now,
        "next": next,
        "running": running,
        "last": last,
        "myBets": my_bets,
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
    let owner_key = wb_owner_key(&session);
    let discord_id = session.id.clone();
    let _guard = wb_user_lock(&owner_key).await;
    if !enabled(&state) {
        return err(503, "economy_unavailable");
    }
    if my_station(&state, &owner_key).await != Some("race") {
        return err(409, "not_at_racecourse");
    }
    let now = now_ms();
    // 馬券の形式検証（原本 validateBet 相当）
    let post_ms = fields["postMs"].as_i64();
    let horse_id = fields["horseId"].as_i64();
    let bet_type = fields["type"].as_str().unwrap_or("");
    let amount = racing_lib::validate_bet_amount(&fields["amount"]);
    let client_bet_id = fields["clientBetId"].as_str().unwrap_or("");
    let bet_id_valid = (8..=64).contains(&client_bet_id.len())
        && client_bet_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-');
    let (Some(post_ms), Some(horse_id), Some(amount)) = (post_ms, horse_id, amount) else {
        return err(400, "invalid_bet");
    };
    if (bet_type != "win" && bet_type != "place") || !bet_id_valid {
        return err(400, "invalid_bet");
    }
    let sched = racing_lib::schedule_at(now);
    if post_ms != sched.next_post_ms || !racing_lib::is_betting_open(post_ms, now) {
        return err(409, "betting_closed");
    }
    let core = racing_lib::generate_race_core(post_ms);
    if !core.entries.iter().any(|e| e.horse.id == horse_id) {
        return err(400, "invalid_bet");
    }
    let mut bets = racing_load_my_bets(&state, &owner_key).await;
    if let Some(existing) = bets
        .iter()
        .find(|b| b["betId"].as_str() == Some(client_bet_id))
    {
        return wb_ok(json!({
            "ok": true, "bet": racing_public_bet(existing), "duplicated": true,
        }));
    }
    let odds_map = racing_load_odds(&state, post_ms, &core).await;
    let Some(odds) = odds_map.get(&horse_id).copied() else {
        return err(400, "invalid_bet");
    };
    // 先払い spend（既にあれば再提出しない）
    let spend_op_id = format!("race-bet-{client_bet_id}");
    if online3::find_economy_op(&state, &owner_key, &spend_op_id)
        .await
        .is_none()
    {
        let Some(op) = casino_build_op(
            "spend",
            &owner_key,
            &discord_id,
            amount,
            "horse_racing_bet",
            None,
            None,
            &spend_op_id,
        ) else {
            return err(503, "economy_unavailable");
        };
        match online3::submit_economy_op(&state, &op).await {
            online3::SubmitResult::Unavailable => return err(503, "economy_unavailable"),
            online3::SubmitResult::Failed(_) => return err(409, "bet_failed"),
            _ => {}
        }
    }
    let bet = json!({
        "betId": client_bet_id, "postMs": post_ms, "horseId": horse_id,
        "type": bet_type, "amount": amount,
        "oddsWin": odds.win, "oddsPlace": odds.place,
        "spendOpId": spend_op_id, "settle": "open", "payout": Value::Null,
        "createdAt": now,
    });
    bets.push(bet.clone());
    racing_save_my_bets(&state, &owner_key, &bets).await;
    // 人気集計へ append
    let mut popularity = racing_load_popularity(&state, post_ms).await;
    popularity.push(json!({"horseId": horse_id, "type": bet_type, "amount": amount}));
    wb_kv_set_string(
        &state,
        NS_RACING,
        &format!("bets:{post_ms}"),
        &Value::Array(popularity).to_string(),
    )
    .await;
    wb_ok(json!({"ok": true, "bet": racing_public_bet(&bet)}))
}

// ------------------------------------------------------------ mobs
// 原本: web/app/api/worldbox/mobs/route.ts + mobs-online.ts。
// GET は空間ごとに配置を再計算して保存済み状態を重ねる。POST attack は
// 配置の実在検証 → 距離検証 → mob:<key> ロック内で applyMobAttack →
// ダンジョン/遺跡の後処理 → プロフィール更新（剣の摩耗・熟練・キル数）
// → ボス共闘報酬と Discord 通知までを行う。
// 既知の差分: ダンジョン/洞窟の雑魚配置は g2 lib が mobs を公開して
// いないため、ダンジョンはボス・番人のみ、洞窟は配置なし。

fn mobs_clamp_param(
    query: &HashMap<String, String>,
    name: &str,
    min: i64,
    max: i64,
    default: i64,
) -> i64 {
    query
        .get(name)
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(default)
        .clamp(min, max)
}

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
    let x0 = mobs_clamp_param(
        &query,
        "x0",
        -lib::WORLD_COORD_LIMIT,
        lib::WORLD_COORD_LIMIT,
        0,
    );
    let y0 = mobs_clamp_param(
        &query,
        "y0",
        -lib::WORLD_COORD_LIMIT,
        lib::WORLD_COORD_LIMIT,
        0,
    );
    let x1 = mobs_clamp_param(&query, "x1", x0, (x0 + 127).min(lib::WORLD_COORD_LIMIT), x0);
    let y1 = mobs_clamp_param(&query, "y1", y0, (y0 + 127).min(lib::WORLD_COORD_LIMIT), y0);
    let now = now_ms();
    let space = query
        .get("space")
        .cloned()
        .unwrap_or_else(|| "world".to_string());
    let self_id = lib::presence_id_for(&owner_key);
    let mut states = Map::new();
    let mut extra = Map::new();
    if space.starts_with("ruins:") {
        let placed = placed_mobs_in_space(&state, &owner_key, &space).await;
        for m in &placed {
            if let Some(st) = load_mob_state(&state, &m.key).await {
                if st.dead_until.map(|d| now < d).unwrap_or(true) {
                    states.insert(m.key.clone(), st.to_value());
                }
            }
        }
        let personal = load_ruins_personal_typed(&state, &space, &owner_key).await;
        extra.insert("summons".into(), Value::Array(personal.summons.clone()));
    } else if space.starts_with("dungeon:") {
        let placed = placed_mobs_in_space(&state, &owner_key, &space).await;
        for m in &placed {
            if let Some(st) = load_mob_state(&state, &m.key).await {
                if st.dead_until.map(|d| now < d).unwrap_or(true) {
                    states.insert(m.key.clone(), st.to_value());
                }
            }
        }
        let party = load_party_of(&state, &owner_key).await;
        let pkey = lib::party_key_of(party.as_ref(), &owner_key);
        let size = match dungeon_floor1_space(&space) {
            Some(f1) => load_dungeon_session_typed(&state, &f1, &pkey)
                .await
                .map(|ds| ds.size)
                .unwrap_or(1),
            None => 1,
        };
        extra.insert(
            "hpScale".into(),
            json!(crate::weblib::worldbox::g2::instances::dungeon_hp_scale(
                size
            )),
        );
    } else if space.starts_with("cave:") {
        // 洞窟の配置は g2 lib 未公開のため状態のみ（キー前置で絞る）
        for (key, raw) in wb_kv_list(&state, NS_MOBS).await {
            if key.starts_with(&format!("{space}|")) {
                if let Some(st) = combat_lib::parse_mob_state(Some(&raw)) {
                    if st.dead_until.map(|d| now < d).unwrap_or(true) {
                        states.insert(key, st.to_value());
                    }
                }
            }
        }
    } else {
        use crate::weblib::worldbox::g2::mapgen::MAP_SEED;
        let night = crate::weblib::worldbox::g2::util::is_night_phase(
            crate::weblib::worldbox::g2::util::phase_at_time(now as f64 / 1000.0),
        );
        let placed = combat_lib::visible_mobs(MAP_SEED as i64, x0, y0, x1, y1, night);
        for m in placed {
            let key = combat_lib::mob_key_of(m.mob_id, m.x, m.y);
            if let Some(st) = load_mob_state(&state, &key).await {
                if st.dead_until.map(|d| now < d).unwrap_or(true) {
                    states.insert(key, st.to_value());
                }
            }
        }
    }
    let mut out = Map::new();
    out.insert("states".into(), Value::Object(states));
    out.insert("selfId".into(), json!(self_id));
    for (k, v) in extra {
        out.insert(k, v);
    }
    wb_ok(Value::Object(out))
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
    if fields["action"].as_str() != Some("attack") {
        return err(400, "invalid_request");
    }
    let (Some(fx), Some(fy)) = (fields["x"].as_f64(), fields["y"].as_f64()) else {
        return err(400, "invalid_request");
    };
    let mob_id = fields["mobId"].as_str().unwrap_or("");
    let Some(def) = crate::weblib::worldbox::g4::mobs_data::mob_by_id(mob_id) else {
        return err(400, "unknown_mob");
    };
    let (x, y) = (fx.floor() as i64, fy.floor() as i64);
    if x.abs() > lib::WORLD_COORD_LIMIT || y.abs() > lib::WORLD_COORD_LIMIT {
        return err(400, "unknown_mob");
    }
    let owner_key = wb_owner_key(&session);
    let now = now_ms();
    let space = fields["space"].as_str().unwrap_or("world").to_string();
    let mut rng_state = rng_seed();
    let mut rng = move || rng_next(&mut rng_state);

    // ---- 空間ごとの配置検証と実効 def・キーの決定
    let mut eff_def = *def;
    let mut key = combat_lib::mob_key_of(mob_id, x, y);
    let mut is_boss_anchor = false;
    let mut is_key_holder = false;
    if let Some(iref) = crate::weblib::worldbox::g2::instances::parse_instance_space(&space) {
        match iref.kind.as_str() {
            "dungeon" => {
                let floor1 = dungeon_floor1_space(&space).unwrap_or_default();
                let party = load_party_of(&state, &owner_key).await;
                let pkey = lib::party_key_of(party.as_ref(), &owner_key);
                let Some(ds) = load_dungeon_session_typed(&state, &floor1, &pkey).await else {
                    return err(409, "no_session");
                };
                if !ds.members.iter().any(|m| m == &owner_key)
                    || ds.departed.iter().any(|m| m == &owner_key)
                    || ds.dead.iter().any(|m| m == &owner_key)
                {
                    return err(409, "no_session");
                }
                // ゲート判定（原本 dungeonGateSatisfied）
                let floor_no = iref.layer + 1;
                if floor_no >= 2 {
                    let mut ranks = Vec::new();
                    for m in &ds.members {
                        let mp = load_profile(&state, m).await;
                        let mrole = mp["role"].as_str().unwrap_or("free").to_string();
                        ranks.push(lib::mastery_rank_of(&mp, &mrole));
                    }
                    let gate = if floor_no >= 4 { "boss" } else { "floor2" };
                    if !lib::party_gate_satisfied(&ranks, gate) {
                        return err(409, "gate_locked");
                    }
                }
                let placed = placed_mobs_in_space(&state, &owner_key, &space).await;
                let Some(target) = placed
                    .iter()
                    .find(|m| m.mob_id == mob_id && m.anchor_x == x && m.anchor_y == y)
                else {
                    return err(400, "unknown_mob");
                };
                is_boss_anchor = target.is_boss;
                is_key_holder = target.is_key_holder;
                if is_boss_anchor {
                    if iref.layer >= 1
                        && ds.floor_boss_dead.get(&iref.layer.to_string()).copied() != Some(true)
                    {
                        return err(409, "gate_locked");
                    }
                    let floor_data = crate::weblib::worldbox::g2::instances::build_dungeon_floor(
                        crate::weblib::worldbox::g2::mapgen::MAP_SEED as i64,
                        iref.entrance_x,
                        iref.entrance_y,
                        iref.layer,
                    );
                    if !floor_data.doors.is_empty()
                        && ds.doors.get(&format!("{}:0", iref.layer)).copied() != Some(true)
                    {
                        return err(409, "door_locked");
                    }
                }
                eff_def.hp = ((def.hp as f64
                    * crate::weblib::worldbox::g2::instances::dungeon_hp_scale(ds.size))
                .round() as i64)
                    .max(1);
                key = target.key.clone();
                let _ = floor_no;
            }
            "cave" => {
                // 洞窟の配置は g2 lib 未公開のため実在検証ができない
                return err(400, "unknown_mob");
            }
            "ruins" => {
                let placed = placed_mobs_in_space(&state, &owner_key, &space).await;
                let Some(target) = placed
                    .iter()
                    .find(|m| m.mob_id == mob_id && m.anchor_x == x && m.anchor_y == y)
                else {
                    return err(400, "unknown_mob");
                };
                key = target.key.clone();
            }
            _ => return err(400, "unknown_mob"),
        }
    } else {
        if def.instance_only.is_some() {
            return err(400, "unknown_mob");
        }
        use crate::weblib::worldbox::g2::mapgen::MAP_SEED;
        if !combat_lib::mob_exists_at(MAP_SEED as i64, mob_id, x, y, false)
            && !combat_lib::mob_exists_at(MAP_SEED as i64, mob_id, x, y, true)
        {
            return err(400, "unknown_mob");
        }
    }

    // ---- 位置と距離
    let reported_pos = match (fields["px"].as_f64(), fields["py"].as_f64()) {
        (Some(px), Some(py)) if px.is_finite() && py.is_finite() => Some((px, py)),
        _ => None,
    };
    let Some(pos) = actor_pos_in_space(&state, &owner_key, &space, reported_pos).await else {
        return err(409, "position_unknown");
    };
    let rep = match (fields["mx"].as_f64(), fields["my"].as_f64()) {
        (Some(mx), Some(my)) => Some((mx, my)),
        _ => None,
    };
    let resolved = combat_lib::resolve_mob_position(
        def.id,
        x,
        y,
        def.size,
        def.biomes.first().copied().unwrap_or("plains"),
        rep,
    );
    if combat_lib::mob_distance(
        pos.0.floor() as i64,
        pos.1.floor() as i64,
        def.size,
        resolved.x,
        resolved.y,
    ) > combat_lib::MOB_ATTACK_MAX_DISTANCE
    {
        return err(409, "too_far");
    }

    // ---- 攻撃適用（mob:<key> ロック内）
    let profile_before = load_profile(&state, &owner_key).await;
    let attack_power = lib::player_attack(&profile_before) as f64
        * if profile_before["role"].as_str() == Some("blade") {
            lib::BLADE_ATTACK_MULT
        } else {
            1.0
        };
    let outcome = {
        let _mob_guard = wb_user_lock(&format!("mob:{key}")).await;
        let mstate = load_mob_state(&state, &key).await;
        let outcome = combat_lib::apply_mob_attack(
            &eff_def,
            mstate.as_ref(),
            attack_power,
            now,
            &mut rng,
            Some(&key),
            Some(&owner_key),
        );
        match outcome {
            Ok(o) => {
                if !store_mob_state(&state, &key, Some(&o.state)).await {
                    return err(500, "mobs_failed");
                }
                o
            }
            Err(e) => return err(409, e),
        }
    };
    let mut gained = outcome.gained.clone();
    if outcome.dead && is_key_holder {
        *gained.entry("dungeon_key".to_string()).or_insert(0) += 1;
    }

    // ---- ダンジョン後処理
    let mut deepest_clear = false;
    if outcome.dead && is_boss_anchor && space.starts_with("dungeon:") {
        if let Some(floor1) = dungeon_floor1_space(&space) {
            let party = load_party_of(&state, &owner_key).await;
            let pkey = lib::party_key_of(party.as_ref(), &owner_key);
            if let Some(mut ds) = load_dungeon_session_typed(&state, &floor1, &pkey).await {
                let floor_no = crate::weblib::worldbox::g2::instances::parse_instance_space(&space)
                    .map(|r| r.layer + 1)
                    .unwrap_or(1);
                ds.floor_boss_dead.insert(floor_no.to_string(), true);
                if floor_no >= 4 {
                    ds.boss_dead = true;
                    deepest_clear = true;
                }
                store_dungeon_session_typed(&state, &floor1, &ds).await;
                if deepest_clear {
                    // メンバー全員へ週1回の踏破報酬（決定的 ID）
                    let week = crate::weblib::worldbox::g2::instances::week_key_of(now);
                    for member in &ds.members {
                        if ds.departed.iter().any(|m| m == member)
                            || ds.dead.iter().any(|m| m == member)
                        {
                            continue;
                        }
                        let claim_key = format!("dungeonclear:{member}");
                        let claimed = wb_kv_get_json(&state, NS_INSTANCES, &claim_key)
                            .await
                            .map(|v| v["week"].as_str() == Some(week.as_str()))
                            .unwrap_or(false);
                        if claimed {
                            continue;
                        }
                        let member_discord = member.strip_prefix("discord:").unwrap_or("");
                        if member_discord.is_empty() {
                            continue;
                        }
                        let op_id = format!("dungeon-clear-{week}-{member_discord}");
                        if tourney_enqueue_earn_once(
                            &state,
                            member,
                            member_discord,
                            crate::weblib::worldbox::g2::instances::DUNGEON_CLEAR_EARN,
                            "dungeon_clear",
                            &op_id,
                        )
                        .await
                        {
                            wb_kv_set_json(
                                &state,
                                NS_INSTANCES,
                                &claim_key,
                                &json!({"week": week}),
                            )
                            .await;
                        }
                    }
                }
            }
        }
    }
    // ---- 遺跡後処理
    if outcome.dead && space.starts_with("ruins:") {
        let mut personal = load_ruins_personal_typed(&state, &space, &owner_key).await;
        let before = personal.summons.len();
        personal.summons.retain(|s| {
            !(s["mobId"].as_str() == Some(mob_id)
                && s["x"].as_i64() == Some(x)
                && s["y"].as_i64() == Some(y))
        });
        if personal.summons.len() != before {
            store_ruins_personal_typed(&state, &space, &owner_key, &personal).await;
        }
    }

    // ---- プロフィール更新（ユーザー単位ロック）
    let (profile_after, broke) = {
        let _guard = wb_user_lock(&owner_key).await;
        let cur = load_profile(&state, &owner_key).await;
        let wear = crate::weblib::worldbox::g2::inv::wear_tool(&cur, "sword");
        let mut next = wear.profile.clone();
        for (item, n) in &gained {
            next = crate::weblib::worldbox::g3::profile::add_item(&next, item, *n);
        }
        if outcome.dead {
            if next["role"].as_str() == Some("blade") {
                next = add_mastery(&next, "blade", 3);
            }
            next = crate::weblib::worldbox::g3::profile::bump_profile_stat(&next, "kills", 1);
            if def.size >= combat_lib::BOSS_ASSIST_MIN_SIZE || is_boss_anchor {
                next =
                    crate::weblib::worldbox::g3::profile::bump_profile_stat(&next, "bossKills", 1);
            }
            if deepest_clear {
                next =
                    crate::weblib::worldbox::g3::profile::bump_profile_stat(&next, "dungeons", 1);
            }
        }
        let stored = store_profile(&state, &owner_key, &next).await;
        (if stored { Some(next) } else { None }, wear.broke_item_id)
    };
    // 進捗効果（combat 目標）
    if let Some(after) = &profile_after {
        let actor_name = {
            let n = session.username.trim();
            if n.is_empty() {
                "冒険者".to_string()
            } else {
                n.to_string()
            }
        };
        online3::dispatch_progress_effects(
            state.clone(),
            owner_key.clone(),
            actor_name,
            profile_before.clone(),
            after.clone(),
            Some("combat"),
            if outcome.dead { 1 } else { 0 },
            now,
        );
    }
    // ---- ボス共闘報酬（best-effort）
    if outcome.dead && !outcome.assisters.is_empty() {
        for assister in &outcome.assisters {
            let _g = wb_user_lock(assister).await;
            let loot = combat_lib::roll_boss_assist_loot(def, &mut rng);
            if loot.is_empty() {
                continue;
            }
            let ap = load_profile(&state, assister).await;
            let mut anext = ap.clone();
            for (item, n) in &loot {
                anext = crate::weblib::worldbox::g3::profile::add_item(&anext, item, *n);
            }
            let _ = store_profile(&state, assister, &anext).await;
        }
    }
    // ---- Discord 通知
    if outcome.dead {
        let nations_state = load_nations(&state).await;
        let guild_id = nations_state
            .members
            .get(&owner_key)
            .and_then(|m| m["nationId"].as_str().map(|s| s.to_string()));
        let actor_name = {
            let n = session.username.trim();
            if n.is_empty() {
                "冒険者".to_string()
            } else {
                n.to_string()
            }
        };
        if deepest_clear {
            online3::enqueue_union_discord_event(
                &state,
                guild_id.as_deref(),
                "ダンジョン制覇",
                &format!(
                    "{actor_name} たちがダンジョン最深部（{}）を踏破しました",
                    def.name
                ),
                None,
            )
            .await;
        } else if def.size >= combat_lib::BOSS_ASSIST_MIN_SIZE && space == "world" {
            let mut body = format!(
                "{actor_name} が {}（座標 {x}, {y}）を討伐しました",
                def.name
            );
            if !outcome.assisters.is_empty() {
                body += &format!("（共闘 {}人）", outcome.assisters.len() + 1);
            }
            online3::enqueue_union_discord_event(
                &state,
                guild_id.as_deref(),
                "討伐速報",
                &body,
                None,
            )
            .await;
        }
    }

    let gained_json = Value::Object(
        gained
            .iter()
            .map(|(k, v)| (k.clone(), json!(v)))
            .collect::<Map<String, Value>>(),
    );
    let mut out = json!({
        "ok": true, "key": key, "hp": outcome.hp, "maxHp": eff_def.hp,
        "dead": outcome.dead, "gained": gained_json,
    });
    if outcome.dead {
        out["deadUntil"] = json!(outcome.state.dead_until);
    }
    if !outcome.assisters.is_empty() {
        out["assistCount"] = json!(outcome.assisters.len());
    }
    if let Some(after) = &profile_after {
        out["profile"] = after.clone();
    }
    if let Some(b) = &broke {
        out["broke"] = json!(b);
    }
    wb_ok(out)
}

// ------------------------------------------------------------ vitals
// 原本: web/app/api/worldbox/vitals/route.ts + vitals.ts。
// 状態の正は profile。sync は stepVitals 精算 + pendingTeleport /
// lastDeath の配送、damage / pvp / hazard は被弾適用、死亡時は
// settleDeath（ダンジョン内は入口前リスポーン、それ以外は
// ベッド→休憩→国のマーク→原点）で応答する。

/// セーブの読み書きとプレゼンス設置（g2 api の shared と同形式。
/// あちらは private module のため、weblib g1 を使って同等に実装する）。
async fn load_save_typed(
    state: &AppState,
    owner_key: &str,
) -> Option<crate::weblib::worldbox::g1::save::WorldBoxState> {
    let raw = wb_kv_get_string(state, "worldbox_save", owner_key).await;
    crate::weblib::worldbox::g1::save::parse_save(raw.as_deref())
}

async fn store_save_typed(
    state: &AppState,
    owner_key: &str,
    save: &crate::weblib::worldbox::g1::save::WorldBoxState,
    tp_at: Option<i64>,
) -> bool {
    let text = crate::weblib::worldbox::g1::save::serialize_save(save, tp_at);
    wb_kv_set_string(state, "worldbox_save", owner_key, &text).await
}

#[allow(clippy::too_many_arguments)]
async fn put_presence_local(
    state: &AppState,
    owner_key: &str,
    name: &str,
    x: f64,
    y: f64,
    space: &str,
    ts: i64,
    tp_ts: Option<i64>,
) -> bool {
    let mut m = Map::new();
    m.insert("name".into(), json!(name));
    m.insert("x".into(), json!(x));
    m.insert("y".into(), json!(y));
    m.insert("vx".into(), json!(0));
    m.insert("vy".into(), json!(0));
    m.insert("face".into(), json!(1));
    m.insert("space".into(), json!(space));
    m.insert("ts".into(), json!(ts));
    if let Some(tp) = tp_ts.filter(|t| *t > 0) {
        m.insert("tpTs".into(), json!(tp));
    }
    wb_kv_set_string(state, NS_PRESENCE, owner_key, &Value::Object(m).to_string()).await
}

async fn move_presence_and_save(
    state: &AppState,
    owner_key: &str,
    name: &str,
    space: &str,
    x: f64,
    y: f64,
    now: i64,
) -> bool {
    use crate::weblib::worldbox::g1::save::WorldBoxState;
    let old = load_save_typed(state, owner_key).await;
    let save = WorldBoxState {
        space: space.to_string(),
        x,
        y,
        world_return: old.as_ref().and_then(|s| s.world_return),
    };
    let ok_save = store_save_typed(state, owner_key, &save, Some(now)).await;
    let pname = if name.trim().is_empty() {
        "プレイヤー"
    } else {
        name.trim()
    };
    let ok_presence =
        put_presence_local(state, owner_key, pname, x, y, space, now, Some(now)).await;
    ok_save && ok_presence
}

/// 所属国のマーク中心（原本 unionMarkOf）。
async fn union_mark_of(state: &AppState, owner_key: &str) -> Option<(f64, f64)> {
    let nations_state = load_nations(state).await;
    let membership = nations_state.members.get(owner_key)?;
    let guild_id = membership["nationId"].as_str()?;
    let nation = nations_state.nations.get(guild_id)?;
    let mark = nation.get("mark")?;
    if mark.is_null() {
        return None;
    }
    Some((mark["x"].as_f64()? + 0.5, mark["y"].as_f64()? + 0.5))
}

/// 死亡処理（原本 settleDeath）。成功時は応答 JSON、保存失敗時はエラー応答。
async fn settle_death(
    state: &AppState,
    owner_key: &str,
    profile: &Value,
    now: i64,
    name: &str,
) -> Result<Value, Response> {
    let saved = load_save_typed(state, owner_key).await;
    if let Some(sv) = &saved {
        record_death(state, owner_key, name, &sv.space, sv.x, sv.y, now).await;
    }
    let (revived, dropped_map) = vitals_lib::apply_death(profile, now);
    let dropped = Value::Object(dropped_map);
    let dungeon = saved.as_ref().and_then(|sv| {
        crate::weblib::worldbox::g2::instances::parse_instance_space(&sv.space)
            .filter(|r| r.kind == "dungeon")
    });
    if let Some(iref) = dungeon {
        let sv = saved.as_ref().unwrap();
        if let Some(floor1) = dungeon_floor1_space(&sv.space) {
            let party = load_party_of(state, owner_key).await;
            let pkey = lib::party_key_of(party.as_ref(), owner_key);
            if let Some(mut ds) = load_dungeon_session_typed(state, &floor1, &pkey).await {
                if ds.members.iter().any(|m| m == owner_key) {
                    if !ds.dead.iter().any(|m| m == owner_key) {
                        ds.dead.push(owner_key.to_string());
                    }
                    if crate::weblib::worldbox::g2::instances::dungeon_session_closed(&ds) {
                        let key = crate::weblib::worldbox::g2::instances::dungeon_session_key(
                            &floor1, &pkey,
                        );
                        wb_kv_delete(state, NS_INSTANCES, &key).await;
                    } else {
                        store_dungeon_session_typed(state, &floor1, &ds).await;
                    }
                }
            }
        }
        let front = sv
            .world_return
            .map(|p| (p.x, p.y))
            .unwrap_or((iref.entrance_x as f64 + 0.5, iref.entrance_y as f64 + 0.5));
        if !store_profile(state, owner_key, &revived).await {
            return Err(err(503, "store_failed"));
        }
        move_presence_and_save(state, owner_key, name, "world", front.0, front.1, now).await;
        return Ok(json!({
            "profile": revived, "died": true, "dropped": dropped,
            "respawn": {"x": front.0, "y": front.1, "source": "entrance"},
        }));
    }
    let mark = union_mark_of(state, owner_key).await;
    let ((px, py), source) = vitals_lib::resolve_respawn_point(&revived, mark, (0.5, 0.5));
    if !store_profile(state, owner_key, &revived).await {
        return Err(err(503, "store_failed"));
    }
    move_presence_and_save(state, owner_key, name, "world", px, py, now).await;
    Ok(json!({
        "profile": revived, "died": true, "dropped": dropped,
        "respawn": {"x": px, "y": py, "source": source},
    }))
}

/// PvP 被害者の死亡処理（原本 settleVictimDeath）: pendingTeleport と
/// lastDeath を対で残して保存する。保存失敗時は None。
async fn settle_victim_death(
    state: &AppState,
    owner_key: &str,
    profile: &Value,
    now: i64,
    name: &str,
) -> Option<Value> {
    let saved = load_save_typed(state, owner_key).await;
    if let Some(sv) = &saved {
        record_death(state, owner_key, name, &sv.space, sv.x, sv.y, now).await;
    }
    let (mut next, dropped_map) = vitals_lib::apply_death(profile, now);
    let mark = union_mark_of(state, owner_key).await;
    let ((px, py), _source) = vitals_lib::resolve_respawn_point(&next, mark, (0.5, 0.5));
    next["pendingTeleport"] = json!({"space": "world", "x": px, "y": py});
    next["lastDeath"] = json!({"at": now, "dropped": Value::Object(dropped_map)});
    if store_profile(state, owner_key, &next).await {
        Some(next)
    } else {
        None
    }
}

async fn vitals_post(state: Arc<AppState>, headers: HeaderMap, uri: Uri, body: Bytes) -> Response {
    if !wb_same_origin(&state, &headers, &uri) {
        return err(403, "forbidden");
    }
    let Some(session) = wb_session(&state, &headers) else {
        return err(401, "unauthorized");
    };
    if !enabled(&state) {
        return err(503, "profile_unavailable");
    }
    let Some(data) = wb_parse_body(&body) else {
        return err(400, "invalid_request");
    };
    let owner_key = wb_owner_key(&session);
    let name = session.username.clone();
    let action = data["action"].as_str().unwrap_or("");
    let now = now_ms();
    let reported = match (data["px"].as_f64(), data["py"].as_f64()) {
        (Some(x), Some(y)) => Some((x, y)),
        _ => None,
    };
    let space = data["space"].as_str().unwrap_or("world").to_string();
    let mut rng_state = rng_seed();
    let mut rng = move || rng_next(&mut rng_state);

    match action {
        "sync" => {
            // sync の現在位置は x/y フィールドで申告される（原本）
            let sync_reported = match (data["x"].as_f64(), data["y"].as_f64()) {
                (Some(x), Some(y)) if x.is_finite() && y.is_finite() => Some((x, y)),
                _ => reported,
            };
            let _guard = wb_user_lock(&owner_key).await;
            let profile = load_profile(&state, &owner_key).await;
            let cur = actor_pos_in_space(&state, &owner_key, &space, sync_reported).await;
            let prev = match (
                profile["vitalX"].as_f64(),
                profile["vitalY"].as_f64(),
                profile["vitalSpace"].as_str(),
            ) {
                (Some(x), Some(y), Some(s)) => Some((x, y, s.to_string())),
                _ => None,
            };
            let vital_at = profile["vitalAt"].as_i64().unwrap_or(0);
            let elapsed_sec = if vital_at > 0 {
                (now - vital_at).max(0) as f64 / 1000.0
            } else {
                0.0
            };
            let activity = vitals_lib::activity_for_window(
                prev.as_ref().map(|(x, y, s)| (*x, *y, s.as_str())),
                cur.map(|(x, y)| (x, y, space.as_str())),
                elapsed_sec,
            );
            let (mut next, died) = vitals_lib::step_vitals(&profile, now, activity);
            if let Some((cx, cy)) = cur {
                next["vitalX"] = json!(cx);
                next["vitalY"] = json!(cy);
                next["vitalSpace"] = json!(space);
            }
            if died {
                return match settle_death(&state, &owner_key, &next, now, &name).await {
                    Ok(v) => wb_ok(v),
                    Err(r) => r,
                };
            }
            // pendingTeleport（+ lastDeath）の配送
            let tp = next["pendingTeleport"].clone();
            if tp.is_object() {
                let (tx, ty, tspace) = (
                    tp["x"].as_f64().unwrap_or(0.5),
                    tp["y"].as_f64().unwrap_or(0.5),
                    tp["space"].as_str().unwrap_or("world").to_string(),
                );
                if move_presence_and_save(&state, &owner_key, &name, &tspace, tx, ty, now).await {
                    next["pendingTeleport"] = Value::Null;
                    if !next["lastDeath"].is_null() {
                        next["lastDeath"] = Value::Null;
                    }
                }
            }
            if next != profile && !store_profile(&state, &owner_key, &next).await {
                return err(503, "store_failed");
            }
            wb_ok(json!({"profile": next, "died": false}))
        }
        "damage" => {
            let _guard = wb_user_lock(&owner_key).await;
            let profile = load_profile(&state, &owner_key).await;
            let mob_id = data["mobId"].as_str().unwrap_or("");
            let Some(def) = crate::weblib::worldbox::g4::mobs_data::mob_by_id(mob_id) else {
                return err(400, "unknown_mob");
            };
            if def.temperament == "passive" || def.attack <= 0 {
                return err(400, "unknown_mob");
            }
            let (Some(fx), Some(fy)) = (data["x"].as_f64(), data["y"].as_f64()) else {
                return err(400, "invalid_request");
            };
            let (ax, ay) = (fx.floor() as i64, fy.floor() as i64);
            if ax.abs() > lib::WORLD_COORD_LIMIT || ay.abs() > lib::WORLD_COORD_LIMIT {
                return err(400, "unknown_mob");
            }
            let in_dungeon = space.starts_with("dungeon:");
            let in_cave = space.starts_with("cave:");
            let in_ruins = space.starts_with("ruins:");
            if (def.instance_only.is_some() && !in_cave && !in_dungeon)
                || (in_cave && def.instance_only.is_some() && def.instance_only != Some("cave"))
            {
                return err(400, "unknown_mob");
            }
            // 配置の実在検証
            let exists = if in_dungeon || in_cave || in_ruins {
                placed_mobs_in_space(&state, &owner_key, &space)
                    .await
                    .iter()
                    .any(|m| m.mob_id == mob_id && m.anchor_x == ax && m.anchor_y == ay)
            } else {
                use crate::weblib::worldbox::g2::mapgen::MAP_SEED;
                combat_lib::mob_exists_at(MAP_SEED as i64, mob_id, ax, ay, false)
                    || combat_lib::mob_exists_at(MAP_SEED as i64, mob_id, ax, ay, true)
            };
            if !exists {
                return err(400, "unknown_mob");
            }
            let Some(pos) = actor_pos_in_space(&state, &owner_key, &space, reported).await else {
                return err(409, "position_unknown");
            };
            // 申告された現在位置をリーシュ内で採用して距離判定
            let mkey = combat_lib::mob_key_of(mob_id, ax, ay);
            let rep = match (data["mx"].as_f64(), data["my"].as_f64()) {
                (Some(mx), Some(my)) => Some((mx, my)),
                _ => None,
            };
            let resolved = combat_lib::resolve_mob_position(
                def.id,
                ax,
                ay,
                def.size,
                def.biomes.first().copied().unwrap_or("plains"),
                rep,
            );
            let dist = combat_lib::mob_distance(
                pos.0.floor() as i64,
                pos.1.floor() as i64,
                def.size,
                resolved.x,
                resolved.y,
            );
            if dist > combat_lib::MOB_ATTACK_MAX_DISTANCE {
                return err(409, "too_far");
            }
            // 凍結中のモブは攻撃してこない
            let mstate = load_mob_state(&state, &mkey).await;
            if mstate
                .as_ref()
                .and_then(|s| s.frozen_until)
                .map(|f| f > now)
                .unwrap_or(false)
            {
                return wb_ok(json!({
                    "profile": profile, "died": false, "applied": false, "poisoned": false,
                }));
            }
            // 守護の挑発・オーラ
            let mut aura_guard: Option<String> = None;
            let mut taunted = false;
            {
                let entries = online3::list_presence_with_owners(&state).await;
                let mut guards: Vec<String> = Vec::new();
                for (gkey, entry) in &entries {
                    if gkey == &owner_key || entry["space"].as_str() != Some(space.as_str()) {
                        continue;
                    }
                    if entry["role"].as_str() != Some("guard") {
                        continue;
                    }
                    let (gx, gy) = (
                        entry["x"].as_f64().unwrap_or(0.0),
                        entry["y"].as_f64().unwrap_or(0.0),
                    );
                    if (gx - pos.0).hypot(gy - pos.1) <= 3.5 {
                        guards.push(gkey.clone());
                    }
                }
                if let Some(first) = guards.first() {
                    aura_guard = Some(first.clone());
                    for gkey in &guards {
                        let gp = load_profile(&state, gkey).await;
                        if gp["tauntUntil"].as_i64().unwrap_or(0) > now {
                            taunted = true;
                            break;
                        }
                    }
                }
            }
            if taunted {
                return wb_ok(json!({
                    "profile": profile, "died": false, "applied": false,
                    "poisoned": false, "taunted": true,
                }));
            }
            let attack = if aura_guard.is_some() {
                ((def.attack as f64 * (1.0 - vitals_lib::GUARD_AURA_REDUCTION)).floor() as i64)
                    .max(1) as f64
            } else {
                def.attack as f64
            };
            let outcome = vitals_lib::apply_mob_damage(&profile, mob_id, attack, now, &mut rng);
            if outcome.died {
                return match settle_death(&state, &owner_key, &outcome.profile, now, &name).await {
                    Ok(v) => wb_ok(v),
                    Err(r) => r,
                };
            }
            if !store_profile(&state, &owner_key, &outcome.profile).await {
                return err(503, "store_failed");
            }
            // オーラで守った守護へ熟練 +2（best-effort、本人のロックの外）
            if let Some(gkey) = aura_guard {
                let _g = wb_user_lock(&gkey).await;
                let gp = load_profile(&state, &gkey).await;
                let gp_next = add_mastery(&gp, "guard", 2);
                let _ = store_profile(&state, &gkey, &gp_next).await;
            }
            wb_ok(json!({
                "profile": outcome.profile, "died": false,
                "applied": outcome.applied, "poisoned": outcome.poisoned,
            }))
        }
        "pvp" => {
            let target_id = data["target"].as_str().unwrap_or("");
            if target_id.is_empty() {
                return err(400, "invalid_request");
            }
            let entries = online3::list_presence_with_owners(&state).await;
            let found = entries.iter().find(|(k, e)| {
                e["id"].as_str() == Some(target_id)
                    || crate::weblib::worldbox::g3::shared::presence_id_for(k) == target_id
            });
            let Some((target_key, target_entry)) = found else {
                return err(409, "target_not_found");
            };
            if *target_key == owner_key {
                return err(409, "invalid_target");
            }
            let target_key = target_key.clone();
            let tspace = target_entry["space"].as_str().unwrap_or("").to_string();
            if !vitals_lib::pvp_space_allowed(&tspace) {
                return err(409, "pvp_not_allowed");
            }
            let my_entry = my_presence(&state, &owner_key).await;
            if my_entry.as_ref().and_then(|e| e["space"].as_str()) != Some(tspace.as_str()) {
                return err(409, "pvp_not_allowed");
            }
            let Some(my_pos) = my_entry
                .as_ref()
                .and_then(|e| Some((e["x"].as_f64()?, e["y"].as_f64()?)))
            else {
                return err(409, "too_far");
            };
            let (tx, ty) = (
                target_entry["x"].as_f64().unwrap_or(0.0),
                target_entry["y"].as_f64().unwrap_or(0.0),
            );
            if (tx - my_pos.0).hypot(ty - my_pos.1) > vitals_lib::PVP_ATTACK_MAX_DISTANCE {
                return err(409, "too_far");
            }
            let my_profile = load_profile(&state, &owner_key).await;
            let attack = lib::player_attack(&my_profile) as f64
                * if my_profile["role"].as_str() == Some("blade") {
                    lib::BLADE_ATTACK_MULT
                } else {
                    1.0
                };
            // 被害者のロックのみ取る
            let _guard = wb_user_lock(&target_key).await;
            let victim = load_profile(&state, &target_key).await;
            let outcome = vitals_lib::apply_pvp_damage(&victim, attack, now);
            if outcome.died {
                let settled =
                    settle_victim_death(&state, &target_key, &outcome.profile, now, "").await;
                if settled.is_none() {
                    let _ = store_profile(&state, &target_key, &outcome.profile).await;
                }
            } else if !store_profile(&state, &target_key, &outcome.profile).await {
                return err(503, "store_failed");
            }
            wb_ok(json!({
                "applied": outcome.applied, "damage": outcome.damage, "died": outcome.died,
            }))
        }
        "hazard" => {
            let _guard = wb_user_lock(&owner_key).await;
            let profile = load_profile(&state, &owner_key).await;
            let Some(pos) = actor_pos_in_space(&state, &owner_key, &space, None).await else {
                return wb_ok(json!({
                    "profile": profile, "died": false, "applied": false,
                }));
            };
            use crate::weblib::worldbox::g2::tiles::tile_key;
            let r = 0.32_f64;
            let mut amount = 0_i64;
            for tx in (pos.0 - r).floor() as i64..=(pos.0 + r).floor() as i64 {
                for ty in (pos.1 - r).floor() as i64..=(pos.1 + r).floor() as i64 {
                    let ov = wb_kv_get_json(&state, NS_TILES, &tile_key(tx, ty)).await;
                    let item_id = ov
                        .as_ref()
                        .and_then(|v| v["block"]["itemId"].as_str().map(|s| s.to_string()));
                    amount = amount.max(vitals_lib::hazard_damage_for(item_id.as_deref()));
                }
            }
            if amount <= 0 {
                return wb_ok(json!({
                    "profile": profile, "died": false, "applied": false,
                }));
            }
            let outcome = vitals_lib::apply_hazard_damage(&profile, amount, now);
            if outcome.died {
                return match settle_death(&state, &owner_key, &outcome.profile, now, &name).await {
                    Ok(v) => wb_ok(v),
                    Err(r) => r,
                };
            }
            if outcome.profile != profile
                && !store_profile(&state, &owner_key, &outcome.profile).await
            {
                return err(503, "store_failed");
            }
            wb_ok(json!({
                "profile": outcome.profile, "died": false, "applied": outcome.applied,
            }))
        }
        "set_bed" => {
            let _guard = wb_user_lock(&owner_key).await;
            let profile = load_profile(&state, &owner_key).await;
            let (Some(fx), Some(fy)) = (data["x"].as_f64(), data["y"].as_f64()) else {
                return err(400, "invalid_request");
            };
            let (bx, by) = (fx.floor() as i64, fy.floor() as i64);
            if bx.abs() > lib::WORLD_COORD_LIMIT || by.abs() > lib::WORLD_COORD_LIMIT {
                return err(400, "invalid_request");
            }
            use crate::weblib::worldbox::g2::tiles::tile_key;
            let ov = wb_kv_get_json(&state, NS_TILES, &tile_key(bx, by)).await;
            if ov.as_ref().and_then(|v| v["block"]["itemId"].as_str()) != Some("bed") {
                return err(409, "not_a_bed");
            }
            let Some(pos) = actor_pos_in_space(&state, &owner_key, &space, reported).await else {
                return err(409, "position_unknown");
            };
            let cheb = (pos.0.floor() as i64 - bx)
                .abs()
                .max((pos.1.floor() as i64 - by).abs());
            if cheb > 2 {
                return err(409, "too_far");
            }
            let next = vitals_lib::set_bed_respawn(&profile, bx, by);
            if !store_profile(&state, &owner_key, &next).await {
                return err(503, "store_failed");
            }
            wb_ok(json!({"profile": next, "respawn": next["respawn"]}))
        }
        "swim_rescue" => {
            let _guard = wb_user_lock(&owner_key).await;
            let profile = load_profile(&state, &owner_key).await;
            let (Some(lx), Some(ly)) = (data["x"].as_f64(), data["y"].as_f64()) else {
                return err(400, "invalid_request");
            };
            if !lx.is_finite()
                || !ly.is_finite()
                || lx.abs() > lib::WORLD_COORD_LIMIT as f64
                || ly.abs() > lib::WORLD_COORD_LIMIT as f64
            {
                return err(400, "invalid_request");
            }
            use crate::weblib::worldbox::g2::mapgen::{tile_at, MAP_SEED, T_WATER};
            use crate::weblib::worldbox::g2::tiles::{is_override_active, tile_key, TileOverride};
            let Some(pos) = actor_pos_in_space(&state, &owner_key, "world", None).await else {
                return err(409, "not_in_water");
            };
            let (ctx, cty) = (pos.0.floor() as i64, pos.1.floor() as i64);
            let ov_raw = wb_kv_get_json(&state, NS_TILES, &tile_key(ctx, cty)).await;
            let ov: Option<TileOverride> = ov_raw
                .as_ref()
                .and_then(|v| serde_json::from_value(v.clone()).ok());
            let on_bridge = is_override_active(ov.as_ref(), now)
                && ov
                    .as_ref()
                    .and_then(|o| o.block.as_ref())
                    .map(|b| b.item_id == "bridge_block")
                    .unwrap_or(false);
            if tile_at(ctx, cty, MAP_SEED as i64) != T_WATER || on_bridge {
                return err(409, "not_in_water");
            }
            if (lx - pos.0).hypot(ly - pos.1) > 60.0 {
                return err(409, "too_far");
            }
            let dest = crate::weblib::worldbox::g2::util::find_free_near_world(lx, ly, false);
            if tile_at(
                dest.0.floor() as i64,
                dest.1.floor() as i64,
                MAP_SEED as i64,
            ) == T_WATER
            {
                return err(409, "invalid_rescue");
            }
            if !move_presence_and_save(&state, &owner_key, &name, "world", dest.0, dest.1, now)
                .await
            {
                return err(503, "store_failed");
            }
            wb_ok(json!({
                "profile": profile, "died": false,
                "rescue": {"x": dest.0, "y": dest.1},
            }))
        }
        _ => err(400, "invalid_action"),
    }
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
        assert_eq!(body["profile"]["role"], json!("blade"));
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
        assert_eq!(body["died"], json!(false));
        let hunger = body["profile"]["hunger"].as_f64().unwrap();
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

    #[tokio::test]
    async fn casino_get_state_shape() {
        let (app, _state, cookie) = logged_in_app(None).await;
        let (status, body) = call(
            app,
            Method::GET,
            "/api/worldbox/casino",
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "body={body}");
        assert_eq!(body["balance"], json!(0));
        assert_eq!(body["machine"], Value::Null);
        assert_eq!(body["session"], Value::Null);
        assert_eq!(body["userState"]["kakuhen"], json!(0));
        assert_eq!(body["userState"]["internalMode"], json!("NORMAL"));
    }

    #[tokio::test]
    async fn casino_play_requires_machine() {
        let (app, _state, cookie) = logged_in_app(None).await;
        let (status, body) = call(
            app,
            Method::POST,
            "/api/worldbox/casino",
            Some(&cookie),
            Some(json!({ "action": "play", "game": "slot", "bet": 100 })),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT, "body={body}");
        assert_eq!(body["error"], json!("not_at_casino"));
    }

    #[tokio::test]
    async fn racing_get_has_schedule() {
        let (app, _state, cookie) = logged_in_app(None).await;
        let (status, body) = call(
            app,
            Method::GET,
            "/api/worldbox/racing",
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "body={body}");
        assert!(body["serverNow"].as_i64().unwrap() > 0);
        assert!(!body["next"]["entries"].as_array().unwrap().is_empty());
        assert!(!body["last"]["placings"].as_array().unwrap().is_empty());
        assert_eq!(body["myBets"], json!([]));
    }

    #[tokio::test]
    async fn racing_bet_requires_station() {
        let (app, _state, cookie) = logged_in_app(None).await;
        let (status, body) = call(
            app,
            Method::POST,
            "/api/worldbox/racing",
            Some(&cookie),
            Some(json!({
                "action": "bet", "postMs": 1, "horseId": 1, "type": "win",
                "amount": 100, "clientBetId": "test-bet-1",
            })),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT, "body={body}");
        assert_eq!(body["error"], json!("not_at_racecourse"));
    }

    #[tokio::test]
    async fn roles_revive_not_medic() {
        let (app, state, cookie) = logged_in_app(None).await;
        state.kv_put(
            NS_PRESENCE,
            OWNER,
            json!({
                "name": "tester", "x": 10.5, "y": 10.5, "vx": 0, "vy": 0,
                "face": 1, "space": "world", "ts": now_ms(),
            }),
        );
        let (status, body) = call(
            app,
            Method::POST,
            "/api/worldbox/roles",
            Some(&cookie),
            Some(json!({ "action": "revive", "space": "world" })),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT, "body={body}");
        assert_eq!(body["error"], json!("not_medic"));
    }

    #[tokio::test]
    async fn vitals_damage_unknown_mob_at_origin() {
        let (app, _state, cookie) = logged_in_app(None).await;
        let (status, body) = call(
            app,
            Method::POST,
            "/api/worldbox/vitals",
            Some(&cookie),
            Some(json!({
                "action": "damage", "mobId": "slime", "x": 0, "y": 0, "space": "world",
            })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "body={body}");
        assert_eq!(body["error"], json!("unknown_mob"));
    }

    #[tokio::test]
    async fn mobs_attack_placed_world_mob() {
        let (app, state, cookie) = logged_in_app(None).await;
        // 配置が決定的に存在するモブを1体探し、その位置にプレゼンスを置く
        let placed = combat_lib::visible_mobs(
            crate::weblib::worldbox::g2::mapgen::MAP_SEED as i64,
            -64,
            -64,
            64,
            64,
            false,
        );
        let mob = placed
            .iter()
            .find(|m| {
                crate::weblib::worldbox::g4::mobs_data::mob_by_id(m.mob_id)
                    .map(|d| d.instance_only.is_none())
                    .unwrap_or(false)
            })
            .expect("a placed mob exists near origin");
        let (mx, my, mid) = (mob.x, mob.y, mob.mob_id);
        state.kv_put(
            NS_PRESENCE,
            OWNER,
            json!({
                "name": "tester", "x": mx as f64 + 0.5, "y": my as f64 + 0.5,
                "vx": 0, "vy": 0, "face": 1, "space": "world", "ts": now_ms(),
            }),
        );
        let (status, body) = call(
            app,
            Method::POST,
            "/api/worldbox/mobs",
            Some(&cookie),
            Some(json!({
                "action": "attack", "mobId": mid, "x": mx, "y": my, "space": "world",
                "px": mx as f64 + 0.5, "py": my as f64 + 0.5,
            })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "body={body}");
        assert_eq!(body["ok"], json!(true));
        let hp = body["hp"].as_i64().unwrap();
        let max_hp = body["maxHp"].as_i64().unwrap();
        assert!(hp < max_hp, "hp={hp} maxHp={max_hp}");
    }
}
