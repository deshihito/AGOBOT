//! 原本: app/api/worldbox/requests/route.ts

use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::Response;
use serde_json::{json, Value};

use crate::api::worldbox::{
    wb_json, wb_ok, wb_owner_key, wb_parse_body, wb_same_origin, wb_session, wb_user_lock,
};
use crate::auth::session::AuthProvider;
use crate::weblib::worldbox::g3::board as wb_board;
use crate::weblib::worldbox::g3::bridge::{build_economy_op, BuildOpInput};
use crate::weblib::worldbox::g3::economy::CoinMovement;
use crate::weblib::worldbox::g3::items as wb_items;
use crate::weblib::worldbox::g3::util::{now_ms, random_uuid};
use crate::AppState;

use super::online;
use super::utilx::{err, err400, err409, err503, field, field_str};

const BAD_REQUEST_ERRORS: [&str; 5] = [
    "invalid_request",
    "invalid_action",
    "unknown_item",
    "invalid_count",
    "invalid_reward",
];
const FORBIDDEN_ERRORS: [&str; 3] = ["not_poster", "wrong_guild", "self_fulfill"];

/// 原本 errorResponse: コード集合で 400 / 403 / 409 を振り分ける。
fn error_response(code: &str) -> Response {
    if BAD_REQUEST_ERRORS.contains(&code) {
        err400(code)
    } else if FORBIDDEN_ERRORS.contains(&code) {
        err(StatusCode::FORBIDDEN, code)
    } else {
        err409(code)
    }
}

/// 自分の依頼かどうかを付けた一覧ビュー。
fn view(req_state: &Value, guild_id: &str, owner_key: &str) -> Vec<Value> {
    wb_board::requests_for_guild(req_state, guild_id)
        .into_iter()
        .map(|r| {
            let mut item = r.clone();
            let mine = r.get("posterKey").and_then(|v| v.as_str()) == Some(owner_key);
            if let Some(obj) = item.as_object_mut() {
                obj.insert("mine".to_string(), json!(mine));
            }
            item
        })
        .collect()
}

/// coin をブリッジのオプとして冪等に積む。積めたら true。
async fn enqueue_coin(
    state: &AppState,
    owner_key: &str,
    discord_id: &str,
    coin: &CoinMovement,
    op_id: &str,
) -> bool {
    let op = build_economy_op(
        &BuildOpInput {
            kind: coin.kind,
            user_key: owner_key,
            discord_id: &json!(discord_id),
            amount: &json!(coin.amount),
            reason: &json!(coin.reason),
            to_discord_id: None,
            from_discord_id: None,
            payout: None,
            prepaid: None,
        },
        op_id,
        now_ms(),
    );
    match op {
        Some(op) => online::enqueue_economy_op_once(state, &op).await,
        None => false,
    }
}

/// 預かりオプの状態（done / pending / failed）。無い場合は failed 扱い。
async fn escrow_status(state: &AppState, poster_key: &str, request_id: &str) -> &'static str {
    match online::find_economy_op(state, poster_key, &format!("escrow-{request_id}")).await {
        Some(op) => match op.get("status").and_then(|v| v.as_str()) {
            Some("done") => "done",
            Some("pending") => "pending",
            _ => "failed",
        },
        None => "failed",
    }
}

