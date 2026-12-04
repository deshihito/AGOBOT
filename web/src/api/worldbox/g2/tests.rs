//! g2 ルートの統合テスト（test_support のモック Bot API を使用）。

use crate::api::test_support::*;
use axum::http::{Method, StatusCode};
use serde_json::{json, Value};

const WB: &str = "/api/worldbox";
const OWNER_KEY: &str = "discord:424242424242424242";

fn seed_save(state: &MockState, space: &str, x: f64, y: f64) {
    state.kv_put(
        "worldbox_save",
        OWNER_KEY,
        Value::String(
            json!({
                "version": 6,
                "space": space,
                "x": x,
                "y": y,
                "worldReturn": null,
            })
            .to_string(),
        ),
    );
}

#[tokio::test]
async fn tiles_get_is_public_objects_require_login() {
    let (app, _state, _cookie) = logged_in_app(None).await;
    // tiles GET は未ログインでも 200（loggedIn=false）
    let (status, value) = call(
        app.clone(),
        Method::GET,
        &format!("{WB}/tiles?x0=0&y0=0"),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(value["loggedIn"], json!(false));
    assert_eq!(value["overrides"], json!({}));
    // objects GET は 401
    let (status, value) = call(
        app,
        Method::GET,
        &format!("{WB}/objects?x0=0&y0=0&x1=1&y1=1"),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(value["error"], json!("unauthorized"));
}

#[tokio::test]
async fn tiles_get_returns_seeded_override() {
    let (app, state, cookie) = logged_in_app(None).await;
    state.kv_put(
        "worldbox_tiles",
        "3,4",
        Value::String(json!({ "ownerId": "p1" }).to_string()),
    );
    let (status, value) = call(
        app,
        Method::GET,
        &format!("{WB}/tiles?x0=0&y0=0&x1=10&y1=10"),
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(value["loggedIn"], json!(true));
    assert!(value["overrides"].get("3,4").is_some());
}

#[tokio::test]
async fn ground_items_get_and_validation() {
    let (app, _state, cookie) = logged_in_app(None).await;
    let (status, _) = call(
        app.clone(),
        Method::GET,
        &format!("{WB}/ground-items?space=world"),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, value) = call(
        app.clone(),
        Method::GET,
        &format!("{WB}/ground-items?space=world"),
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(value["space"], json!("world"));
    assert_eq!(value["items"], json!([]));
    // 不正な space は 400
    let (status, value) = call(
        app,
        Method::POST,
        &format!("{WB}/ground-items"),
        Some(&cookie),
        Some(json!({ "action": "pickup", "space": "BAD SPACE", "id": "x" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(value["error"], json!("invalid_request"));
}

#[tokio::test]
async fn warp_and_rails_without_context() {
    let (app, _state, cookie) = logged_in_app(None).await;
    // 国家なし → porter なし
    let (status, value) = call(
        app.clone(),
        Method::GET,
        &format!("{WB}/warp"),
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(value["porter"], Value::Null);
    assert_eq!(value["guildId"], Value::Null);
    // 位置なし → onRail=false
    let (status, value) = call(
        app,
        Method::GET,
        &format!("{WB}/rails"),
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(value["onRail"], json!(false));
    assert_eq!(value["stops"], json!([]));
}

#[tokio::test]
async fn machines_coord_and_position_errors() {
    let (app, _state, cookie) = logged_in_app(None).await;
    let (status, value) = call(
        app.clone(),
        Method::GET,
        &format!("{WB}/machines"),
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(value["error"], json!("invalid_coord"));
    let (status, value) = call(
        app,
        Method::GET,
        &format!("{WB}/machines?x=0&y=0"),
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(value["error"], json!("position_unknown"));
}

#[tokio::test]
async fn containers_require_position() {
    let (app, _state, cookie) = logged_in_app(None).await;
    let (status, value) = call(
        app,
        Method::GET,
        &format!("{WB}/containers?x=0&y=0"),
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(value["error"], json!("position_unknown"));
}

#[tokio::test]
async fn instances_get_cave_and_invalid_space() {
    let (app, _state, cookie) = logged_in_app(None).await;
    let (status, value) = call(
        app.clone(),
        Method::GET,
        &format!("{WB}/instances?space=nope"),
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(value["error"], json!("invalid_space"));
    let (status, value) = call(
        app,
        Method::GET,
        &format!("{WB}/instances?space=cave:0,0:0"),
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(value["veins"], json!({}));
    assert_eq!(value["chest"], json!(0));
}

#[tokio::test]
async fn plaza_station_errors() {
    let (app, _state, cookie) = logged_in_app(None).await;
    let (status, value) = call(
        app.clone(),
        Method::POST,
        &format!("{WB}/plaza"),
        Some(&cookie),
        Some(json!({ "action": "rest" })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(value["error"], json!("not_at_rest"));
    let (status, value) = call(
        app,
        Method::POST,
        &format!("{WB}/plaza"),
        Some(&cookie),
        Some(json!({ "action": "bogus" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(value["error"], json!("bad_action"));
}

#[tokio::test]
async fn tiles_post_without_position_conflict() {
    let (app, _state, cookie) = logged_in_app(None).await;
    // 座標つきアクションだが位置が無い → 409 position_unknown
    let (status, value) = call(
        app,
        Method::POST,
        &format!("{WB}/tiles"),
        Some(&cookie),
        Some(json!({ "action": "till", "x": 5, "y": 5 })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(value["error"], json!("position_unknown"));
}

#[tokio::test]
async fn ground_items_pickup_flow() {
    let (app, state, cookie) = logged_in_app(None).await;
    seed_save(&state, "world", 10.5, 10.5);
    let now = crate::db::bot_api::unix_ms_now();
    state.kv_put(
        "worldbox_ground_items",
        "world",
        json!({
            "items": [{
                "id": "drop1",
                "itemId": "wood",
                "count": 3,
                "x": 10,
                "y": 10,
                "at": now,
            }],
        }),
    );
    let (status, value) = call(
        app.clone(),
        Method::GET,
        &format!("{WB}/ground-items?space=world"),
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(value["items"].as_array().map(|a| a.len()), Some(1));
    let (status, value) = call(
        app,
        Method::POST,
        &format!("{WB}/ground-items"),
        Some(&cookie),
        Some(json!({ "action": "pickup", "space": "world", "id": "drop1" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(value["picked"], json!({ "itemId": "wood", "count": 3 }));
    assert!(value.get("profile").is_some());
}
