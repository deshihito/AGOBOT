//! 原本 web/app/api/worldbox/ground-items/route.ts の移植。
//! 注意: このルートだけ NO_STORE は "no-store"（max-age なし）。

use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::{json, Value};

use super::shared::*;
use crate::api::worldbox::{wb_kv_get_json, wb_owner_key, wb_parse_body, wb_session, wb_user_lock};
use crate::weblib::worldbox::g2::ground_items as wg;
use crate::weblib::worldbox::g2::inv::add_item;
use crate::AppState;

fn gi_json(status: StatusCode, value: Value) -> Response {
    let mut response = (status, axum::Json(value)).into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

fn gi_error(status: StatusCode, message: &str) -> Response {
    gi_json(status, json!({ "error": message }))
}

fn gi_ok(value: Value) -> Response {
    gi_json(StatusCode::OK, value)
}

/// 原本 isValidGroundSpace。
fn is_valid_ground_space(space: &str) -> bool {
    !space.is_empty()
        && space.chars().count() <= 64
        && space.chars().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | ':' | ',' | '-')
        })
}

async fn load_ground_items(state: &AppState, space: &str) -> Vec<wg::GroundItem> {
    if !enabled(state) || !is_valid_ground_space(space) {
        return Vec::new();
    }
    let raw = wb_kv_get_json(state, NS_GROUND_ITEMS, space).await;
    wg::parse_ground_items(raw.as_ref())
}

async fn store_ground_items(state: &AppState, space: &str, items: &[wg::GroundItem]) -> bool {
    // 原本は serializeGroundItems のオブジェクトをそのまま kvSet する
    kv_set_raw(
        state,
        NS_GROUND_ITEMS,
        space,
        wg::serialize_ground_items(items),
    )
    .await
}

/// 原本 addGroundItemDrop。
pub async fn add_ground_item_drop(state: &AppState, space: &str, item: wg::GroundItem) -> bool {
    if !enabled(state) || !is_valid_ground_space(space) {
        return false;
    }
    let _guard = wb_user_lock(&format!("ground-items:{space}")).await;
    let current = load_ground_items(state, space).await;
    let next = wg::add_ground_item(&current, item, now_ms());
    store_ground_items(state, space, &next).await
}

/// 原本 takeGroundItemDrop。
async fn take_ground_item_drop(state: &AppState, space: &str, id: &str) -> Option<wg::GroundItem> {
    if !enabled(state) || !is_valid_ground_space(space) {
        return None;
    }
    let _guard = wb_user_lock(&format!("ground-items:{space}")).await;
    let current = load_ground_items(state, space).await;
    let (item, rest) = wg::take_ground_item(&current, id)?;
    if !store_ground_items(state, space, &rest).await {
        return None;
    }
    Some(item)
}

pub async fn get_ground_items(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    if wb_session(&state, &headers).is_none() {
        return gi_error(StatusCode::UNAUTHORIZED, "unauthorized");
    }
    if !enabled(&state) {
        return gi_error(StatusCode::SERVICE_UNAVAILABLE, "economy_unavailable");
    }
    let space = q.get("space").cloned().unwrap_or_default();
    if !is_valid_ground_space(&space) {
        return gi_error(StatusCode::BAD_REQUEST, "invalid_request");
    }
    let items = load_ground_items(&state, &space).await;
    gi_ok(json!({
        "space": space,
        "items": items.iter().map(|i| i.to_value()).collect::<Vec<_>>(),
    }))
}

pub async fn post_ground_items(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    let Some(session) = wb_session(&state, &headers) else {
        return gi_error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    if !enabled(&state) {
        return gi_error(StatusCode::SERVICE_UNAVAILABLE, "economy_unavailable");
    }
    let Some(body_json) = wb_parse_body(&body) else {
        return gi_error(StatusCode::BAD_REQUEST, "invalid_request");
    };
    if body_json.get("action").and_then(|v| v.as_str()) != Some("pickup") {
        return gi_error(StatusCode::BAD_REQUEST, "invalid_action");
    }
    let space = body_json
        .get("space")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let id = body_json.get("id").and_then(|v| v.as_str());
    if !is_valid_ground_space(space) || id.is_none() {
        return gi_error(StatusCode::BAD_REQUEST, "invalid_request");
    }
    let id = id.unwrap();
    let owner_key = wb_owner_key(&session);
    let Some((pos_space, tx, ty)) = load_my_position(&state, &owner_key).await else {
        return gi_error(StatusCode::CONFLICT, "position_unknown");
    };
    if pos_space != space {
        return gi_error(StatusCode::CONFLICT, "wrong_space");
    }
    let items = load_ground_items(&state, space).await;
    let Some(target) = items.iter().find(|i| i.id == id) else {
        return gi_error(StatusCode::CONFLICT, "already_taken");
    };
    if !wg::can_pickup_at(target, tx, ty) {
        return gi_error(StatusCode::CONFLICT, "too_far");
    }
    let Some(taken) = take_ground_item_drop(&state, space, id).await else {
        return gi_error(StatusCode::CONFLICT, "already_taken");
    };
    let current = load_profile(&state, &owner_key).await;
    let next = add_item(&current, &taken.item_id, taken.count);
    if !store_profile(&state, &owner_key, &next).await {
        let _ = add_ground_item_drop(&state, space, taken).await;
        return gi_error(StatusCode::SERVICE_UNAVAILABLE, "store_failed");
    }
    gi_ok(json!({
        "profile": next,
        "picked": { "itemId": taken.item_id, "count": taken.count },
    }))
}