pub async fn get_requests(state: State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let session = wb_session(&state, &headers);
    if session.is_none() || state.bot_api.is_none() {
        return wb_ok(json!({ "loggedIn": false, "me": null, "requests": [] }));
    }
    let session = session.unwrap();
    let owner_key = wb_owner_key(&session);
    let nations = online::load_nations_state(&state).await;
    let req_state = online::load_requests_state(&state).await;
    let mine = nations
        .get("members")
        .and_then(|m| m.get(&owner_key))
        .cloned();
    let Some(mine) = mine else {
        return wb_ok(json!({ "loggedIn": true, "me": null, "requests": [] }));
    };
    let guild_id = mine
        .get("nationId")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let guild_name = nations
        .get("nations")
        .and_then(|n| n.get(&guild_id))
        .and_then(|n| n.get("name"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let role = mine.get("role").cloned().unwrap_or(Value::Null);
    wb_ok(json!({
        "loggedIn": true,
        "me": { "guildId": guild_id, "guildName": guild_name, "role": role },
        "requests": view(&req_state, &guild_id, &owner_key),
    }))
}

pub async fn post_requests(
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
    if session.provider != AuthProvider::Discord {
        return err(StatusCode::FORBIDDEN, "discord_required");
    }
    if state.bot_api.is_none() {
        return err503("requests_unavailable");
    }
    // 依頼の状態は共有ドキュメント。全体を固定キーで直列化する。
    let _guard = wb_user_lock("worldbox:requests").await;
    let Some(parsed) = wb_parse_body(&body) else {
        return err400("invalid_request");
    };
    let owner_key = wb_owner_key(&session);
    let discord_id = session.id.clone();
    let nations = online::load_nations_state(&state).await;
    let mine = nations
        .get("members")
        .and_then(|m| m.get(&owner_key))
        .cloned();
    let Some(mine) = mine else {
        return error_response("not_in_nation");
    };
    let guild_id = mine
        .get("nationId")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    // 場所制約: 依頼の操作はギルドボードの前でのみ
    if online::load_my_lobby_station(&state, &owner_key)
        .await
        .as_deref()
        != Some("guild")
    {
        return error_response("not_at_guild_board");
    }
    let req_state = online::load_requests_state(&state).await;
    let action = field_str(&parsed, "action").unwrap_or_default();

    match action.as_str() {
        "post" => {
            let Some(balance) = online::read_user_balance(&state, &discord_id).await else {
                return err503("economy_unavailable");
            };
            let request_id = random_uuid();
            let input = wb_board::PostRequestInput {
                id: &request_id,
                guild_id: &guild_id,
                poster_key: &owner_key,
                poster_name: &session.username,
                item_id: field(&parsed, "itemId"),
                count: field(&parsed, "count"),
                reward: field(&parsed, "reward"),
                now: now_ms(),
            };
            let out = match wb_board::post_request(&req_state, &input, balance) {
                Ok(out) => out,
                Err(code) => return error_response(code),
            };
            if !online::store_requests_state(&state, &out.state).await {
                return err503("store_failed");
            }
            if !enqueue_coin(
                &state,
                &owner_key,
                &discord_id,
                &out.coin,
                &format!("escrow-{request_id}"),
            )
            .await
            {
                let _ = online::store_requests_state(&state, &req_state).await;
                return err503("economy_failed");
            }
            let item_name = wb_items::item_by_id_str(
                out.request
                    .get("itemId")
                    .and_then(|v| v.as_str())
                    .unwrap_or(""),
            )
            .and_then(|d| d.get("name"))
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .unwrap_or_else(|| {
                out.request
                    .get("itemId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string()
            });
            let poster_name = out
                .request
                .get("posterName")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let count = out
                .request
                .get("count")
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            let reward = out
                .request
                .get("reward")
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            let _ = online::enqueue_union_discord_event(
                &state,
                Some(&guild_id),
                "ギルド依頼",
                &format!("{poster_name} が {item_name} ×{count} を募集（報酬 {reward}コイン）"),
                Some(format!("req-post-{request_id}")),
            )
            .await;
            wb_ok(json!({
                "requests": view(&out.state, &guild_id, &owner_key),
                "request": out.request,
            }))
        }
        "fulfill" => {
            let Some(request_id) = field_str(&parsed, "requestId") else {
                return err400("invalid_request");
            };
            let target = req_state
                .get("requests")
                .and_then(|r| r.get(&request_id))
                .cloned();
            let Some(target) = target else {
                return error_response("not_found");
            };
            let poster_key = target
                .get("posterKey")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            match escrow_status(&state, &poster_key, &request_id).await {
                "pending" => return error_response("escrow_pending"),
                "failed" => return error_response("escrow_failed"),
                _ => {}
            }
            let fulfiller_profile = online::load_profile(&state, &owner_key).await;
            let poster_profile = online::load_profile(&state, &poster_key).await;
            let out = match wb_board::fulfill_request(
                &req_state,
                &request_id,
                &guild_id,
                &owner_key,
                &fulfiller_profile,
                &poster_profile,
            ) {
                Ok(out) => out,
                Err(code) => return error_response(code),
            };
            if !online::store_profile(&state, &owner_key, &out.fulfiller_profile).await {
                return err503("store_failed");
            }
            if !online::store_profile(&state, &poster_key, &out.poster_profile).await {
                let _ = online::store_profile(&state, &owner_key, &fulfiller_profile).await;
                return err503("store_failed");
            }
            if !online::store_requests_state(&state, &out.state).await {
                let _ = online::store_profile(&state, &owner_key, &fulfiller_profile).await;
                let _ = online::store_profile(&state, &poster_key, &poster_profile).await;
                return err503("store_failed");
            }
            if !enqueue_coin(
                &state,
                &owner_key,
                &discord_id,
                &out.coin,
                &format!("reward-{request_id}"),
            )
            .await
            {
                let _ = online::store_profile(&state, &owner_key, &fulfiller_profile).await;
                let _ = online::store_profile(&state, &poster_key, &poster_profile).await;
                let _ = online::store_requests_state(&state, &req_state).await;
                return err503("economy_failed");
            }
            let settled =
                online::wait_for_op_done(&state, &owner_key, &format!("reward-{request_id}"), None)
                    .await;
            if let Some(settled) = &settled {
                if settled.get("status").and_then(|v| v.as_str()) == Some("failed") {
                    let _ = online::store_profile(&state, &owner_key, &fulfiller_profile).await;
                    let _ = online::store_profile(&state, &poster_key, &poster_profile).await;
                    let _ = online::store_requests_state(&state, &req_state).await;
                    let op_error = settled.get("error").cloned().unwrap_or(Value::Null);
                    return wb_json(
                        StatusCode::CONFLICT,
                        json!({ "error": "economy_failed", "opError": op_error }),
                    );
                }
            }
            let item_name = wb_items::item_by_id_str(
                out.request
                    .get("itemId")
                    .and_then(|v| v.as_str())
                    .unwrap_or(""),
            )
            .and_then(|d| d.get("name"))
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .unwrap_or_else(|| {
                out.request
                    .get("itemId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string()
            });
            let poster_name = out
                .request
                .get("posterName")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let count = out
                .request
                .get("count")
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            let _ = online::enqueue_union_discord_event(
                &state,
                Some(&guild_id),
                "依頼達成",
                &format!(
                    "{} が {} の依頼（{} ×{}）を納品",
                    session.username, poster_name, item_name, count
                ),
                Some(format!("req-ful-{request_id}")),
            )
            .await;
            wb_ok(json!({
                "requests": view(&out.state, &guild_id, &owner_key),
                "profile": out.fulfiller_profile,
                "request": out.request,
            }))
        }
        "cancel" => {
            let Some(request_id) = field_str(&parsed, "requestId") else {
                return err400("invalid_request");
            };
            let out = match wb_board::cancel_request(&req_state, &request_id, &owner_key) {
                Ok(out) => out,
                Err(code) => return error_response(code),
            };
            let esc = escrow_status(&state, &owner_key, &request_id).await;
            if esc == "pending" {
                return error_response("escrow_pending");
            }
            if !online::store_requests_state(&state, &out.state).await {
                return err503("store_failed");
            }
            if esc == "done" {
                if !enqueue_coin(
                    &state,
                    &owner_key,
                    &discord_id,
                    &out.coin,
                    &format!("refund-{request_id}"),
                )
                .await
                {
                    let _ = online::store_requests_state(&state, &req_state).await;
                    return err503("economy_failed");
                }
                let settled = online::wait_for_op_done(
                    &state,
                    &owner_key,
                    &format!("refund-{request_id}"),
                    None,
                )
                .await;
                if let Some(settled) = &settled {
                    if settled.get("status").and_then(|v| v.as_str()) == Some("failed") {
                        let _ = online::store_requests_state(&state, &req_state).await;
                        let op_error = settled.get("error").cloned().unwrap_or(Value::Null);
                        return wb_json(
                            StatusCode::CONFLICT,
                            json!({ "error": "economy_failed", "opError": op_error }),
                        );
                    }
                }
            }
            wb_ok(json!({
                "requests": view(&out.state, &guild_id, &owner_key),
            }))
        }
        _ => err400("invalid_action"),
    }
}
