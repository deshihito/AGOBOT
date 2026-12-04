//! 原本 web/app/api/worldbox/machines/route.ts の移植。
//! enqueueUnionDiscordEvent（chat-online、g1 担当）は未接続で、
//! lastAlertAt の状態更新だけを行う（既知の差分）。

use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::Response;
use serde_json::{json, Value};

use super::shared::*;
use crate::api::worldbox::{
    wb_error, wb_ok, wb_owner_key, wb_parse_body, wb_same_origin, wb_session, wb_user_lock,
};
use crate::weblib::worldbox::g2::containers::{empty_container, is_container_item};
use crate::weblib::worldbox::g2::inv::{add_item, remove_item, STACK_MAX};
use crate::weblib::worldbox::g2::items::{crop_by_id, crop_by_seed_id};
use crate::weblib::worldbox::g2::machines as wm;
use crate::weblib::worldbox::g2::mapgen::tile_ivs_at;
use crate::weblib::worldbox::g2::tiles::{
    fertility_growth_factor, is_override_active, parse_tile_key, tile_key,
};
use crate::weblib::worldbox::g2::util::{
    can_access_scope, season_growth_mult, weather_growth_mult, AccessContext,
};
use crate::AppState;

const MAX_ACTION_DISTANCE: i64 = 2;

fn checked_coord(x_raw: Option<f64>, y_raw: Option<f64>) -> Option<(i64, i64)> {
    let (x, y) = (x_raw?, y_raw?);
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    let (x, y) = (x.floor() as i64, y.floor() as i64);
    if x.abs() > 1_000_000 || y.abs() > 1_000_000 {
        return None;
    }
    Some((x, y))
}

async fn near_machine(state: &AppState, owner_key: &str, x: i64, y: i64) -> Option<Response> {
    let Some(pos) = actor_pos_in_space(state, owner_key, "world").await else {
        return Some(wb_error(StatusCode::CONFLICT, "position_unknown"));
    };
    let dist = (pos.0.floor() as i64 - x)
        .abs()
        .max((pos.1.floor() as i64 - y).abs());
    if dist > MAX_ACTION_DISTANCE {
        return Some(wb_error(StatusCode::CONFLICT, "too_far"));
    }
    None
}

async fn ensure_machine(
    state: &AppState,
    owner_key: &str,
    x: i64,
    y: i64,
) -> Result<wm::MachineState, Response> {
    let ov = load_tile_override(state, x, y).await;
    let now = now_ms();
    let block = ov
        .as_ref()
        .filter(|o| is_override_active(Some(*o), now))
        .and_then(|o| o.block.as_ref());
    let Some(block) = block.filter(|b| wm::is_machine_item(&b.item_id)) else {
        return Err(wb_error(StatusCode::NOT_FOUND, "no_machine"));
    };
    let self_id = presence_id_for(owner_key);
    if block.owner_id != self_id {
        return Err(wb_error(StatusCode::FORBIDDEN, "not_owner"));
    }
    if let Some(st) = load_machine(state, x, y).await {
        return Ok(st);
    }
    let st = wm::MachineState {
        owner_id: self_id,
        program: wm::default_program(),
        buffer: serde_json::Map::new(),
        last_eval_at: now,
        updated_at: now,
        last_alert_at: None,
    };
    store_machine(state, x, y, &st).await;
    Ok(st)
}

