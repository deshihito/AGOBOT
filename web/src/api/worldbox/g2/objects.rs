//! 原本 web/app/api/worldbox/objects/route.ts の移植。

use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::Response;
use serde_json::{json, Map, Value};

use super::shared::*;
use crate::api::worldbox::{
    wb_error, wb_kv_get_json, wb_kv_list, wb_kv_set_string, wb_ok, wb_owner_key, wb_parse_body,
    wb_same_origin, wb_session, wb_user_lock,
};
use crate::weblib::worldbox::g2::inv::{add_item, add_mastery_xp, max_hp_for, wear_tool};
use crate::weblib::worldbox::g2::mapgen::{MAP_SEED, WORLD_COORD_LIMIT};
use crate::weblib::worldbox::g2::objects as wo;
use crate::weblib::worldbox::g2::tiles::best_tool_tier;
use crate::weblib::worldbox::g2::util::Rng;
use crate::AppState;

const MAX_RECT_SPAN: i64 = 128;
const MAX_ACTION_DISTANCE: i64 = 2;
const TRAP_DAMAGE: i64 = 10;
const MINER_BONUS_CHANCE: f64 = 0.3;

fn parse_rect(q: &HashMap<String, String>) -> Option<(i64, i64, i64, i64)> {
    let mut nums = [0i64; 4];
    for (i, k) in ["x0", "y0", "x1", "y1"].iter().enumerate() {
        let v = q.get(*k)?;
        if v.trim().is_empty() {
            return None;
        }
        let n: f64 = v.parse().ok()?;
        if !n.is_finite() {
            return None;
        }
        nums[i] = n.floor() as i64;
    }
    let (x0, y0, x1, y1) = (nums[0], nums[1], nums[2], nums[3]);
    if x0.abs() > WORLD_COORD_LIMIT || y0.abs() > WORLD_COORD_LIMIT {
        return None;
    }
    if x1 < x0 || y1 < y0 || x1 - x0 > MAX_RECT_SPAN || y1 - y0 > MAX_RECT_SPAN {
        return None;
    }
    Some((x0, y0, x1, y1))
}

pub async fn get_objects(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    if wb_session(&state, &headers).is_none() {
        return wb_error(StatusCode::UNAUTHORIZED, "unauthorized");
    }
    if !enabled(&state) {
        return wb_error(StatusCode::SERVICE_UNAVAILABLE, "objects_unavailable");
    }
    let Some((x0, y0, x1, y1)) = parse_rect(&q) else {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_rect");
    };
    let rows = wb_kv_list(&state, NS_OBJECTS).await;
    let all = wo::parse_object_states(&rows);
    let mut states = Map::new();
    for (key, at) in &all {
        let Some((x, y)) = crate::weblib::worldbox::g2::tiles::parse_tile_key(key) else {
            continue;
        };
        if x >= x0 && x <= x1 && y >= y0 && y <= y1 {
            states.insert(key.clone(), json!(at));
        }
    }
    wb_ok(json!({ "states": states }))
}

async fn load_harvested_at(state: &AppState, x: i64, y: i64) -> Option<i64> {
    if !enabled(state) {
        return None;
    }
    let raw = wb_kv_get_json(state, NS_OBJECTS, &format!("{x},{y}")).await?;
    let n = match &raw {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.parse::<f64>().ok(),
        _ => None,
    }?;
    if n.is_finite() && n > 0.0 {
        Some(n as i64)
    } else {
        None
    }
}

async fn store_harvested_at(state: &AppState, x: i64, y: i64, at: i64) -> bool {
    if !enabled(state) {
        return false;
    }
    wb_kv_set_string(state, NS_OBJECTS, &format!("{x},{y}"), &at.to_string()).await
}

