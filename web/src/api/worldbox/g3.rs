//! WORLD BOX API グループ g3: economy / exchange / trade / stalls /
//! guild-shop / profile / fishing / board / requests の9ルート。
//!
//! 原本: web/app/api/worldbox/{economy,exchange,trade,stalls,guild-shop,
//! profile,fishing,board,requests}/route.ts。
//! KV/テーブルアクセス（原本 lib/worldbox/*-online.ts 相当）は online.rs、
//! 純粋ロジックは weblib/worldbox/g3/ に置く。他グループ担当の共有 lib
//! （presence / save / nations / nation-settings / chat / metrics /
//! ground-items / tiles / station）は、原本の名前空間・キー・値形式だけを
//! online.rs から直接読み書きする（重複移植しない）。

use std::sync::Arc;

use axum::routing::get;
use axum::Router;

use crate::AppState;

mod board_route;
mod economy_route;
mod exchange_route;
mod fishing_route;
mod guild_shop_route;
/// 他グループ（g2/g4）が経済ブリッジ・プレゼンス等の共通ヘルパーを
/// 再利用するため公開する（原本 *-online.ts の共有に相当）。
pub mod online;
mod profile_route;
mod requests_route;
mod stalls_route;
mod trade_route;
mod utilx;

pub fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/economy",
            get(economy_route::get_economy).post(economy_route::post_economy),
        )
        .route("/exchange", get(exchange_route::get_exchange))
        .route(
            "/trade",
            get(trade_route::get_trade).post(trade_route::post_trade),
        )
        .route(
            "/stalls",
            get(stalls_route::get_stalls).post(stalls_route::post_stalls),
        )
        .route(
            "/guild-shop",
            get(guild_shop_route::get_guild_shop).post(guild_shop_route::post_guild_shop),
        )
        .route(
            "/profile",
            get(profile_route::get_profile).post(profile_route::post_profile),
        )
        .route(
            "/fishing",
            get(fishing_route::get_fishing).post(fishing_route::post_fishing),
        )
        .route(
            "/board",
            get(board_route::get_board).post(board_route::post_board),
        )
        .route(
            "/requests",
            get(requests_route::get_requests).post(requests_route::post_requests),
        )
}

#[cfg(test)]
mod tests {
    use crate::api::test_support::*;
    use axum::http::{Method, StatusCode};
    use serde_json::{json, Value};

    const WB: &str = "/api/worldbox";
    const OWNER_KEY: &str = "discord:424242424242424242";