/// 原本 runEvaluation（遅延評価）。
async fn run_evaluation(
    state: &AppState,
    x: i64,
    y: i64,
    machine: wm::MachineState,
) -> wm::MachineState {
    let now = now_ms();
    if !machine.program.enabled || now - machine.last_eval_at < machine.program.interval_sec * 1000
    {
        return machine;
    }
    let all = load_tile_overrides(state).await;
    let mut neighbors: Vec<(String, crate::weblib::worldbox::g2::tiles::TileOverride)> = Vec::new();
    for dy in -1..=1 {
        for dx in -1..=1 {
            if dx == 0 && dy == 0 {
                continue;
            }
            let key = tile_key(x + dx, y + dy);
            if let Some(ov) = all.get(&key) {
                if is_override_active(Some(ov), now) {
                    neighbors.push((key, ov.clone()));
                }
            }
        }
    }
    let growth = |crop_id: &str, key: &str| -> i64 {
        let Some(def) = crop_by_id(crop_id) else {
            return 60_000;
        };
        let fertility = parse_tile_key(key)
            .map(|(cx, cy)| fertility_growth_factor(tile_ivs_at(cx, cy).fertility))
            .unwrap_or(1.0);
        let season_mult = season_growth_mult(def.season, now);
        let rain_mult = weather_growth_mult(now / 1000);
        (def.growth_minutes * 60_000.0 * season_mult * fertility * rain_mult).round() as i64
    };
    let result = wm::evaluate_machine(&machine, &neighbors, now, &growth);
    if !result.evaluated {
        return machine;
    }
    for (key, next) in &result.changed {
        if let Some((tx, ty)) = parse_tile_key(key) {
            store_tile_override(state, tx, ty, Some(next)).await;
        }
    }
    let mut next_state = result.state.clone();
    let mut moved_to_chest = 0i64;
    let mut nations_cache: Option<NationsState> = None;

    if next_state.program.auto_store {
        let has_harvest = next_state
            .buffer
            .iter()
            .any(|(id, n)| crop_by_seed_id(id).is_none() && n.as_i64().unwrap_or(0) > 0);
        if has_harvest {
            for (key, ov) in &neighbors {
                let Some(block) = &ov.block else { continue };
                if !is_container_item(&block.item_id) {
                    continue;
                }
                let Some((cx, cy)) = parse_tile_key(key) else {
                    continue;
                };
                if nations_cache.is_none() {
                    nations_cache = Some(load_nations_state(state).await);
                }
                let ns = nations_cache.as_ref().unwrap();
                let owner_nation = nation_id_for_presence_id(ns, &next_state.owner_id);
                let container_owner_nation = nation_id_for_presence_id(ns, &block.owner_id);
                let item_id = block.item_id.clone();
                let block_owner = block.owner_id.clone();
                let _cg = wb_user_lock(&format!("container:world:{cx},{cy}")).await;
                let cur = load_container(state, "world", cx, cy, &item_id)
                    .await
                    .unwrap_or_else(|| empty_container(&block_owner, &item_id));
                let allowed = can_access_scope(
                    crate::weblib::worldbox::g2::util::parse_access_scope(cur.access.as_deref()),
                    &AccessContext {
                        actor_id: &next_state.owner_id,
                        owner_id: &cur.owner_id,
                        actor_nation_id: owner_nation.as_deref(),
                        owner_nation_id: container_owner_nation.as_deref(),
                    },
                );
                if allowed {
                    let transfer =
                        wm::transfer_items_to_slots(&cur.slots, &next_state.buffer, STACK_MAX);
                    if transfer.moved > 0 {
                        let mut next_container = cur.clone();
                        next_container.slots = transfer.slots.clone();
                        if store_container(state, "world", cx, cy, Some(&next_container)).await {
                            next_state.buffer = transfer.buffer;
                            next_state.updated_at = now;
                            moved_to_chest += transfer.moved;
                        }
                    }
                }
                drop(_cg);
                let still = next_state
                    .buffer
                    .iter()
                    .any(|(id, n)| crop_by_seed_id(id).is_none() && n.as_i64().unwrap_or(0) > 0);
                if !still {
                    break;
                }
            }
        }
    }

    let buffered_after = wm::machine_buffer_count(&next_state);
    let alert_due = result.alert_triggered && buffered_after >= wm::MACHINE_BUFFER_ALERT_THRESHOLD;
    if alert_due {
        if nations_cache.is_none() {
            nations_cache = Some(load_nations_state(state).await);
        }
        let ns = nations_cache.as_ref().unwrap();
        let _owner_nation = nation_id_for_presence_id(ns, &next_state.owner_id);
        next_state.last_alert_at = Some(now);
        next_state.updated_at = now;
        // enqueueUnionDiscordEvent は g1 担当（chat-online）のため未接続。
    }

    if result.harvested > 0
        || result.replanted > 0
        || moved_to_chest > 0
        || alert_due
        || next_state.last_eval_at != machine.last_eval_at
    {
        store_machine(state, x, y, &next_state).await;
    }
    next_state
}

fn public_state(state: &wm::MachineState) -> Value {
    json!({
        "program": state.program.to_value(),
        "code": wm::encode_program(&state.program),
        "buffer": state.buffer,
        "buffered": wm::machine_buffer_count(state),
    })
}

