//! 原本 web/app/api/worldbox/warp/route.ts の移植。

use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::Response;
use serde_json::json;

use super::shared::*;
use crate::api::worldbox::{
    wb_error, wb_kv_get_json, wb_ok, wb_owner_key, wb_parse_body, wb_same_origin, wb_session,
    wb_user_lock,
};
use crate::weblib::worldbox::g1::save::WorldBoxState;
use crate::weblib::worldbox::g2::warp as ww;
use crate::AppState;

async fn load_porter(state: &AppState, guild_id: &str) -> Option<ww::UnionPorter> {
    if !enabled(state) {
        return None;
    }
    let raw = wb_kv_get_json(state, NS_WARP, guild_id).await;
    ww::parse_porter(raw.as_ref())
}

fn display_name(session: &crate::auth::session::SessionInfo) -> &str {
    let u = session.username.trim();
    if u.is_empty() {
        "プレイヤー"
    } else {
        u
    }
}

pub async fn get_warp(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(session) = wb_session(&state, &headers) else {
        return wb_error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    if !enabled(&state) {
        return wb_error(StatusCode::SERVICE_UNAVAILABLE, "warp_unavailable");
    }
    let owner_key = wb_owner_key(&session);
    let nations = load_nations_state(&state).await;
    let mine = nations.members.get(&owner_key);
    let Some(mine) = mine.filter(|nid| nations.nations.contains_key(*nid)) else {
        return wb_ok(json!({ "porter": null, "guildId": null }));
    };
    let porter = load_porter(&state, mine).await;
    wb_ok(json!({
        "porter": porter.as_ref().map(|p| json!({ "x": p.x, "y": p.y })),
        "guildId": mine,
    }))
}

pub async fn post_warp(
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
        return wb_error(StatusCode::SERVICE_UNAVAILABLE, "warp_unavailable");
    }
    let Some(body_json) = wb_parse_body(&body) else {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_request");
    };
    let action = body_json.get("action").and_then(|v| v.as_str());
    if action != Some("teleport") && action != Some("home") {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_request");
    }
    let owner_key = wb_owner_key(&session);
    let prev = load_save(&state, &owner_key).await;
    if let Some(p) = &prev {
        if p.space != "world" {
            return wb_error(StatusCode::CONFLICT, "not_in_world");
        }
    }
    let prev_return = prev.as_ref().and_then(|p| p.world_return);
    let now = now_ms();

    if action == Some("home") {
        if !enabled(&state) {
            return wb_error(StatusCode::SERVICE_UNAVAILABLE, "warp_unavailable");
        }
        let _guard = wb_user_lock(&owner_key).await;
        let profile = load_profile(&state, &owner_key).await;
        let respawn = profile.get("respawn").and_then(|r| {
            let o = r.as_object()?;
            Some((o.get("x")?.as_f64()?, o.get("y")?.as_f64()?))
        });
        let Some(respawn) = respawn else {
            return wb_error(StatusCode::CONFLICT, "no_home");
        };
        let last_damage = profile
            .get("lastDamageAt")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        if now - last_damage < ww::HOME_WARP_COMBAT_COOLDOWN_MS {
            return wb_error(StatusCode::CONFLICT, "combat_cooldown");
        }
        let home_warp_at = profile
            .get("homeWarpAt")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        if now - home_warp_at < ww::HOME_WARP_COOLDOWN_MS {
            return wb_error(StatusCode::CONFLICT, "warp_cooldown");
        }
        let dest = ww::home_destination(respawn.0, respawn.1);
        let mut next_profile = profile.clone();
        if let Some(o) = next_profile.as_object_mut() {
            o.insert("homeWarpAt".into(), json!(now));
        }
        if !store_profile(&state, &owner_key, &next_profile).await {
            return wb_error(StatusCode::INTERNAL_SERVER_ERROR, "store_failed");
        }
        drop(_guard);
        let save = WorldBoxState {
            space: "world".to_string(),
            x: dest.0,
            y: dest.1,
            world_return: prev_return,
        };
        store_save(&state, &owner_key, &save, Some(now)).await;
        put_presence(
            &state,
            &owner_key,
            display_name(&session),
            dest.0,
            dest.1,
            "world",
            now,
            Some(now),
        )
        .await;
        return wb_ok(json!({
            "ok": true,
            "x": dest.0,
            "y": dest.1,
            "profile": next_profile,
        }));
    }

    // teleport
    let nations = load_nations_state(&state).await;
    let mine = nations.members.get(&owner_key);
    let Some(mine) = mine.filter(|nid| nations.nations.contains_key(*nid)) else {
        return wb_error(StatusCode::CONFLICT, "not_in_union");
    };
    let Some(porter) = load_porter(&state, mine).await else {
        return wb_error(StatusCode::CONFLICT, "no_porter");
    };
    let dest = ww::porter_destination(&porter);
    let save = WorldBoxState {
        space: "world".to_string(),
        x: dest.0,
        y: dest.1,
        world_return: prev_return,
    };
    store_save(&state, &owner_key, &save, Some(now)).await;
    put_presence(
        &state,
        &owner_key,
        display_name(&session),
        dest.0,
        dest.1,
        "world",
        now,
        Some(now),
    )
    .await;
    wb_ok(json!({
        "ok": true,
        "x": dest.0,
        "y": dest.1,
        "guildId": mine,
    }))
}
