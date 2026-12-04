//! 原本: app/api/worldbox/trade/route.ts

use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::Response;
use serde_json::{json, Map, Value};

use crate::api::worldbox::{
    wb_ok, wb_owner_key, wb_parse_body, wb_same_origin, wb_session, wb_user_lock,
};
use crate::weblib::worldbox::g3::bridge::{build_economy_op, BuildOpInput};
use crate::weblib::worldbox::g3::profile as wb_profile;
use crate::weblib::worldbox::g3::shared as wb_shared;
use crate::weblib::worldbox::g3::trade as wb_trade;
use crate::weblib::worldbox::g3::util::now_ms;
use crate::AppState;

use super::online;
use super::utilx::{err, err400, err409, err500, err503, field, field_str, op_error, query_param};

fn discord_id_from_key(owner_key: &str) -> Option<String> {
    owner_key.strip_prefix("discord:").map(str::to_string)
}

fn party_key(session: &Value, side: &str) -> String {
    session
        .get(side)
        .and_then(|p| p.get("ownerKey"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

fn party_confirmed(session: &Value, side: &str) -> bool {
    session
        .get(side)
        .and_then(|p| p.get("confirmed"))
        .and_then(|v| v.as_bool())
        == Some(true)
}

/// 原本 expireIfNeeded: 期限切れなら cancelled にして保存し、索引を消す。
async fn expire_if_needed(state: &AppState, session: Value, now: i64) -> Value {
    if !wb_trade::is_trade_expired(&session, now) {
        return session;
    }
    let mut cancelled = session.clone();
    if let Some(obj) = cancelled.as_object_mut() {
        obj.insert("status".to_string(), json!("cancelled"));
        obj.insert("updatedAt".to_string(), json!(now));
    }
    let _ = online::store_trade_session(state, &cancelled).await;
    online::clear_active_trade_index(state, &party_key(&session, "a")).await;
    online::clear_active_trade_index(state, &party_key(&session, "b")).await;
    cancelled
}

/// 提示の所有検証（原本 verifyOfferOwned）。
fn verify_offer_owned(
    profile: &Value,
    offer: &Value,
    balance: Option<i64>,
) -> Option<&'static str> {
    if let Some(items) = offer.get("items").and_then(|v| v.as_object()) {
        for (item_id, qty) in items {
            let qty = qty.as_i64().unwrap_or(0);
            if wb_profile::count_item(profile, item_id) < qty {
                return Some("not_enough_items");
            }
        }
    }
    let coins = offer.get("coins").and_then(|v| v.as_i64()).unwrap_or(0);
    if coins > 0 {
        match balance {
            None => return Some("discord_required"),
            Some(b) if b < coins => return Some("insufficient_balance"),
            _ => {}
        }
    }
    None
}

fn view_of(session: &Value, owner_key: &str) -> Value {
    wb_trade::to_trade_client_view(session, owner_key).unwrap_or(Value::Null)
}

pub async fn get_trade(state: State<Arc<AppState>>, headers: HeaderMap, uri: Uri) -> Response {
    let Some(session) = wb_session(&state, &headers) else {
        return err(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    if state.bot_api.is_none() {
        return err503("trade_unavailable");
    }
    let owner_key = wb_owner_key(&session);
    let now = now_ms();
    let requested_id = query_param(uri.query(), "id");
    let mut trade: Option<Value> = None;
    if let Some(id) = &requested_id {
        if wb_trade::trade_id_valid(id) {
            if let Some(loaded) = online::load_trade_session(&state, id).await {
                if wb_trade::side_of_trade(&loaded, &owner_key).is_some() {
                    trade = Some(expire_if_needed(&state, loaded, now).await);
                }
            }
        }
    }
    if trade.is_none() {
        if let Some(active) = online::load_active_trade_for(&state, &owner_key).await {
            let checked = expire_if_needed(&state, active, now).await;
            let status = checked.get("status").and_then(|v| v.as_str()).unwrap_or("");
            if status == "pending" || status == "open" {
                trade = Some(checked);
            }
        }
    }
    let balance = match discord_id_from_key(&owner_key) {
        Some(discord_id) if state.bot_api.is_some() => {
            online::read_user_balance(&state, &discord_id).await
        }
        _ => None,
    };
    wb_ok(json!({
        "trade": match &trade {
            Some(t) => view_of(t, &owner_key),
            None => Value::Null,
        },
        "balance": balance,
    }))
}

pub async fn post_trade(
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
        return err503("trade_unavailable");
    }
    let Some(parsed) = wb_parse_body(&body) else {
        return err400("invalid_request");
    };
    let owner_key = wb_owner_key(&session);
    let self_id = wb_shared::presence_id_for(&owner_key);
    let my_name = {
        let n = session.username.trim();
        if n.is_empty() {
            "プレイヤー".to_string()
        } else {
            n.to_string()
        }
    };
    let now = now_ms();
    let action = field_str(&parsed, "action").unwrap_or_default();

    if action == "invite" {
        return invite(&state, &parsed, &owner_key, &self_id, &my_name, now).await;
    }

    let trade_id = field_str(&parsed, "tradeId").unwrap_or_default();
    if !wb_trade::trade_id_valid(&trade_id) {
        return err400("invalid_request");
    }
    let _guard = wb_user_lock(&format!("trade:{trade_id}")).await;
    let Some(loaded) = online::load_trade_session(&state, &trade_id).await else {
        return err(StatusCode::NOT_FOUND, "trade_not_found");
    };
    if wb_trade::side_of_trade(&loaded, &owner_key).is_none() {
        return err(StatusCode::NOT_FOUND, "trade_not_found");
    }
    let current = expire_if_needed(&state, loaded, now).await;
    let status = current
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if status == "cancelled" || status == "completed" {
        if action == "cancel" || action == "decline" {
            return wb_ok(json!({ "ok": true, "trade": view_of(&current, &owner_key) }));
        }
        return err409("trade_closed");
    }

    match action.as_str() {
        "accept" => {
            if status != "pending" {
                return err409("not_pending");
            }
            if party_key(&current, "b") != owner_key {
                return err(StatusCode::FORBIDDEN, "forbidden");
            }
            if !near_each_other(&state, &current).await {
                return err409("target_not_near");
            }
            let mut next = current.clone();
            if let Some(obj) = next.as_object_mut() {
                obj.insert("status".to_string(), json!("open"));
                obj.insert("updatedAt".to_string(), json!(now));
            }
            if !online::store_trade_session(&state, &next).await {
                return err503("store_failed");
            }
            wb_ok(json!({ "ok": true, "trade": view_of(&next, &owner_key) }))
        }
        "decline" | "cancel" => {
            let mut next = current.clone();
            if let Some(obj) = next.as_object_mut() {
                obj.insert("status".to_string(), json!("cancelled"));
                obj.insert("updatedAt".to_string(), json!(now));
            }
            if !online::store_trade_session(&state, &next).await {
                return err503("store_failed");
            }
            online::clear_active_trade_index(&state, &party_key(&current, "a")).await;
            online::clear_active_trade_index(&state, &party_key(&current, "b")).await;
            wb_ok(json!({ "ok": true, "trade": view_of(&next, &owner_key) }))
        }
        "set_offer" => {
            let items = match field(&parsed, "items") {
                Value::Null => json!({}),
                other => other.clone(),
            };
            let coins = match field(&parsed, "coins") {
                Value::Null => json!(0),
                other => other.clone(),
            };
            let Some(offer) =
                wb_trade::normalize_trade_offer(&json!({ "items": items, "coins": coins }))
            else {
                return err400("invalid_offer");
            };
            let offer_coins = offer.get("coins").and_then(|v| v.as_i64()).unwrap_or(0);
            if offer_coins > 0 && discord_id_from_key(&owner_key).is_none() {
                return err409("discord_required");
            }
            let my_profile = online::load_profile(&state, &owner_key).await;
            let balance = balance_for_offer(&state, &owner_key, offer_coins).await;
            if offer_coins > 0 && balance.is_none() {
                return err503("economy_unavailable");
            }
            if let Some(code) = verify_offer_owned(&my_profile, &offer, balance) {
                return err409(code);
            }
            match wb_trade::set_trade_offer(&current, &owner_key, &offer, now) {
                Ok(updated) => {
                    if !online::store_trade_session(&state, &updated).await {
                        return err503("store_failed");
                    }
                    wb_ok(json!({ "ok": true, "trade": view_of(&updated, &owner_key) }))
                }
                Err(code) => err409(code),
            }
        }
        "ready" => {
            let ready = field(&parsed, "ready").as_bool() == Some(true);
            if ready {
                let side = wb_trade::side_of_trade(&current, &owner_key).unwrap_or("a");
                let my_offer = current
                    .get(side)
                    .and_then(|p| p.get("offer"))
                    .cloned()
                    .unwrap_or(json!({ "items": {}, "coins": 0 }));
                let my_profile = online::load_profile(&state, &owner_key).await;
                let offer_coins = my_offer.get("coins").and_then(|v| v.as_i64()).unwrap_or(0);
                let balance = balance_for_offer(&state, &owner_key, offer_coins).await;
                if offer_coins > 0 && balance.is_none() {
                    return err503("economy_unavailable");
                }
                if let Some(code) = verify_offer_owned(&my_profile, &my_offer, balance) {
                    return err409(code);
                }
            }
            match wb_trade::set_trade_ready(&current, &owner_key, ready, now) {
                Ok(updated) => {
                    if !online::store_trade_session(&state, &updated).await {
                        return err503("store_failed");
                    }
                    wb_ok(json!({ "ok": true, "trade": view_of(&updated, &owner_key) }))
                }
                Err(code) => err409(code),
            }
        }
        "confirm" => confirm(&state, &current, &owner_key, now).await,
        _ => err400("invalid_request"),
    }
}

/// 提示コインがある場合の残高（原本の myBalance 規則）。
/// Discord で経済が有効なら読み取り（失敗は None）、それ以外は Some(0)。
async fn balance_for_offer(state: &AppState, owner_key: &str, coins: i64) -> Option<i64> {
    if coins <= 0 {
        return Some(0);
    }
    match discord_id_from_key(owner_key) {
        Some(discord_id) => online::read_user_balance(state, &discord_id).await,
        None => Some(0),
    }
}

/// 両者のプレゼンスが同じ空間で TRADE_RANGE 内か。
async fn near_each_other(state: &AppState, session: &Value) -> bool {
    let space = session.get("space").and_then(|v| v.as_str()).unwrap_or("");
    let owners = online::list_presence_with_owners(state).await;
    let find = |key: &str| {
        owners
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, e)| e.clone())
    };
    let (Some(a), Some(b)) = (
        find(&party_key(session, "a")),
        find(&party_key(session, "b")),
    ) else {
        return false;
    };
    if a.get("space").and_then(|v| v.as_str()) != Some(space)
        || b.get("space").and_then(|v| v.as_str()) != Some(space)
    {
        return false;
    }
    let (ax, ay) = (
        a.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0),
        a.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0),
    );
    let (bx, by) = (
        b.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0),
        b.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0),
    );
    ((bx - ax).powi(2) + (by - ay).powi(2)).sqrt() <= wb_trade::TRADE_RANGE
}

