//! 原本 web/app/api/worldbox/containers/route.ts の移植。

use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::Response;
use serde_json::json;

use super::shared::*;
use crate::api::worldbox::{
    wb_error, wb_ok, wb_owner_key, wb_parse_body, wb_same_origin, wb_session, wb_user_lock,
};
use crate::weblib::worldbox::g2::containers as wc;
use crate::weblib::worldbox::g2::lobby::{self, LobbyObject, TENT_H};
use crate::weblib::worldbox::g2::tiles as wt;
use crate::weblib::worldbox::g2::util::{
    can_access_scope, is_access_scope, parse_access_scope, AccessContext,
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

fn parse_container_space(raw: Option<&str>) -> &'static str {
    match raw {
        Some("tent") => "tent",
        Some("lobby") => "lobby",
        Some("lobby2") => "lobby2",
        Some("lobby3") => "lobby3",
        _ => "world",
    }
}

struct Resolved {
    item_id: String,
    owner_id: String,
    state: wc::ContainerState,
    store_space: String,
    store_x: i64,
    store_y: i64,
}

async fn resolve_container(
    state: &AppState,
    owner_key: &str,
    space: &str,
    x: i64,
    y: i64,
) -> Result<Resolved, (String, StatusCode)> {
    let self_id = presence_id_for(owner_key);
    if space != "world" {
        let objects: Vec<LobbyObject> = if space == "tent" {
            let profile = load_profile(state, owner_key).await;
            let tier = profile
                .get("tentTier")
                .and_then(|t| t.as_i64())
                .unwrap_or(0);
            lobby::tent_objects(tier)
        } else {
            indoor_objects_for(state, owner_key, space)
                .await
                .unwrap_or_default()
        };
        let tent_h = if space == "tent" {
            let profile = load_profile(state, owner_key).await;
            let tier = profile
                .get("tentTier")
                .and_then(|t| t.as_i64())
                .unwrap_or(0);
            Some(lobby::tent_size(tier).1)
        } else {
            None
        };
        let obj = objects.iter().find(|o| {
            wc::is_container_item(o.sprite)
                && x >= o.x
                && x < o.x + o.w
                && y >= o.y
                && y < o.y + o.h
        });
        let Some(obj) = obj else {
            return Err(("no_container".into(), StatusCode::NOT_FOUND));
        };
        let store_x = obj.x;
        let store_y = match tent_h {
            Some(h) => obj.y - (h - TENT_H),
            None => obj.y,
        };
        let stored = load_container(state, space, store_x, store_y, obj.sprite).await;
        let st = stored.unwrap_or_else(|| wc::empty_container(&self_id, obj.sprite));
        return Ok(Resolved {
            item_id: obj.sprite.to_string(),
            owner_id: self_id,
            state: st,
            store_space: space.to_string(),
            store_x,
            store_y,
        });
    }
    let ov = load_tile_override(state, x, y).await;
    let block = ov
        .as_ref()
        .filter(|o| wt::is_override_active(Some(*o), now_ms()))
        .and_then(|o| o.block.clone());
    let Some(block) = block.filter(|b| wc::is_container_item(&b.item_id)) else {
        return Err(("no_container".into(), StatusCode::NOT_FOUND));
    };
    let stored = load_container(state, "world", x, y, &block.item_id).await;
    let st = stored.unwrap_or_else(|| wc::empty_container(&block.owner_id, &block.item_id));
    Ok(Resolved {
        item_id: block.item_id.clone(),
        owner_id: block.owner_id.clone(),
        state: st,
        store_space: "world".to_string(),
        store_x: x,
        store_y: y,
    })
}

/// world コンテナの ACL（原本 checkWorldContainerAcl）。拒否なら Some。
async fn check_world_acl(
    state: &AppState,
    owner_key: &str,
    resolved: &Resolved,
) -> Option<Response> {
    let access = parse_access_scope(resolved.state.access.as_deref());
    if access == "public" {
        return None;
    }
    let self_id = presence_id_for(owner_key);
    if resolved.owner_id == self_id {
        return None;
    }
    if access == "owner" {
        return Some(wb_error(StatusCode::FORBIDDEN, "not_allowed"));
    }
    let nations = load_nations_state(state).await;
    let allowed = can_access_scope(
        access,
        &AccessContext {
            actor_id: &self_id,
            owner_id: &resolved.owner_id,
            actor_nation_id: nations.members.get(owner_key).map(|s| s.as_str()),
            owner_nation_id: nation_id_for_presence_id(&nations, &resolved.owner_id).as_deref(),
        },
    );
    if allowed {
        None
    } else {
        Some(wb_error(StatusCode::FORBIDDEN, "not_allowed"))
    }
}

