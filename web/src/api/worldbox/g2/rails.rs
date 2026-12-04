//! 原本 web/app/api/worldbox/rails/route.ts の移植。

use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::Response;
use serde_json::json;

use super::shared::*;
use crate::api::worldbox::{
    wb_error, wb_ok, wb_owner_key, wb_parse_body, wb_same_origin, wb_session,
};
use crate::weblib::worldbox::g1::save::WorldBoxState;
use crate::weblib::worldbox::g2::rails as wr;
use crate::weblib::worldbox::g2::tiles::tile_key;
use crate::weblib::worldbox::g2::util::find_free_near_world;
use crate::AppState;

pub async fn get_rails(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(session) = wb_session(&state, &headers) else {
        return wb_error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    if !enabled(&state) {
        return wb_error(StatusCode::SERVICE_UNAVAILABLE, "rails_unavailable");
    }
    let owner_key = wb_owner_key(&session);
    let Some(pos) = actor_pos_in_space(&state, &owner_key, "world").await else {
        return wb_ok(json!({ "onRail": false, "stops": [] }));
    };
    let (tx, ty) = (pos.0.floor() as i64, pos.1.floor() as i64);
    let all = load_tile_overrides(&state).await;
    let active = active_overrides(&all, now_ms());
    if !wr::is_rail_at(&active, tx, ty) {
        return wb_ok(json!({ "onRail": false, "stops": [] }));
    }
    let from_key = tile_key(tx, ty);
    let nations = load_nations_state(&state).await;
    let capital = nations
        .members
        .get(&owner_key)
        .and_then(|nid| nations.nations.get(nid))
        .map(|n| n.capital);
    let component = wr::rail_component(&active, &from_key);
    let stops: Vec<_> = wr::rail_stops(&active, &from_key, capital)
        .iter()
        .map(|s| json!({ "x": s.x, "y": s.y, "capital": s.capital }))
        .collect();
    wb_ok(json!({
        "onRail": true,
        "capitalConnected": capital
            .map(|c| wr::component_touches_capital(&component, c))
            .unwrap_or(false),
        "stops": stops,
    }))
}

pub async fn post_rails(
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
        return wb_error(StatusCode::SERVICE_UNAVAILABLE, "rails_unavailable");
    }
    let Some(body_json) = wb_parse_body(&body) else {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_request");
    };
    let action = body_json.get("action").and_then(|v| v.as_str());
    let x = body_json.get("x").and_then(|v| v.as_f64());
    let y = body_json.get("y").and_then(|v| v.as_f64());
    if action != Some("ride")
        || x.map(|n| !n.is_finite()).unwrap_or(true)
        || y.map(|n| !n.is_finite()).unwrap_or(true)
    {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_request");
    }
    let (x, y) = (x.unwrap(), y.unwrap());
    let owner_key = wb_owner_key(&session);
    let Some(pos) = actor_pos_in_space(&state, &owner_key, "world").await else {
        return wb_error(StatusCode::CONFLICT, "position_unknown");
    };
    let from_key = tile_key(pos.0.floor() as i64, pos.1.floor() as i64);
    let to_key = tile_key(x.floor() as i64, y.floor() as i64);
    let all = load_tile_overrides(&state).await;
    let active = active_overrides(&all, now_ms());
    if let Some(e) = wr::rail_ride_error(&active, &from_key, &to_key) {
        return wb_error(StatusCode::CONFLICT, e);
    }
    let dest = find_free_near_world(x.floor() + 0.5, y.floor() + 0.5, true);
    let prev = load_save(&state, &owner_key).await;
    let now = now_ms();
    let save = WorldBoxState {
        space: "world".to_string(),
        x: dest.0,
        y: dest.1,
        world_return: prev.and_then(|p| p.world_return),
    };
    store_save(&state, &owner_key, &save, Some(now)).await;
    let name = {
        let u = session.username.trim();
        if u.is_empty() {
            "プレイヤー"
        } else {
            u
        }
    };
    put_presence(
        &state,
        &owner_key,
        name,
        dest.0,
        dest.1,
        "world",
        now,
        Some(now),
    )
    .await;
    wb_ok(json!({ "ok": true, "x": dest.0, "y": dest.1 }))
}