    #[tokio::test]
    async fn economy_requires_login_and_discord() {
        let (app, _state, cookie) = logged_in_app(None).await;
        // 未ログインは 401
        let (status, value) = call(
            app.clone(),
            Method::GET,
            &format!("{WB}/economy"),
            None,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(value["error"], json!("unauthorized"));
        // ログイン済み: users テーブルはモックで空 → 残高 0、ops は空
        let (status, value) = call(
            app,
            Method::GET,
            &format!("{WB}/economy"),
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value["balance"], json!(0));
        assert_eq!(value["ops"], json!([]));
    }

    #[tokio::test]
    async fn economy_transfer_validates_recipient() {
        let (app, _state, cookie) = logged_in_app(None).await;
        // 受け手の形が壊れている
        let (status, value) = call(
            app.clone(),
            Method::POST,
            &format!("{WB}/economy"),
            Some(&cookie),
            Some(json!({ "action": "transfer", "toDiscordId": "abc", "amount": 100 })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(value["error"], json!("invalid_recipient"));
        // 自分宛て
        let (status, value) = call(
            app.clone(),
            Method::POST,
            &format!("{WB}/economy"),
            Some(&cookie),
            Some(json!({ "action": "transfer", "toDiscordId": USER_ID, "amount": 100 })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(value["error"], json!("self_transfer"));
        // 金額が壊れている
        let (status, value) = call(
            app,
            Method::POST,
            &format!("{WB}/economy"),
            Some(&cookie),
            Some(json!({ "action": "transfer", "toDiscordId": OWNER_ID, "amount": 0 })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(value["error"], json!("invalid_amount"));
    }

    #[tokio::test]
    async fn economy_transfer_requires_bank() {
        let (app, _state, cookie) = logged_in_app(None).await;
        // 銀行の前にいない（プレゼンスもセーブも無い）→ 409 not_at_bank
        let (status, value) = call(
            app,
            Method::POST,
            &format!("{WB}/economy"),
            Some(&cookie),
            Some(json!({ "action": "transfer", "toDiscordId": OWNER_ID, "amount": 100 })),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(value["error"], json!("not_at_bank"));
    }

    #[tokio::test]
    async fn exchange_without_snapshot_is_unavailable() {
        let (app, _state, cookie) = logged_in_app(None).await;
        let (status, value) = call(
            app.clone(),
            Method::GET,
            &format!("{WB}/exchange"),
            None,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(value["error"], json!("unauthorized"));
        let (status, value) = call(
            app,
            Method::GET,
            &format!("{WB}/exchange"),
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value["available"], json!(false));
    }

    #[tokio::test]
    async fn exchange_with_snapshot_returns_rate() {
        let (app, state, cookie) = logged_in_app(None).await;
        state.kv_put(
            "worldbox_market",
            "snapshot",
            json!({
                "rate": 12.5,
                "history": [{ "t": "a", "rate": 10.0 }, { "t": "b", "rate": 12.5 }],
                "halted": false,
                "haltReason": "",
                "tradeCapAga": 1000,
                "balances": { USER_ID: 3.25 },
                "updatedAt": "2026-01-01T00:00:00.000Z",
            }),
        );
        let (status, value) = call(
            app,
            Method::GET,
            &format!("{WB}/exchange"),
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value["available"], json!(true));
        assert_eq!(value["rate"], json!(12.5));
        assert_eq!(value["prevRate"], json!(10));
        assert_eq!(value["balance"], json!(3.25));
    }

    #[tokio::test]
    async fn profile_get_creates_default_with_spawn_protection() {
        let (app, state, cookie) = logged_in_app(None).await;
        let (status, value) = call(
            app.clone(),
            Method::GET,
            &format!("{WB}/profile"),
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value["loggedIn"], json!(true));
        assert!(
            value["profile"]["spawnProtectedUntil"]
                .as_i64()
                .unwrap_or(0)
                > 0
        );
        // KV に保存されている
        assert!(state.kv_get("worldbox_profiles", OWNER_KEY).is_some());
    }

    #[tokio::test]
    async fn profile_work_is_disabled() {
        let (app, _state, cookie) = logged_in_app(None).await;
        let (status, value) = call(
            app,
            Method::POST,
            &format!("{WB}/profile"),
            Some(&cookie),
            Some(json!({ "action": "work" })),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(value["error"], json!("work_disabled"));
    }

    #[tokio::test]
    async fn profile_unknown_action_is_400() {
        let (app, _state, cookie) = logged_in_app(None).await;
        let (status, value) = call(
            app,
            Method::POST,
            &format!("{WB}/profile"),
            Some(&cookie),
            Some(json!({ "action": "nope" })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(value["error"], json!("invalid_action"));
    }

    #[tokio::test]
    async fn board_get_and_post_flow() {
        let (app, _state, cookie) = logged_in_app(None).await;
        // 未ログインでも読める
        let (status, value) =
            call(app.clone(), Method::GET, &format!("{WB}/board"), None, None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value["loggedIn"], json!(false));
        assert_eq!(value["posts"], json!([]));
        // 投稿は掲示板の前でないと 409（本文検証の後）
        let (status, value) = call(
            app.clone(),
            Method::POST,
            &format!("{WB}/board"),
            Some(&cookie),
            Some(json!({ "text": "こんにちは" })),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(value["error"], json!("not_at_board"));
        // 空本文は 400
        let (status, value) = call(
            app,
            Method::POST,
            &format!("{WB}/board"),
            Some(&cookie),
            Some(json!({ "text": "   " })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(value["error"], json!("invalid_text"));
    }

    #[tokio::test]
    async fn board_post_at_board_station() {
        let (app, state, cookie) = logged_in_app(None).await;
        // 掲示板ステーションに隣接するプレゼンスを置く（lobby の board 配置を使う）
        seed_presence_at_station(&state, "board");
        let (status, value) = call(
            app.clone(),
            Method::POST,
            &format!("{WB}/board"),
            Some(&cookie),
            Some(json!({ "text": "テスト投稿" })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value["posts"][0]["text"], json!("テスト投稿"));
        assert_eq!(value["posts"][0]["name"], json!("tester"));
        // 連投は 429
        let (status, value) = call(
            app,
            Method::POST,
            &format!("{WB}/board"),
            Some(&cookie),
            Some(json!({ "text": "連投" })),
        )
        .await;
        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(value["error"], json!("too_fast"));
    }

    /// 指定ステーションの正面タイルにプレゼンスを置く（data.rs の配置から探す）。
    fn seed_presence_at_station(state: &MockState, station: &str) {
        let stations: Value =
            serde_json::from_str(crate::weblib::worldbox::g3::data::STATIONS_JSON).unwrap();
        let lobby = stations["lobby"].as_array().unwrap();
        let obj = lobby
            .iter()
            .find(|o| o["station"] == json!(station))
            .expect("station exists");
        let (ox, oy) = (obj["x"].as_i64().unwrap(), obj["y"].as_i64().unwrap());
        let now = crate::db::bot_api::unix_ms_now();
        state.kv_put(
            "worldbox_presence",
            OWNER_KEY,
            Value::String(
                json!({
                    "space": "lobby", "x": ox, "y": oy - 1, "name": "tester", "ts": now,
                })
                .to_string(),
            ),
        );
    }

    #[tokio::test]
    async fn requests_get_without_nation() {
        let (app, _state, cookie) = logged_in_app(None).await;
        let (status, value) = call(
            app,
            Method::GET,
            &format!("{WB}/requests"),
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value["loggedIn"], json!(true));
        assert_eq!(value["me"], Value::Null);
        assert_eq!(value["requests"], json!([]));
    }

    #[tokio::test]
    async fn trade_get_empty() {
        let (app, _state, cookie) = logged_in_app(None).await;
        let (status, value) = call(
            app,
            Method::GET,
            &format!("{WB}/trade"),
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value["trade"], Value::Null);
        // users テーブルはモックで空 → 残高 0
        assert_eq!(value["balance"], json!(0));
    }

    #[tokio::test]
    async fn stalls_get_requires_coords() {
        let (app, _state, cookie) = logged_in_app(None).await;
        let (status, value) = call(
            app.clone(),
            Method::GET,
            &format!("{WB}/stalls"),
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(value["error"], json!("invalid_request"));
        let (status, value) = call(
            app,
            Method::GET,
            &format!("{WB}/stalls?x=3&y=4"),
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value["stall"], Value::Null);
    }

    #[tokio::test]
    async fn guild_shop_get_empty() {
        let (app, _state, cookie) = logged_in_app(None).await;
        let (status, value) = call(
            app,
            Method::GET,
            &format!("{WB}/guild-shop"),
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value["plotFee"], json!(500));
        assert_eq!(value["myGuildId"], Value::Null);
        assert_eq!(value["plots"].as_array().unwrap().len(), 6);
    }

    #[tokio::test]
    async fn fishing_get_validates_rect() {
        let (app, _state, cookie) = logged_in_app(None).await;
        let (status, value) = call(
            app.clone(),
            Method::GET,
            &format!("{WB}/fishing"),
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(value["error"], json!("invalid_rect"));
        let (status, value) = call(
            app,
            Method::GET,
            &format!("{WB}/fishing?x0=0&y0=0&x1=10&y1=10"),
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value["caught"], json!({}));
    }

    #[tokio::test]
    async fn fishing_post_no_spot() {
        let (app, _state, cookie) = logged_in_app(None).await;
        // (0,0) に魚影が無ければ 404。ある場合は座標依存で変わるため、
        // 魚影の無い座標を決定的に探して使う。
        let spot = (0..500i64)
            .find(|x| !crate::weblib::worldbox::g3::fishing::fishing_spot_at(20251115, *x, 0))
            .unwrap();
        let (status, value) = call(
            app,
            Method::POST,
            &format!("{WB}/fishing"),
            Some(&cookie),
            Some(json!({ "x": spot, "y": 0 })),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(value["error"], json!("no_spot"));
    }
}