pub async fn post_objects(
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
        return wb_error(StatusCode::SERVICE_UNAVAILABLE, "objects_unavailable");
    }
    let Some(body_json) = wb_parse_body(&body) else {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_request");
    };
    let x = body_json.get("x").and_then(|v| v.as_f64());
    let y = body_json.get("y").and_then(|v| v.as_f64());
    let (x, y) = match (x, y) {
        (Some(x), Some(y)) if x.is_finite() && y.is_finite() => {
            (x.floor() as i64, y.floor() as i64)
        }
        _ => return wb_error(StatusCode::BAD_REQUEST, "invalid_coord"),
    };
    if x.abs() > WORLD_COORD_LIMIT || y.abs() > WORLD_COORD_LIMIT {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_coord");
    }
    let Some(placed) = wo::surface_object_at(MAP_SEED as i64, x, y) else {
        return wb_error(StatusCode::NOT_FOUND, "no_object");
    };
    if placed.object_id == "fishing_spot" {
        return wb_error(StatusCode::NOT_FOUND, "no_object");
    }
    let Some(def) = wo::special_object_by_id(placed.object_id) else {
        return wb_error(StatusCode::NOT_FOUND, "no_object");
    };
    let owner_key = wb_owner_key(&session);

    let _obj_guard = wb_user_lock(&format!("surface-object:{x},{y}")).await;
    let _user_guard = wb_user_lock(&owner_key).await;

    let profile = load_profile(&state, &owner_key).await;
    if let Some(tool) = def.tool {
        let tier = best_tool_tier(&profile, tool);
        if tier <= 0 {
            return wb_error(
                StatusCode::CONFLICT,
                if tool == "pickaxe" {
                    "needs_pickaxe"
                } else {
                    "tool_required"
                },
            );
        }
        if tier < def.min_tier.unwrap_or(0) {
            return wb_error(
                StatusCode::CONFLICT,
                if tool == "pickaxe" {
                    "pickaxe_tier"
                } else {
                    "tool_required"
                },
            );
        }
    }
    let Some(pos) = actor_pos_in_space(&state, &owner_key, "world").await else {
        return wb_error(StatusCode::CONFLICT, "position_unknown");
    };
    let dist = (pos.0.floor() as i64 - x)
        .abs()
        .max((pos.1.floor() as i64 - y).abs());
    if dist > MAX_ACTION_DISTANCE {
        return wb_error(StatusCode::CONFLICT, "too_far");
    }
    let now = now_ms();
    let harvested_at = load_harvested_at(&state, x, y).await;
    if !wo::object_respawned(def, harvested_at, now) {
        return wb_error(StatusCode::CONFLICT, "depleted");
    }

    let seed = ((now ^ x.wrapping_mul(131) ^ y.wrapping_mul(17)) & 0xffff_ffff) as u32;
    let mut rng = Rng::new(seed);
    let loot = wo::roll_object_loot(def, &mut rng);
    let mut next = profile.clone();
    for entry in def.loot {
        if let Some(count) = loot.gained.get(entry.item_id) {
            next = add_item(&next, entry.item_id, *count);
        }
    }
    let mut trapped = false;
    if def.interaction == "open" {
        trapped = loot.trapped;
        if trapped
            && next.get("role").and_then(|r| r.as_str()) == Some("scout")
            && rng.next_f64() < 0.5
        {
            trapped = false;
        }
        if trapped {
            let hp = next.get("hp").and_then(|h| h.as_i64()).unwrap_or(0);
            if let Some(o) = next.as_object_mut() {
                o.insert("hp".into(), json!((hp - TRAP_DAMAGE).max(0)));
            }
        }
    }
    if def.interaction == "mine" && next.get("role").and_then(|r| r.as_str()) == Some("miner") {
        if rand_f64() < MINER_BONUS_CHANCE {
            let mut bonus_rng = Rng::new(((now ^ 0x5eed) & 0xffff_ffff) as u32);
            let bonus = wo::roll_object_loot(def, &mut bonus_rng);
            for entry in def.loot {
                if let Some(count) = bonus.gained.get(entry.item_id) {
                    next = add_item(&next, entry.item_id, *count);
                }
            }
        }
        next = add_mastery_xp(
            &next,
            "miner",
            if def.min_tier.unwrap_or(0) >= 2 { 4 } else { 1 },
        );
    }
    let mut healed = 0i64;
    if def.interaction == "rest" {
        if let Some(heal) = def.heal {
            let hp = next.get("hp").and_then(|h| h.as_i64()).unwrap_or(0);
            healed = (max_hp_for(&next) as i64).min(hp + heal) - hp;
            if let Some(o) = next.as_object_mut() {
                o.insert("hp".into(), json!(hp + healed));
            }
        }
    }
    let mut broke: Option<String> = None;
    if let Some(tool) = def.tool {
        let worn = wear_tool(&next, tool);
        next = worn.profile;
        broke = worn.broke_item_id;
    }
    if !store_profile(&state, &owner_key, &next).await {
        return wb_error(StatusCode::SERVICE_UNAVAILABLE, "store_failed");
    }
    if !store_harvested_at(&state, x, y, now).await {
        let _ = store_profile(&state, &owner_key, &profile).await;
        return wb_error(StatusCode::SERVICE_UNAVAILABLE, "store_failed");
    }
    let mut resp = Map::new();
    resp.insert("ok".into(), json!(true));
    resp.insert("gained".into(), wo::gained_to_value(&loot.gained, def));
    resp.insert("trapped".into(), json!(trapped));
    resp.insert("healed".into(), json!(healed));
    resp.insert("profile".into(), next);
    if let Some(b) = broke {
        resp.insert("broke".into(), json!(b));
    }
    wb_ok(Value::Object(resp))
}
