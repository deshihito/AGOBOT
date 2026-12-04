//! 原本: app/api/worldbox/stalls/route.ts

use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::Response;
use serde_json::{json, Value};

use crate::api::worldbox::{
    wb_ok, wb_owner_key, wb_parse_body, wb_same_origin, wb_session, wb_user_lock,
};
use crate::auth::session::AuthProvider;
use crate::weblib::worldbox::g3::bridge::{build_economy_op, BuildOpInput};
use crate::weblib::worldbox::g3::items as wb_items;
use crate::weblib::worldbox::g3::profile as wb_profile;
use crate::weblib::worldbox::g3::shared as wb_shared;
use crate::weblib::worldbox::g3::stalls as wb_stalls;
use crate::weblib::worldbox::g3::util::{now_ms, rand_f64};
use crate::AppState;

use super::online;
use super::utilx::{as_f64, base36, err, err400, err409, err500, err503, field, query_param};

const MAX_ACTION_DISTANCE: i64 = 2;

/// 原本 checkedCoord: 数値・有限・座標上限内なら floor した座標。
fn checked_coord(x_raw: &Value, y_raw: &Value) -> Option<(i64, i64)> {
    let x = as_f64(x_raw)?;
    let y = as_f64(y_raw)?;
    let x = x.floor() as i64;
    let y = y.floor() as i64;
    if x.abs() > wb_shared::WORLD_COORD_LIMIT || y.abs() > wb_shared::WORLD_COORD_LIMIT {
        return None;
    }
    Some((x, y))
}

/// 本人のワールド位置（プレゼンス → セーブ）。無ければ None。
async fn actor_world_position(state: &AppState, owner_key: &str) -> Option<(f64, f64)> {
    let self_id = wb_shared::presence_id_for(owner_key);
    let now = now_ms();
    let entries = online::list_presence(state).await;
    for entry in &entries {
        if entry.get("id").and_then(|v| v.as_str()) == Some(self_id.as_str())
            && entry.get("space").and_then(|v| v.as_str()) == Some("world")
            && now - entry.get("ts").and_then(|v| v.as_i64()).unwrap_or(0) <= 15_000
        {
            return Some((
                entry.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0),
                entry.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0),
            ));
        }
    }
    let saved = wb_shared::parse_save(
        online::load_worldbox_save(state, owner_key)
            .await
            .as_deref(),
    )?;
    if saved.get("space").and_then(|v| v.as_str()) == Some("world") {
        return Some((
            saved.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0),
            saved.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0),
        ));
    }
    None
}

/// 原本 nearTile: 位置が分からない場合は通す。
async fn near_tile(state: &AppState, owner_key: &str, x: i64, y: i64) -> bool {
    let Some((px, py)) = actor_world_position(state, owner_key).await else {
        return true;
    };
    let dx = (px.floor() as i64 - x).abs();
    let dy = (py.floor() as i64 - y).abs();
    dx.max(dy) <= MAX_ACTION_DISTANCE
}

/// そのタイルに屋台が設置されていて有効か + 設置者の presence ID。
async fn stall_tile_owner(state: &AppState, x: i64, y: i64) -> (bool, Option<String>) {
    let Some(ov) = online::load_tile_override(state, x, y).await else {
        return (false, None);
    };
    let Some(block) = ov.get("block") else {
        return (false, None);
    };
    // isOverrideActive: until が無いか、まだ未来
    let active = match ov.get("until").and_then(|v| v.as_f64()) {
        Some(until) => until > now_ms() as f64,
        None => true,
    };
    if !active || !wb_stalls::is_stall_item(block.get("itemId").and_then(|v| v.as_str())) {
        return (false, None);
    }
    (
        true,
        block
            .get("ownerId")
            .and_then(|v| v.as_str())
            .map(str::to_string),
    )
}

fn stall_view(stall: &Value, mine: bool) -> Value {
    let item_id = stall.get("itemId").and_then(|v| v.as_str()).unwrap_or("");
    let name = wb_items::item_by_id_str(item_id)
        .and_then(|d| d.get("name"))
        .and_then(|v| v.as_str())
        .unwrap_or(item_id);
    json!({
        "itemId": item_id,
        "name": name,
        "price": stall.get("price").cloned().unwrap_or(json!(0)),
        "count": stall.get("count").cloned().unwrap_or(json!(0)),
        "mine": mine,
    })
}