async fn check_position(
    state: &AppState,
    owner_key: &str,
    space: &str,
    x: i64,
    y: i64,
) -> Option<Response> {
    let pos = actor_pos_in_space(state, owner_key, space).await;
    let Some(pos) = pos else {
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

pub async fn get_containers(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let Some(session) = wb_session(&state, &headers) else {
        return wb_error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    if !enabled(&state) {
        return wb_error(StatusCode::SERVICE_UNAVAILABLE, "containers_unavailable");
    }
    let x_raw = q.get("x");
    let y_raw = q.get("y");
    if x_raw.map(|s| s.trim().is_empty()).unwrap_or(false)
        || y_raw.map(|s| s.trim().is_empty()).unwrap_or(false)
    {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_tile");
    }
    let coord = checked_coord(
        x_raw.and_then(|s| s.parse::<f64>().ok()),
        y_raw.and_then(|s| s.parse::<f64>().ok()),
    );
    let Some((x, y)) = coord else {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_tile");
    };
    let space = parse_container_space(q.get("space").map(|s| s.as_str()));
    let owner_key = wb_owner_key(&session);
    if let Some(resp) = check_position(&state, &owner_key, space, x, y).await {
        return resp;
    }
    let resolved = match resolve_container(&state, &owner_key, space, x, y).await {
        Ok(r) => r,
        Err((e, status)) => return wb_error(status, &e),
    };
    if space == "world" {
        if let Some(resp) = check_world_acl(&state, &owner_key, &resolved).await {
            return resp;
        }
    }
    let self_id = presence_id_for(&owner_key);
    wb_ok(json!({
        "ok": true,
        "x": x,
        "y": y,
        "itemId": resolved.item_id,
        "capacity": wc::container_capacity(&resolved.item_id),
        "access": parse_access_scope(resolved.state.access.as_deref()),
        "mine": space != "world" || resolved.owner_id == self_id,
        "container": resolved.state.to_value(),
    }))
}

pub async fn post_containers(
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
        return wb_error(StatusCode::SERVICE_UNAVAILABLE, "containers_unavailable");
    }
    let Some(body_json) = wb_parse_body(&body) else {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_request");
    };
    let fields = body_json.as_object().cloned().unwrap_or_default();
    let action = fields.get("action").and_then(|v| v.as_str());
    if action != Some("move") && action != Some("set_access") {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_action");
    }
    let coord = checked_coord(
        fields.get("x").and_then(|v| v.as_f64()),
        fields.get("y").and_then(|v| v.as_f64()),
    );
    let Some((x, y)) = coord else {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_tile");
    };
    let space = parse_container_space(fields.get("space").and_then(|v| v.as_str()));
    if action == Some("set_access") && space != "world" {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_action");
    }
    let owner_key = wb_owner_key(&session);
    if let Some(resp) = check_position(&state, &owner_key, space, x, y).await {
        return resp;
    }

    let _c_guard = wb_user_lock(&format!("container:{space}:{x},{y}")).await;
    let _u_guard = wb_user_lock(&owner_key).await;

    let resolved = match resolve_container(&state, &owner_key, space, x, y).await {
        Ok(r) => r,
        Err((e, status)) => return wb_error(status, &e),
    };
    let self_id = presence_id_for(&owner_key);

    if action == Some("set_access") {
        if resolved.owner_id != self_id {
            return wb_error(StatusCode::FORBIDDEN, "not_owner");
        }
        let access_raw = fields.get("access").and_then(|v| v.as_str());
        if !is_access_scope(access_raw) {
            return wb_error(StatusCode::BAD_REQUEST, "invalid_access");
        }
        let mut next_state = resolved.state.clone();
        next_state.access = if access_raw == Some("public") {
            None
        } else {
            access_raw.map(|s| s.to_string())
        };
        if !store_container(
            &state,
            &resolved.store_space,
            resolved.store_x,
            resolved.store_y,
            Some(&next_state),
        )
        .await
        {
            return wb_error(StatusCode::INTERNAL_SERVER_ERROR, "containers_failed");
        }
        return wb_ok(json!({
            "ok": true,
            "access": access_raw.unwrap_or("public"),
            "mine": true,
            "container": next_state.to_value(),
        }));
    }

    if space == "world" {
        if let Some(resp) = check_world_acl(&state, &owner_key, &resolved).await {
            return resp;
        }
    }
    let profile = load_profile(&state, &owner_key).await;
    let Some(moved) = wc::move_container_slot(
        &profile,
        &resolved.state,
        fields.get("from"),
        fields.get("to"),
    ) else {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_action");
    };
    if !store_container(
        &state,
        &resolved.store_space,
        resolved.store_x,
        resolved.store_y,
        Some(&moved.container),
    )
    .await
    {
        return wb_error(StatusCode::INTERNAL_SERVER_ERROR, "containers_failed");
    }
    if !store_profile(&state, &owner_key, &moved.profile).await {
        let _ = store_container(
            &state,
            &resolved.store_space,
            resolved.store_x,
            resolved.store_y,
            Some(&resolved.state),
        )
        .await;
        return wb_error(StatusCode::INTERNAL_SERVER_ERROR, "containers_failed");
    }
    wb_ok(json!({
        "ok": true,
        "profile": moved.profile,
        "container": moved.container.to_value(),
        "access": parse_access_scope(moved.container.access.as_deref()),
        "mine": space != "world" || resolved.owner_id == self_id,
    }))
}
