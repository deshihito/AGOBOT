//! 原本: app/api/worldbox/exchange/route.ts
//! 注意: このルートだけ Cache-Control は "no-store"（max-age なし）。

use std::sync::Arc;

use axum::extract::State;
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::Response;
use serde_json::json;

use crate::api::worldbox::{wb_error, wb_session};
use crate::auth::session::AuthProvider;
use crate::weblib::worldbox::g3::market as wb_market;
use crate::AppState;

use super::online;

fn no_store_only(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

fn ok_json(value: serde_json::Value) -> Response {
    no_store_only(crate::api::worldbox::wb_json(StatusCode::OK, value))
}

pub async fn get_exchange(state: State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(session) = wb_session(&state, &headers) else {
        return no_store_only(wb_error(StatusCode::UNAUTHORIZED, "unauthorized"));
    };
    let Some(snapshot) = online::load_market_snapshot(&state).await else {
        return ok_json(json!({ "available": false }));
    };
    let history = snapshot.get("history").cloned().unwrap_or(json!([]));
    let rate = snapshot.get("rate").cloned().unwrap_or(json!(0));
    let prev_rate = {
        let arr = history.as_array();
        match arr {
            Some(a) if a.len() >= 2 => a[a.len() - 2].get("rate").cloned().unwrap_or(rate.clone()),
            _ => rate.clone(),
        }
    };
    let balance = if session.provider == AuthProvider::Discord {
        wb_market::market_balance_of(&snapshot, &session.id)
    } else {
        0.0
    };
    ok_json(json!({
        "available": true,
        "rate": rate,
        "prevRate": prev_rate,
        "history": history,
        "halted": snapshot.get("halted").cloned().unwrap_or(json!(false)),
        "haltReason": snapshot.get("haltReason").cloned().unwrap_or(json!("")),
        "tradeCapAga": snapshot.get("tradeCapAga").cloned().unwrap_or(json!(0)),
        "balance": balance,
        "updatedAt": snapshot.get("updatedAt").cloned().unwrap_or(json!("")),
    }))
}