async fn invite(
    state: &AppState,
    parsed: &Value,
    owner_key: &str,
    self_id: &str,
    my_name: &str,
    now: i64,
) -> Response {
    let target_id = field_str(parsed, "targetId").unwrap_or_default();
    if target_id.is_empty() || target_id == self_id {
        return err400("invalid_request");
    }
    let owners = online::list_presence_with_owners(state).await;
    let me = owners
        .iter()
        .find(|(k, e)| k == owner_key && e.get("id").and_then(|v| v.as_str()) == Some(self_id));
    let target = owners
        .iter()
        .find(|(_, e)| e.get("id").and_then(|v| v.as_str()) == Some(target_id.as_str()));
    let (Some((_, me_entry)), Some((target_key, target_entry))) = (me, target) else {
        return err409("target_not_near");
    };
    let me_entry = me_entry.clone();
    let target_entry = target_entry.clone();
    let target_key = target_key.clone();
    if me_entry.get("space").and_then(|v| v.as_str())
        != target_entry.get("space").and_then(|v| v.as_str())
    {
        return err409("target_not_near");
    }
    let (mx, my) = (
        me_entry.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0),
        me_entry.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0),
    );
    let (tx, ty) = (
        target_entry
            .get("x")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0),
        target_entry
            .get("y")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0),
    );
    if ((tx - mx).powi(2) + (ty - my).powi(2)).sqrt() > wb_trade::TRADE_RANGE {
        return err409("target_not_near");
    }
    if target_key == owner_key {
        return err400("invalid_request");
    }
    // ソート済みユーザーキーで二重ロック
    let (first, second) = if owner_key <= target_key.as_str() {
        (owner_key.to_string(), target_key.clone())
    } else {
        (target_key.clone(), owner_key.to_string())
    };
    let _g1 = wb_user_lock(&first).await;
    let _g2 = if second != first {
        Some(wb_user_lock(&second).await)
    } else {
        None
    };
    if let Some(my_active) = online::load_active_trade_for(state, owner_key).await {
        let checked = expire_if_needed(state, my_active, now).await;
        let s = checked.get("status").and_then(|v| v.as_str()).unwrap_or("");
        if s == "pending" || s == "open" {
            return err409("already_trading");
        }
    }
    if let Some(target_active) = online::load_active_trade_for(state, &target_key).await {
        let checked = expire_if_needed(state, target_active, now).await;
        let s = checked.get("status").and_then(|v| v.as_str()).unwrap_or("");
        if s == "pending" || s == "open" {
            return err409("target_busy");
        }
    }
    let target_name = target_entry
        .get("name")
        .and_then(|v| v.as_str())
        .filter(|n| !n.is_empty())
        .unwrap_or("プレイヤー");
    let trade = wb_trade::create_trade_session(
        &wb_trade::make_trade_id(now, None),
        me_entry.get("space").and_then(|v| v.as_str()).unwrap_or(""),
        (owner_key, self_id, my_name),
        (
            &target_key,
            target_entry
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or(""),
            target_name,
        ),
        now,
    );
    if !online::store_trade_session(state, &trade).await {
        return err503("store_failed");
    }
    let trade_id = trade.get("id").and_then(|v| v.as_str()).unwrap_or("");
    let _ = online::set_active_trade_index(state, owner_key, trade_id).await;
    let _ = online::set_active_trade_index(state, &target_key, trade_id).await;
    wb_ok(json!({ "ok": true, "trade": view_of(&trade, owner_key) }))
}

