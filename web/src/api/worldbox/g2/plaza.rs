//! 原本 web/app/api/worldbox/plaza/route.ts の移植。

use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::Response;
use serde_json::json;

use super::shared::*;
use crate::api::worldbox::{
    wb_error, wb_kv_get_string, wb_kv_set_string, wb_ok, wb_owner_key, wb_parse_body,
    wb_same_origin, wb_session, wb_user_lock,
};
use crate::weblib::worldbox::g2::inv::{add_item, apply_rest};
use crate::AppState;

const FOUNTAIN_COST: i64 = 10;
const FOUNTAIN_ITEMS: [&str; 5] = ["wood", "stone", "herb", "flower", "apple"];
const FOUNTAIN_ITEM_CHANCE: f64 = 0.25;
const REST_COOLDOWN_MS: i64 = 3 * 60 * 1000;

pub async fn post_plaza(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    uri: Uri,
    body: axum::body::Bytes,
) -> Response {
    if !wb_same_origin(&state, &headers, &uri) {
        return wb_error(StatusCode::FORBIDDEN, "bad_origin");
    }
    let Some(session) = wb_session(&state, &headers) else {
        return wb_error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    if session.provider.as_str() != "discord" {
        return wb_error(StatusCode::FORBIDDEN, "unauthorized");
    }
    let owner_key = wb_owner_key(&session);
    let _guard = wb_user_lock(&owner_key).await;
    let discord_id = session.id.clone();

    let Some(body_json) = wb_parse_body(&body) else {
        return wb_error(StatusCode::BAD_REQUEST, "bad_json");
    };
    let action = body_json.get("action").and_then(|v| v.as_str());

    if action == Some("fountain") {
        if !enabled(&state) {
            return wb_error(StatusCode::SERVICE_UNAVAILABLE, "economy_unavailable");
        }
        let station = load_my_lobby_station(&state, &owner_key).await;
        if station.as_deref() != Some("fountain") {
            return wb_error(StatusCode::CONFLICT, "not_at_fountain");
        }
        let (balance, ops) = tokio::join!(
            read_user_balance(&state, &discord_id),
            load_my_economy_ops(&state, &owner_key),
        );
        let pending_spend: i64 = ops
            .iter()
            .filter(|op| {
                op.get("status").and_then(|s| s.as_str()) == Some("pending")
                    && op.get("kind").and_then(|s| s.as_str()) == Some("spend")
            })
            .map(|op| op.get("amount").and_then(|a| a.as_i64()).unwrap_or(0))
            .sum();
        match balance {
            Some(b) if b - pending_spend >= FOUNTAIN_COST => {}
            _ => return wb_error(StatusCode::CONFLICT, "insufficient_balance"),
        }
        let op = crate::weblib::worldbox::g3::bridge::build_economy_op(
            &crate::weblib::worldbox::g3::bridge::BuildOpInput {
                kind: "spend",
                user_key: &owner_key,
                discord_id: &json!(discord_id),
                amount: &json!(FOUNTAIN_COST),
                reason: &json!("fountain_offering"),
                to_discord_id: None,
                from_discord_id: None,
                payout: None,
                prepaid: None,
            },
            &random_uuid(),
            now_ms(),
        );
        let enqueued = match &op {
            Some(op) => enqueue_economy_op(&state, op).await,
            None => false,
        };
        if !enqueued {
            return wb_error(StatusCode::SERVICE_UNAVAILABLE, "economy_unavailable");
        }
        let mut item: Option<String> = None;
        if rand_f64() < FOUNTAIN_ITEM_CHANCE {
            let idx =
                (rand_f64() * FOUNTAIN_ITEMS.len() as f64).floor() as usize % FOUNTAIN_ITEMS.len();
            let chosen = FOUNTAIN_ITEMS[idx];
            item = Some(chosen.to_string());
            let profile = load_profile(&state, &owner_key).await;
            let next = add_item(&profile, chosen, 1);
            let _ = store_profile(&state, &owner_key, &next).await;
        }
        return wb_ok(json!({ "ok": true, "stamina": true, "item": item }));
    }

    if action == Some("rest") {
        let station = load_my_lobby_station(&state, &owner_key).await;
        if station.as_deref() != Some("rest") {
            return wb_error(StatusCode::CONFLICT, "not_at_rest");
        }
        let key = format!("last:{owner_key}");
        let raw = wb_kv_get_string(&state, NS_REST, &key).await;
        let last: Option<i64> = raw
            .as_ref()
            .and_then(|s| s.parse::<f64>().ok())
            .map(|n| n as i64);
        let now = now_ms();
        if let Some(last) = last {
            if now - last < REST_COOLDOWN_MS {
                let retry = ((REST_COOLDOWN_MS - (now - last)) as f64 / 1000.0).ceil() as i64;
                return crate::api::worldbox::wb_json(
                    StatusCode::CONFLICT,
                    json!({ "error": "rest_cooldown", "retryAfterSec": retry }),
                );
            }
        }
        let _ = wb_kv_set_string(&state, NS_REST, &key, &now.to_string()).await;
        let saved = load_save(&state, &owner_key).await;
        let rest_point = match &saved {
            Some(s) => match s.world_return {
                Some(p) => Some((p.x, p.y)),
                None => {
                    if s.space == "world" {
                        Some((s.x, s.y))
                    } else {
                        None
                    }
                }
            },
            None => None,
        };
        let profile = load_profile(&state, &owner_key).await;
        let rested = apply_rest(&profile, rest_point, now);
        let _ = store_profile(&state, &owner_key, &rested).await;
        return wb_ok(json!({ "ok": true, "stamina": true, "profile": rested }));
    }

    wb_error(StatusCode::BAD_REQUEST, "bad_action")
}