pub async fn get_machines(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let Some(session) = wb_session(&state, &headers) else {
        return wb_error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    if !enabled(&state) {
        return wb_error(StatusCode::SERVICE_UNAVAILABLE, "machines_unavailable");
    }
    let xq = q.get("x");
    let yq = q.get("y");
    if xq.map(|s| s.trim().is_empty()).unwrap_or(true)
        || yq.map(|s| s.trim().is_empty()).unwrap_or(true)
    {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_coord");
    }
    let coord = checked_coord(
        xq.and_then(|s| s.parse::<f64>().ok()),
        yq.and_then(|s| s.parse::<f64>().ok()),
    );
    let Some((x, y)) = coord else {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_coord");
    };
    let owner_key = wb_owner_key(&session);
    if let Some(resp) = near_machine(&state, &owner_key, x, y).await {
        return resp;
    }
    let machine = match ensure_machine(&state, &owner_key, x, y).await {
        Ok(m) => m,
        Err(resp) => return resp,
    };
    let evaluated = run_evaluation(&state, x, y, machine).await;
    wb_ok(json!({ "machine": public_state(&evaluated) }))
}

pub async fn post_machines(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    uri: Uri,
    body: axum::body::Bytes,
) -> Response {
    if !wb_same_origin(&state, &headers, &uri) {
        return wb_error(StatusCode::FORBIDDEN, "forbidden");
    }
    let Some(session) = wb_session(&state, &headers) else {
        return wb_error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    if !enabled(&state) {
        return wb_error(StatusCode::SERVICE_UNAVAILABLE, "machines_unavailable");
    }
    let Some(body_json) = wb_parse_body(&body) else {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_request");
    };
    let fields = body_json.as_object().cloned().unwrap_or_default();
    let owner_key = wb_owner_key(&session);
    let action = fields.get("action").and_then(|v| v.as_str());

    if action == Some("ping_sensors") {
        return ping_sensors(&state, &session, &owner_key).await;
    }

    if fields
        .get("x")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().is_empty())
        .unwrap_or(false)
        || fields
            .get("y")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().is_empty())
            .unwrap_or(false)
    {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_coord");
    }
    let coord = checked_coord(
        fields.get("x").and_then(|v| v.as_f64()),
        fields.get("y").and_then(|v| v.as_f64()),
    );
    let Some((x, y)) = coord else {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_coord");
    };
    if let Some(resp) = near_machine(&state, &owner_key, x, y).await {
        return resp;
    }

    let _m_guard = wb_user_lock(&format!("machine:{x},{y}")).await;
    let machine = match ensure_machine(&state, &owner_key, x, y).await {
        Ok(m) => m,
        Err(resp) => return resp,
    };
    let mut machine = run_evaluation(&state, x, y, machine).await;
    let now = now_ms();

    match action {
        Some("set_program") => {
            machine.program = wm::parse_program(fields.get("program"));
            machine.updated_at = now;
            store_machine(&state, x, y, &machine).await;
            wb_ok(json!({ "machine": public_state(&machine) }))
        }
        Some("apply_code") => {
            let Some(program) = wm::decode_program(fields.get("code")) else {
                return wb_error(StatusCode::BAD_REQUEST, "bad_code");
            };
            machine.program = program;
            machine.updated_at = now;
            store_machine(&state, x, y, &machine).await;
            wb_ok(json!({ "machine": public_state(&machine) }))
        }
        Some("deposit_seed") => {
            let Some(crop) = fields
                .get("itemId")
                .and_then(|v| v.as_str())
                .and_then(crop_by_seed_id)
            else {
                return wb_error(StatusCode::BAD_REQUEST, "unknown_seed");
            };
            let count = fields
                .get("count")
                .and_then(|v| v.as_f64())
                .filter(|n| n.is_finite())
                .map(|n| n.floor() as i64)
                .unwrap_or(1);
            if !(1..=99).contains(&count) {
                return wb_error(StatusCode::BAD_REQUEST, "invalid_count");
            }
            let _u_guard = wb_user_lock(&owner_key).await;
            let profile = load_profile(&state, &owner_key).await;
            let Some(next_profile) = remove_item(&profile, crop.seed_id, count) else {
                return wb_error(StatusCode::CONFLICT, "not_enough_items");
            };
            if !store_profile(&state, &owner_key, &next_profile).await {
                return wb_error(StatusCode::SERVICE_UNAVAILABLE, "store_failed");
            }
            let Some(next_machine) = wm::deposit_seed_to_buffer(
                &machine,
                Some(&json!(crop.seed_id)),
                Some(&json!(count)),
                now,
            ) else {
                let _ = store_profile(&state, &owner_key, &profile).await;
                return wb_error(StatusCode::BAD_REQUEST, "unknown_seed");
            };
            if !store_machine(&state, x, y, &next_machine).await {
                let _ = store_profile(&state, &owner_key, &profile).await;
                return wb_error(StatusCode::INTERNAL_SERVER_ERROR, "machines_failed");
            }
            wb_ok(json!({
                "machine": public_state(&next_machine),
                "profile": next_profile,
            }))
        }
        Some("collect") => {
            if wm::machine_buffer_count(&machine) <= 0 {
                return wb_error(StatusCode::CONFLICT, "empty");
            }
            let _u_guard = wb_user_lock(&owner_key).await;
            let before = load_profile(&state, &owner_key).await;
            let mut profile = before.clone();
            let entries: Vec<(String, i64)> = machine
                .buffer
                .iter()
                .map(|(k, v)| (k.clone(), v.as_i64().unwrap_or(0)))
                .collect();
            for (item_id, count) in &entries {
                profile = add_item(&profile, item_id, *count);
            }
            if !store_profile(&state, &owner_key, &profile).await {
                return wb_error(StatusCode::SERVICE_UNAVAILABLE, "store_failed");
            }
            machine.buffer = serde_json::Map::new();
            machine.updated_at = now;
            if !store_machine(&state, x, y, &machine).await {
                let _ = store_profile(&state, &owner_key, &before).await;
                return wb_error(StatusCode::INTERNAL_SERVER_ERROR, "machines_failed");
            }
            wb_ok(json!({
                "machine": public_state(&machine),
                "profile": profile,
            }))
        }
        _ => wb_error(StatusCode::BAD_REQUEST, "invalid_action"),
    }
}

