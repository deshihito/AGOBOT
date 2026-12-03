//! /api ルーティング骨格。
//!
//! 原本: deshihito/BOT web/app/api/ 配下の route.ts 群（91本）。
//! ここでは土台として health と build-status のみ実装し、残りは各グループの
//! 移植バッチがこの Router へ足していく。未移植パスは JSON の 404 を返す
//! （原本 Next の 404 HTML とは意図的に変えている: API の受け口のため）。

pub mod build_status;
pub mod respond;

use std::sync::Arc;

use axum::extract::State;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use serde_json::json;

use crate::AppState;

async fn health() -> Response {
    respond::ok_json(json!({ "status": "ok" }))
}

/// 原本 web/app/api/build-status/route.ts と同じ形: `{ status }` ＋ no-store。
async fn build_status(State(state): State<Arc<AppState>>) -> Response {
    let status = build_status::load_build_status(&state.config.build_status_path);
    respond::ok_json(json!({ "status": status }))
}

pub fn api_router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/health", get(health))
        .route("/build-status", get(build_status))
        .fallback(|| async { respond::api_not_found() })
}
