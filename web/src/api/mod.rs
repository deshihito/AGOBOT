//! /api ルーティング骨格。
//!
//! 原本: deshihito/BOT web/app/api/ 配下の route.ts 群（91本）。
//! 実装済み: health、build-status、auth/*（Discord OAuth 開始/コールバック・
//! me・logout）、bgcut/result、dashboard/guilds/{guildId}、dashboard/ads 系
//! （ads 一覧/申請/編集、admin/ads 審査）。残りは各グループの移植バッチが
//! この Router へ足していく。未移植パスは JSON の 404 を返す（原本 Next の
//! 404 HTML とは意図的に変えている: API の受け口のため）。

pub mod ads_routes;
pub mod auth_routes;
pub mod bgcut_result;
pub mod build_status;
pub mod dashboard_routes;
pub mod request;
pub mod respond;
#[cfg(test)]
pub mod test_support;

use std::sync::Arc;

use axum::extract::State;
use axum::response::Response;
use axum::routing::{get, patch, post};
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
        .route(
            "/auth/discord/authorize",
            get(auth_routes::discord_authorize),
        )
        .route("/auth/discord/callback", get(auth_routes::discord_callback))
        .route("/auth/me", get(auth_routes::auth_me))
        .route("/auth/logout", post(auth_routes::auth_logout))
        .route("/bgcut/result", post(bgcut_result::post_bgcut_result))
        .route(
            "/dashboard/guilds/{guildId}",
            get(dashboard_routes::get_guild_settings).put(dashboard_routes::put_guild_settings),
        )
        .route(
            "/dashboard/ads",
            get(ads_routes::get_ads).post(ads_routes::post_ads),
        )
        .route("/dashboard/ads/{id}", patch(ads_routes::patch_ad))
        .route("/dashboard/admin/ads", get(ads_routes::get_admin_ads))
        .route("/dashboard/admin/ads/{id}", post(ads_routes::post_admin_ad))
        .fallback(|| async { respond::api_not_found() })
}