pub async fn get_stalls(state: State<Arc<AppState>>, headers: HeaderMap, uri: Uri) -> Response {
    let Some(session) = wb_session(&state, &headers) else {
        return err(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    if state.bot_api.is_none() {
        return err503("stalls_unavailable");
    }
    let owner_key = wb_owner_key(&session);
    let qx = query_param(uri.query(), "x");
    let qy = query_param(uri.query(), "y");
    let (Some(qx), Some(qy)) = (qx, qy) else {
        return err400("invalid_request");
    };
    if qx.trim().is_empty() || qy.trim().is_empty() {
        return err400("invalid_request");
    }
    let coord = checked_coord(
        &json!(qx.parse::<f64>().unwrap_or(f64::NAN)),
        &json!(qy.parse::<f64>().unwrap_or(f64::NAN)),
    );
    let Some((x, y)) = coord else {
        return err400("invalid_request");
    };
    let stall = online::load_stall(&state, x, y).await;
    let stall_json = match &stall {
        Some(s) => stall_view(
            s,
            s.get("ownerKey").and_then(|v| v.as_str()) == Some(owner_key.as_str()),
        ),
        None => Value::Null,
    };
    wb_ok(json!({ "stall": stall_json }))
}

pub async fn post_stalls(
    state: State<Arc<AppState>>,
    headers: HeaderMap,
    uri: Uri,
    body: axum::body::Bytes,
) -> Response {
    if !wb_same_origin(&state, &headers, &uri) {
        return err(StatusCode::FORBIDDEN, "forbidden");
    }
    let Some(session) = wb_session(&state, &headers) else {
        return err(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    if state.bot_api.is_none() {
        return err503("stalls_unavailable");
    }
    let Some(parsed) = wb_parse_body(&body) else {
        return err400("invalid_request");
    };
    let Some((x, y)) = checked_coord(field(&parsed, "x"), field(&parsed, "y")) else {
        return err400("invalid_request");
    };
    let owner_key = wb_owner_key(&session);
    if !near_tile(&state, &owner_key, x, y).await {
        return err409("too_far");
    }
    // タイル単位＋ユーザー単位の二重ロック
    let _tile_guard = wb_user_lock(&format!("tile:{x},{y}")).await;
    let _user_guard = wb_user_lock(&owner_key).await;
    let (is_stall, tile_owner_id) = stall_tile_owner(&state, x, y).await;
    if !is_stall {
        return err(StatusCode::NOT_FOUND, "no_stall");
    }
    let stall = online::load_stall(&state, x, y).await;
    let profile = online::load_profile(&state, &owner_key).await;
    let action = field(&parsed, "action").as_str().unwrap_or("");

    match action {
        "list_item" => {
            if tile_owner_id.as_deref() != Some(wb_shared::presence_id_for(&owner_key).as_str()) {
                return err(StatusCode::FORBIDDEN, "not_owner");
            }
            if stall.is_some() {
                return err409("already_listed");
            }
            let def = wb_items::item_by_id(field(&parsed, "itemId"));
            let price = wb_stalls::valid_stall_price(field(&parsed, "price"));
            let count = wb_stalls::valid_stall_count(field(&parsed, "count"));
            let (Some(def), Some(price), Some(count)) = (def, price, count) else {
                return err400("invalid_request");
            };
            let def_id = def.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let Some(removed) = wb_profile::remove_item(&profile, def_id, count) else {
                return err409("not_enough_items");
            };
            if !online::store_profile(&state, &owner_key, &removed).await {
                return err503("store_failed");
            }
            let new_stall = json!({
                "ownerKey": owner_key, "itemId": def_id, "price": price, "count": count,
            });
            if !online::store_stall(&state, x, y, Some(&new_stall)).await {
                let _ = online::store_profile(&state, &owner_key, &profile).await;
                return err500("stalls_failed");
            }
            let def_name = def.get("name").and_then(|v| v.as_str()).unwrap_or(def_id);
            wb_ok(json!({
                "stall": {
                    "itemId": def_id, "name": def_name, "price": price, "count": count, "mine": true,
                },
                "profile": removed,
            }))
        }
        "unlist" => {
            let Some(stall) = stall else {
                return err409("not_listed");
            };
            if stall.get("ownerKey").and_then(|v| v.as_str()) != Some(owner_key.as_str()) {
                return err(StatusCode::FORBIDDEN, "not_owner");
            }
            let item_id = stall
                .get("itemId")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let count = stall.get("count").and_then(|v| v.as_i64()).unwrap_or(0);
            let back = wb_profile::add_item(&profile, &item_id, count);
            if !online::store_profile(&state, &owner_key, &back).await {
                return err503("store_failed");
            }
            if !online::store_stall(&state, x, y, None).await {
                let _ = online::store_profile(&state, &owner_key, &profile).await;
                return err500("stalls_failed");
            }
            wb_ok(json!({ "stall": null, "profile": back }))
        }
        "buy" => {
            let Some(stall) = stall else {
                return err409("not_listed");
            };
            let seller_key = stall
                .get("ownerKey")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if seller_key == owner_key {
                return err409("own_stall");
            }
            let buyer_id = if session.provider == AuthProvider::Discord {
                Some(session.id.clone())
            } else {
                None
            };
            let seller_id = seller_key.strip_prefix("discord:").map(str::to_string);
            let (Some(buyer_id), Some(seller_id)) = (buyer_id, seller_id) else {
                return err503("economy_unavailable");
            };
            let price = stall.get("price").and_then(|v| v.as_i64()).unwrap_or(0);
            let balance = online::read_user_balance(&state, &buyer_id).await;
            let Some(balance) = balance else {
                return err503("economy_unavailable");
            };
            if balance < price {
                return err409("insufficient_balance");
            }
            let now = now_ms();
            let rand_part = (rand_f64() * 0xff_ffff as f64).floor() as u64;
            let op_id = format!(
                "stall-buy-{buyer_id}-{x}-{y}-{}-{}",
                base36(now.max(0) as u64),
                base36(rand_part)
            );
            let op = build_economy_op(
                &BuildOpInput {
                    kind: "transfer",
                    user_key: &owner_key,
                    discord_id: &json!(buyer_id),
                    amount: &json!(price),
                    reason: &json!("stall_buy"),
                    to_discord_id: Some(&json!(seller_id)),
                    from_discord_id: None,
                    payout: None,
                    prepaid: None,
                },
                &op_id,
                now,
            );
            let enqueued = match op {
                Some(op) => online::enqueue_economy_op(&state, &op).await,
                None => false,
            };
            if !enqueued {
                return err503("economy_failed");
            }
            let next_stall = wb_stalls::stall_after_sale(&stall);
            if !online::store_stall(&state, x, y, next_stall.as_ref()).await {
                return err500("stalls_failed");
            }
            let item_id = stall
                .get("itemId")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let gained = wb_profile::add_item(&profile, &item_id, 1);
            if !online::store_profile(&state, &owner_key, &gained).await {
                let _ = online::store_stall(&state, x, y, Some(&stall)).await;
                return err503("store_failed");
            }
            // 売り手のギルドへ売上通知（ベストエフォート）
            {
                let state2 = state.0.clone();
                let seller_key2 = seller_key.clone();
                let item_name = wb_items::item_by_id_str(&item_id)
                    .and_then(|d| d.get("name"))
                    .and_then(|v| v.as_str())
                    .unwrap_or(&item_id)
                    .to_string();
                let remaining = next_stall
                    .as_ref()
                    .and_then(|s| s.get("count"))
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);
                tokio::spawn(async move {
                    let nations = online::load_nations_state(&state2).await;
                    let guild_id = nations
                        .get("members")
                        .and_then(|m| m.get(&seller_key2))
                        .and_then(|m| m.get("nationId"))
                        .and_then(|v| v.as_str())
                        .map(str::to_string);
                    if let Some(guild_id) = guild_id {
                        let _ = online::enqueue_union_discord_event(
                            &state2,
                            Some(&guild_id),
                            "屋台売上",
                            &format!(
                                "{item_name} ×1 が {price}コインで売れました（残り {remaining}）"
                            ),
                            None,
                        )
                        .await;
                    }
                });
            }
            let next_view = match &next_stall {
                Some(s) => stall_view(s, false),
                None => Value::Null,
            };
            wb_ok(json!({ "stall": next_view, "profile": gained }))
        }
        _ => err400("invalid_action"),
    }
}
