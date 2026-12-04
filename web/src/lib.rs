//! agobot-web — AGO BOT Web サーバーの Rust（Axum）移植の土台。
//!
//! 原本: deshihito/BOT web/（Next.js）。移植台帳はリポ直下の PORTING-WEB.md。
//! このクレートの担当範囲:
//! - 静的資産（原本 web/public 相当）の配信
//! - /api の受け口と JSON レスポンス共通部（api::respond）
//! - 実装済み API: /api/health、/api/build-status、/api/auth/*（Discord OAuth
//!   開始/コールバック・me・logout）、/api/bgcut/result
//! - db: BOT 自前 API（/v1/query・/v1/rpc）クライアント（原本 lib/bot-api.ts）
//! - auth: セッション Cookie（原本 lib/auth.ts）とサーバー側セッション
//!   レコード（原本 lib/dashboard.ts）
//! - weblib: 原本 web/lib/ の純粋ロジック移植（site / games-catalog /
//!   hoyo-random / catalog / bgcut / dashboard-core の整数境界）
//! - pages: ページ本体のサーバー描画（トップ・ゲーム・ダッシュボード・
//!   ランキング・ステータス・規約類など主要ページ）
//!
//! クライアント WASM は後続バッチで足す。

pub mod api;
pub mod auth;
pub mod config;
pub mod dashboard;
pub mod db;
pub mod pages;
pub mod rooms;
pub mod weblib;

use std::sync::Arc;

use axum::http::{header, StatusCode};
use axum::response::{Html, IntoResponse};
use axum::Router;
use tower::service_fn;
use tower_http::services::ServeDir;

use config::Config;
use db::bot_api::BotApiClient;

/// サーバー全体の共有状態。
pub struct AppState {
    pub config: Config,
    /// BOT 自前 API クライアント（env 未設定なら None）。
    pub bot_api: Option<BotApiClient>,
    /// ダッシュボード文脈サービス（ギルド一覧キャッシュを持つ）。
    pub dashboard: dashboard::DashboardService,
    /// ルーム系 API（balku / online）のストア。
    pub rooms: Arc<rooms::RoomStores>,
}

const NOT_FOUND_HTML: &str = "<!doctype html><html lang=\"ja\"><head><meta charset=\"utf-8\">\
<title>404 | AGO BOT</title></head><body><h1>404</h1>\
<p>ページが見つかりません。</p></body></html>";

/// テストからも起動できるよう、Router の構築を main から分離する。
pub fn app(config: Config) -> Router {
    let bot_api = BotApiClient::from_config(&config);
    let rooms = Arc::new(rooms::RoomStores::new(bot_api.clone()));
    let state = Arc::new(AppState {
        config,
        bot_api,
        dashboard: dashboard::DashboardService::default(),
        rooms,
    });
    let static_dir = state.config.static_dir.clone();
    Router::new()
        .merge(pages::pages_router())
        .nest("/api", api::api_router())
        .fallback_service(
            ServeDir::new(static_dir).not_found_service(service_fn(|_req| async {
                Ok::<_, std::convert::Infallible>(
                    (
                        StatusCode::NOT_FOUND,
                        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
                        Html(NOT_FOUND_HTML),
                    )
                        .into_response(),
                )
            })),
        )
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use serde_json::{json, Value};
    use tower::ServiceExt;

    fn test_config(static_dir: std::path::PathBuf) -> Config {
        Config {
            build_status_path: static_dir.join("no-such-status.json"),
            static_dir,
            ..Config::default()
        }
    }

    async fn body_json(response: axum::response::Response) -> Value {
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        serde_json::from_slice(&body).unwrap()
    }

    #[tokio::test]
    async fn health_returns_ok_json() {
        let app = app(test_config(std::env::temp_dir()));
        let response = app
            .oneshot(Request::get("/api/health").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(body_json(response).await, json!({ "status": "ok" }));
    }

    #[tokio::test]
    async fn build_status_is_null_without_file() {
        let app = app(test_config(std::env::temp_dir()));
        let response = app
            .oneshot(
                Request::get("/api/build-status")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get(header::CACHE_CONTROL).unwrap(),
            "no-store"
        );
        assert_eq!(body_json(response).await, json!({ "status": null }));
    }

    #[tokio::test]
    async fn unknown_api_path_is_json_404() {
        let app = app(test_config(std::env::temp_dir()));
        let response = app
            .oneshot(
                Request::get("/api/worldbox/state")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert_eq!(body_json(response).await, json!({ "error": "not_found" }));
    }

    #[tokio::test]
    async fn serves_static_files_and_html_404() {
        let dir = std::env::temp_dir().join(format!("agobot-web-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("hello.txt"), "hello agobot").unwrap();
        std::fs::write(dir.join("index.html"), "<h1>home</h1>").unwrap();

        let app = app(test_config(dir.clone()));

        let response = app
            .clone()
            .oneshot(Request::get("/hello.txt").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        assert_eq!(&body[..], b"hello agobot");

        let response = app
            .clone()
            .oneshot(Request::get("/").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);

        let response = app
            .oneshot(Request::get("/no-such-page").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        let content_type = response
            .headers()
            .get(header::CONTENT_TYPE)
            .unwrap()
            .clone();
        assert!(content_type.to_str().unwrap().starts_with("text/html"));

        std::fs::remove_dir_all(&dir).ok();
    }
}