async fn confirm(state: &Arc<AppState>, current: &Value, owner_key: &str, now: i64) -> Response {
    let confirmed = match wb_trade::confirm_trade(current, owner_key, now) {
        Ok(c) => c,
        Err(code) => return err409(code),
    };
    if !(party_confirmed(&confirmed, "a") && party_confirmed(&confirmed, "b")) {
        if !online::store_trade_session(state, &confirmed).await {
            return err503("store_failed");
        }
        return wb_ok(json!({ "ok": true, "trade": view_of(&confirmed, owner_key) }));
    }
    if !near_each_other(state, &confirmed).await {
        return err409("target_not_near");
    }
    let a_key = party_key(&confirmed, "a");
    let b_key = party_key(&confirmed, "b");
    let (first, second) = if a_key <= b_key {
        (a_key.clone(), b_key.clone())
    } else {
        (b_key.clone(), a_key.clone())
    };
    let _g1 = wb_user_lock(&first).await;
    let _g2 = if second != first {
        Some(wb_user_lock(&second).await)
    } else {
        None
    };
    let prof_a = online::load_profile(state, &a_key).await;
    let prof_b = online::load_profile(state, &b_key).await;
    let offer_items = |side: &str| -> Map<String, Value> {
        confirmed
            .get(side)
            .and_then(|p| p.get("offer"))
            .and_then(|o| o.get("items"))
            .and_then(|v| v.as_object())
            .cloned()
            .unwrap_or_default()
    };
    let swapped =
        wb_trade::swap_trade_items(&prof_a, &prof_b, &offer_items("a"), &offer_items("b"));
    let (next_a_pre, next_b_pre) = match swapped {
        Ok(pair) => pair,
        Err(_) => return err409("not_enough_items"),
    };
    if let Some((from_side, amount)) = wb_trade::net_coin_transfer(&confirmed) {
        let (from_key, to_key) = if from_side == "a" {
            (a_key.clone(), b_key.clone())
        } else {
            (b_key.clone(), a_key.clone())
        };
        let (Some(from_id), Some(to_id)) =
            (discord_id_from_key(&from_key), discord_id_from_key(&to_key))
        else {
            return err409("discord_required");
        };
        if state.bot_api.is_none() {
            return err503("economy_unavailable");
        }
        let balance = online::read_user_balance(state, &from_id).await;
        let Some(balance) = balance else {
            return err503("economy_unavailable");
        };
        if balance < amount {
            return err409("insufficient_balance");
        }
        let trade_id = confirmed.get("id").and_then(|v| v.as_str()).unwrap_or("");
        let op = build_economy_op(
            &BuildOpInput {
                kind: "transfer",
                user_key: &from_key,
                discord_id: &json!(from_id),
                amount: &json!(amount),
                reason: &json!("player_trade"),
                to_discord_id: Some(&json!(to_id)),
                from_discord_id: None,
                payout: None,
                prepaid: None,
            },
            &format!("trade-{trade_id}"),
            now,
        );
        let Some(op) = op else {
            return err409("economy_failed");
        };
        let final_op = match online::submit_economy_op(state, &op).await {
            online::SubmitResult::Unavailable => return err503("economy_unavailable"),
            online::SubmitResult::Pending(_) => {
                online::wait_for_op_done(
                    state,
                    &from_key,
                    &format!("trade-{trade_id}"),
                    Some(3_000),
                )
                .await
            }
            online::SubmitResult::Done(done) => Some(done),
            online::SubmitResult::Failed(failed) => Some(failed),
        };
        let Some(final_op) = final_op else {
            return err503("economy_pending");
        };
        match final_op.get("status").and_then(|v| v.as_str()) {
            Some("pending") => return err503("economy_pending"),
            Some("failed") => {
                let code = op_error(&final_op).unwrap_or_else(|| "economy_failed".to_string());
                return err409(&code);
            }
            _ => {}
        }
    }
    let next_a = wb_profile::bump_profile_stat(&next_a_pre, "trades", 1);
    let next_b = wb_profile::bump_profile_stat(&next_b_pre, "trades", 1);
    if !online::store_profile(state, &a_key, &next_a).await {
        return err500("store_failed");
    }
    if !online::store_profile(state, &b_key, &next_b).await {
        let _ = online::store_profile(state, &a_key, &prof_a).await;
        return err500("store_failed");
    }
    let mut completed = confirmed.clone();
    if let Some(obj) = completed.as_object_mut() {
        obj.insert("status".to_string(), json!("completed"));
        obj.insert("updatedAt".to_string(), json!(now));
    }
    let _ = online::store_trade_session(state, &completed).await;
    online::clear_active_trade_index(state, &a_key).await;
    online::clear_active_trade_index(state, &b_key).await;
    // 実績速報（ベストエフォート）
    let name_of = |side: &str| {
        confirmed
            .get(side)
            .and_then(|p| p.get("name"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string()
    };
    online::dispatch_progress_effects(
        state.clone(),
        a_key.clone(),
        name_of("a"),
        prof_a.clone(),
        next_a.clone(),
        None,
        0,
        now,
    );
    online::dispatch_progress_effects(
        state.clone(),
        b_key.clone(),
        name_of("b"),
        prof_b,
        next_b.clone(),
        None,
        0,
        now,
    );
    let my_profile = if owner_key == a_key { next_a } else { next_b };
    wb_ok(json!({
        "ok": true,
        "trade": view_of(&completed, owner_key),
        "profile": my_profile,
    }))
}
