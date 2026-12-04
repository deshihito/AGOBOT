//! 原本: app/api/worldbox/board/route.ts

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::{Mutex as StdMutex, OnceLock};

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::Response;
use serde_json::json;

use crate::api::worldbox::{
    wb_ok, wb_owner_key, wb_parse_body, wb_same_origin, wb_session, wb_user_lock,
};
use crate::weblib::worldbox::g3::board as wb_board;
use crate::weblib::worldbox::g3::util::now_ms;
use crate::AppState;

use super::online;
use super::utilx::{err, err400, err500, err503, field};

const BOARD_MIN_INTERVAL_MS: i64 = 1_500;

/// 連投制限の最終投稿時刻（プロセス内メモリ。原本のモジュール内 Map）。
fn last_post_map() -> &'static StdMutex<HashMap<String, i64>> {
    static MAP: OnceLock<StdMutex<HashMap<String, i64>>> = OnceLock::new();
    MAP.get_or_init(|| StdMutex::new(HashMap::new()))
}

pub async fn get_board(state: State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if state.bot_api.is_none() {
        return err503("board_unavailable");
    }
    let session = wb_session(&state, &headers);
    let posts = online::load_board_posts(&state).await;
    wb_ok(json!({ "posts": posts, "loggedIn": session.is_some() }))
}

pub async fn post_board(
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
        return err503("board_unavailable");
    }
    let Some(parsed) = wb_parse_body(&body) else {
        return err400("invalid_request");
    };
    let Some(text) = wb_board::sanitize_board_text(field(&parsed, "text")) else {
        return err400("invalid_text");
    };
    let owner_key = wb_owner_key(&session);
    let now = now_ms();
    {
        let map = last_post_map().lock().unwrap();
        let last = map.get(&owner_key).copied().unwrap_or(0);
        if now - last < BOARD_MIN_INTERVAL_MS {
            return err(StatusCode::TOO_MANY_REQUESTS, "too_fast");
        }
    }
    // 場所制約: 投稿は掲示板の前でのみ
    if online::load_my_lobby_station(&state, &owner_key)
        .await
        .as_deref()
        != Some("board")
    {
        return err(StatusCode::CONFLICT, "not_at_board");
    }
    let name = {
        let n = session.username.trim();
        if n.is_empty() {
            "プレイヤー".to_string()
        } else {
            n.to_string()
        }
    };
    let _guard = wb_user_lock("worldbox:board").await;
    let posts = online::load_board_posts(&state).await;
    let next =
        wb_board::append_board_post(&posts, json!({ "name": name, "text": text, "at": now }));
    if !online::store_board_posts(&state, &next).await {
        return err500("board_failed");
    }
    last_post_map().lock().unwrap().insert(owner_key, now);
    wb_ok(json!({ "ok": true, "posts": next }))
}
