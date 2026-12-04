//! 原本: app/api/worldbox/economy/route.ts

use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::Response;
use serde_json::json;

use crate::api::worldbox::{wb_ok, wb_owner_key, wb_parse_body, wb_same_origin, wb_session};
use crate::auth::session::{AuthProvider, SessionInfo};
use crate::weblib::worldbox::g3::bridge::{build_economy_op, BuildOpInput};
use crate::weblib::worldbox::g3::util::{now_ms, random_uuid};
use crate::AppState;

use super::online;
use super::utilx::{discord_id_shape, err, err400, err500, err503, field, op_status};

/// 経済の本人ゲート。原本 economySession: 未ログイン 401、Discord 以外 403。
pub fn economy_session(state: &AppState, headers: &HeaderMap) -> Result<SessionInfo, Response> {
    let Some(session) = wb_session(state, headers) else {
        return Err(err(StatusCode::UNAUTHORIZED, "unauthorized"));
    };
    if session.provider != AuthProvider::Discord {
        return Err(err(StatusCode::FORBIDDEN, "discord_required"));
    }
    Ok(session)
}

pub async fn get_economy(state: State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let session = match economy_session(&state, &headers) {
        Ok(s) => s,
        Err(r) => return r,
    };
    if state.bot_api.is_none() {
        return err503("economy_unavailable");
    }
    let user_key = wb_owner_key(&session);
    let balance = online::read_user_balance(&state, &session.id).await;
    let ops = online::load_my_economy_ops(&state, &user_key).await;
    match balance {
        Some(balance) => wb_ok(json!({ "balance": balance, "ops": ops })),
        None => err503("economy_unavailable"),
    }
}

pub async fn post_economy(
    state: State<Arc<AppState>>,
    headers: HeaderMap,
    uri: Uri,
    body: axum::body::Bytes,
) -> Response {
    if !wb_same_origin(&state, &headers, &uri) {
        return err(StatusCode::FORBIDDEN, "forbidden");
    }
    let session = match economy_session(&state, &headers) {
        Ok(s) => s,
        Err(r) => return r,
    };
    if state.bot_api.is_none() {
        return err503("economy_unavailable");
    }
    let Some(parsed) = wb_parse_body(&body) else {
        return err400("invalid_request");
    };
    if field(&parsed, "action").as_str() != Some("transfer") {
        return err400("invalid_action");
    }
    let user_key = wb_owner_key(&session);
    let amount = field(&parsed, "amount").clone();
    let to = field(&parsed, "toDiscordId").clone();
    let op = build_economy_op(
        &BuildOpInput {
            kind: "transfer",
            user_key: &user_key,
            discord_id: &json!(session.id),
            amount: &amount,
            reason: &json!("transfer"),
            to_discord_id: Some(&to),
            from_discord_id: None,
            payout: None,
            prepaid: None,
        },
        &random_uuid(),
        now_ms(),
    );
    let Some(op) = op else {
        // 受け手の形・自分宛て・金額のどれが壊れているかでコードを分ける
        match to.as_str() {
            Some(t) if discord_id_shape(t) => {
                if t == session.id {
                    return err400("self_transfer");
                }
                return err400("invalid_amount");
            }
            _ => return err400("invalid_recipient"),
        }
    };
    // 場所制約: 送金は銀行の前でのみ
    if online::load_my_lobby_station(&state, &user_key)
        .await
        .as_deref()
        != Some("bank")
    {
        return err(StatusCode::CONFLICT, "not_at_bank");
    }
    let op_id = op
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let final_op = match online::submit_economy_op(&state, &op).await {
        online::SubmitResult::Unavailable => return err500("economy_failed"),
        online::SubmitResult::Pending(pending_op) => {
            online::wait_for_op_done(&state, &user_key, &op_id, None)
                .await
                .unwrap_or(pending_op)
        }
        online::SubmitResult::Done(done) => done,
        online::SubmitResult::Failed(failed) => failed,
    };
    if op_status(&final_op) != "pending" {
        let balance = online::read_user_balance(&state, &session.id).await;
        let mut out = json!({ "ok": true, "op": final_op });
        if let Some(balance) = balance {
            out.as_object_mut()
                .unwrap()
                .insert("balance".to_string(), json!(balance));
        }
        return wb_ok(out);
    }
    wb_ok(json!({ "ok": true, "op": final_op }))
}