async fn ping_sensors(
    state: &AppState,
    session: &crate::auth::session::SessionInfo,
    owner_key: &str,
) -> Response {
    let Some(pos) = actor_pos_in_space(state, owner_key, "world").await else {
        return wb_ok(json!({ "ok": true, "alerts": 0 }));
    };
    let now = now_ms();
    let self_id = presence_id_for(owner_key);
    let (px, py) = (pos.0.floor() as i64, pos.1.floor() as i64);
    let (all_tiles, nations) = tokio::join!(load_tile_overrides(state), load_nations_state(state),);
    let actor_nation = nation_id_for_presence_id(&nations, &self_id);
    let mut alerts = 0i64;
    for (key, ov) in &all_tiles {
        if !is_override_active(Some(ov), now) {
            continue;
        }
        let Some(block) = &ov.block else { continue };
        if !wm::is_machine_item(&block.item_id) {
            continue;
        }
        if block.owner_id == self_id {
            continue;
        }
        let Some((cx, cy)) = parse_tile_key(key) else {
            continue;
        };
        if (px - cx).abs().max((py - cy).abs()) > wm::MACHINE_SENSOR_RADIUS {
            continue;
        }
        let owner_nation = nation_id_for_presence_id(&nations, &block.owner_id);
        if let (Some(a), Some(o)) = (&actor_nation, &owner_nation) {
            if a == o {
                continue;
            }
        }
        let _mg = wb_user_lock(&format!("machine:{cx},{cy}")).await;
        if let Some(m) = load_machine(state, cx, cy).await {
            if m.program.enabled
                && m.program.trigger == "intruder"
                && m.program.action == "discord_alert"
                && now - m.last_alert_at.unwrap_or(0) >= wm::MACHINE_ALERT_COOLDOWN_MS
            {
                let mut next_m = m.clone();
                next_m.last_alert_at = Some(now);
                next_m.updated_at = now;
                if store_machine(state, cx, cy, &next_m).await {
                    alerts += 1;
                    // enqueueUnionDiscordEvent は g1 担当のため未接続。
                    let _ = session;
                }
            }
        }
    }
    wb_ok(json!({ "ok": true, "alerts": alerts }))
}
