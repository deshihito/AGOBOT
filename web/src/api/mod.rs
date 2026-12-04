//! /api ルーティング骨格。
//!
//! 原本: deshihito/BOT web/app/api/ 配下の route.ts 群（91本）。
//! 実装済み: health、build-status、auth/*（Discord/Google OAuth 開始/
//! コールバック・me・logout）、bgcut/result、dashboard 系、balku/online
//! ルーム系、worldbox 系、lll 系（10本）、activity/games-auth、coder/run、
//! one-prompter（本体＋key）、viewslopper。これで原本の全91ルートが揃った。
//! 未知パスは JSON の 404 を返す（原本 Next の 404 HTML とは意図的に
//! 変えている: API の受け口のため）。

pub mod ads_routes;
pub mod auth_routes;
pub mod balku_routes;
pub mod bgcut_result;
pub mod build_status;
pub mod coder_routes;
pub mod dashboard_routes;
pub mod games_auth_routes;
pub mod google_auth_routes;
pub mod lll_routes;
pub mod one_prompter_routes;
pub mod online_routes;
pub mod request;
pub mod respond;
pub mod room_http;
#[cfg(test)]
pub mod test_support;
pub mod viewslopper_routes;
pub mod worldbox;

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
        .route(
            "/auth/google/authorize",
            get(google_auth_routes::google_authorize),
        )
        .route(
            "/auth/google/callback",
            get(google_auth_routes::google_callback),
        )
        .route("/auth/me", get(auth_routes::auth_me))
        .route("/auth/logout", post(auth_routes::auth_logout))
        .route("/activity/games-auth", post(games_auth_routes::games_auth))
        .route("/coder/run", post(coder_routes::coder_run))
        .route(
            "/one-prompter",
            post(one_prompter_routes::post_one_prompter),
        )
        .route(
            "/one-prompter/key",
            get(one_prompter_routes::get_one_prompter_key)
                .post(one_prompter_routes::post_one_prompter_key)
                .delete(one_prompter_routes::delete_one_prompter_key),
        )
        .route("/viewslopper", post(viewslopper_routes::post_viewslopper))
        .route("/lll/session", post(lll_routes::post_session))
        .route("/lll/profile", get(lll_routes::get_profile))
        .route("/lll/team", post(lll_routes::post_team))
        .route("/lll/grow", post(lll_routes::post_grow))
        .route("/lll/mission", post(lll_routes::post_mission))
        .route("/lll/appraise", post(lll_routes::post_appraise))
        .route("/lll/pvp", post(lll_routes::post_pvp))
        .route("/lll/battle/start", post(lll_routes::post_battle_start))
        .route("/lll/battle/action", post(lll_routes::post_battle_action))
        .route("/lll/battle/{id}", get(lll_routes::get_battle))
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
        .route("/balku/rooms", post(balku_routes::create_room))
        .route("/balku/rooms/join", post(balku_routes::join_room))
        .route("/balku/rooms/public", get(balku_routes::public_rooms))
        .route("/balku/rooms/{code}", get(balku_routes::get_room))
        .route("/balku/rooms/{code}/events", get(balku_routes::events))
        .route("/balku/rooms/{code}/start", post(balku_routes::start_game))
        .route(
            "/balku/rooms/{code}/restart",
            post(balku_routes::restart_game),
        )
        .route("/balku/rooms/{code}/leave", post(balku_routes::leave_room))
        .route("/balku/rooms/{code}/move", post(balku_routes::apply_move))
        .route("/balku/rooms/{code}/chat", post(balku_routes::post_chat))
        .route("/balku/rooms/{code}/cpu", post(balku_routes::set_cpu))
        .route("/online/{game}/rooms", post(online_routes::create_room))
        .route("/online/{game}/rooms/join", post(online_routes::join_room))
        .route(
            "/online/{game}/rooms/public",
            get(online_routes::public_rooms),
        )
        .route("/online/{game}/rooms/{code}", get(online_routes::get_room))
        .route(
            "/online/{game}/rooms/{code}/events",
            get(online_routes::events),
        )
        .route(
            "/online/{game}/rooms/{code}/start",
            post(online_routes::start_game),
        )
        .route(
            "/online/{game}/rooms/{code}/restart",
            post(online_routes::restart_game),
        )
        .route(
            "/online/{game}/rooms/{code}/leave",
            post(online_routes::leave_room),
        )
        .route(
            "/online/{game}/rooms/{code}/move",
            post(online_routes::apply_move),
        )
        .route(
            "/online/{game}/rooms/{code}/chat",
            post(online_routes::post_chat),
        )
        .route(
            "/online/{game}/rooms/{code}/cpu",
            post(online_routes::set_cpu),
        )
        .nest("/worldbox", worldbox::worldbox_router())
        .fallback(|| async { respond::api_not_found() })
}
