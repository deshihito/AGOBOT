//! BALKU ルーム API のルート群。
//!
//! 原本: deshihito/BOT web/app/api/balku/rooms/route.ts ほか11本。
//! 実体は rooms::balku（原本 lib/balku/balku-server.ts）。エラーの包み方
//! （RoomError はそのまま、それ以外はルート別 500 文言）は原本どおり。

use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{Path, Query, Request, State};
use axum::response::Response;
use serde_json::json;
use tokio::sync::mpsc;

use crate::rooms::balku::{
    parse_chat_body, parse_cpu_body, parse_create_room_body, parse_join_room_body, parse_move_body,
    parse_player_token, parse_room_code, parse_token_revision_body,
};
use crate::AppState;

use super::respond;
use super::room_http::{
    events_precheck_response, query_token, read_json_body, room_error_response, sse_error_message,
    sse_error_response, sse_response,
};

/// ルーム作成。作成者がホスト（seat 0）になる。
pub async fn create_room(State(state): State<Arc<AppState>>, req: Request) -> Response {
    let body = match read_json_body(req.into_body()).await {
        Ok(body) => body,
        Err(response) => return response,
    };
    let result = async {
        let (display_name, max_players, is_public) = parse_create_room_body(&body)?;
        state
            .rooms
            .balku
            .create_room(display_name, max_players, is_public)
            .await
    }
    .await;
    match result {
        Ok((code, player_token)) => {
            respond::ok_json(json!({ "code": code, "playerToken": player_token }))
        }
        Err(error) => room_error_response(error, "ルームを作成できませんでした"),
    }
}

/// 6文字コードでルームに参加する。開始後・満席は 400。
pub async fn join_room(State(state): State<Arc<AppState>>, req: Request) -> Response {
    let body = match read_json_body(req.into_body()).await {
        Ok(body) => body,
        Err(response) => return response,
    };
    let result = async {
        let (code, display_name) = parse_join_room_body(&body)?;
        state.rooms.balku.join_room(&code, display_name).await
    }
    .await;
    match result {
        Ok((code, player_token)) => {
            respond::ok_json(json!({ "code": code, "playerToken": player_token }))
        }
        Err(error) => room_error_response(error, "参加できませんでした"),
    }
}

/// ロビー状態の公開ルーム一覧。
pub async fn public_rooms(State(state): State<Arc<AppState>>) -> Response {
    match state.rooms.balku.list_public_rooms().await {
        Ok(rooms) => respond::ok_json(json!({ "rooms": rooms })),
        Err(error) => room_error_response(error, "ルーム一覧を取得できませんでした"),
    }
}

/// ルームのスナップショット取得（秘匿済み）。ポーリング用。
pub async fn get_room(
    State(state): State<Arc<AppState>>,
    Path(code_raw): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let result = async {
        let code = parse_room_code(&code_raw)?;
        let token = parse_player_token(query_token(&query).as_ref())?;
        state.rooms.balku.get_room(&code, &token).await
    }
    .await;
    match result {
        Ok(view) => respond::ok_json(view),
        Err(error) => room_error_response(error, "ルームを取得できませんでした"),
    }
}

/// SSE（主同期経路）。接続直後に現行スナップショットを送り、以後は
/// revision が上がるたびに新しいスナップショットを送る。
pub async fn events(
    State(state): State<Arc<AppState>>,
    Path(code_raw): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let parsed = (|| {
        let code = parse_room_code(&code_raw)?;
        let token = parse_player_token(query_token(&query).as_ref())?;
        Ok::<(String, String), crate::rooms::RoomError>((code, token))
    })();
    let (code, token) = match parsed {
        Ok(pair) => pair,
        Err(error) => return events_precheck_response(error),
    };
    let (tx, rx) = mpsc::unbounded_channel();
    match state.rooms.balku.subscribe(&code, &token, tx).await {
        Ok((view, sub_id)) => {
            let stores = state.rooms.clone();
            let touch_code = code.clone();
            let touch_token = token.clone();
            sse_response(
                view,
                rx,
                move || {
                    let stores = stores.clone();
                    let code = touch_code.clone();
                    let token = touch_token.clone();
                    Box::pin(async move {
                        let _ = stores.balku.touch_room(&code, &token).await;
                    })
                },
                move || {
                    let stores = state.rooms.clone();
                    Box::pin(async move {
                        stores.balku.unsubscribe(&code, sub_id).await;
                    })
                },
            )
        }
        Err(error) => {
            let message = sse_error_message(&error, "ルームを取得できませんでした");
            sse_error_response(&message)
        }
    }
}

/// 対戦開始（ホストのみ）。
pub async fn start_game(
    State(state): State<Arc<AppState>>,
    Path(code_raw): Path<String>,
    req: Request,
) -> Response {
    let body = match read_json_body(req.into_body()).await {
        Ok(body) => body,
        Err(response) => return response,
    };
    let result = async {
        let code = parse_room_code(&code_raw)?;
        let (token, revision) = parse_token_revision_body(&body)?;
        state.rooms.balku.start_game(&code, &token, revision).await
    }
    .await;
    match result {
        Ok(revision) => respond::ok_json(json!({ "success": true, "revision": revision })),
        Err(error) => room_error_response(error, "対戦を開始できませんでした"),
    }
}

/// 再戦をロビー状態で準備する（ホストのみ・対戦終了後のみ）。
pub async fn restart_game(
    State(state): State<Arc<AppState>>,
    Path(code_raw): Path<String>,
    req: Request,
) -> Response {
    let body = match read_json_body(req.into_body()).await {
        Ok(body) => body,
        Err(response) => return response,
    };
    let result = async {
        let code = parse_room_code(&code_raw)?;
        let (token, revision) = parse_token_revision_body(&body)?;
        state
            .rooms
            .balku
            .restart_game(&code, &token, revision)
            .await
    }
    .await;
    match result {
        Ok(revision) => respond::ok_json(json!({ "success": true, "revision": revision })),
        Err(error) => room_error_response(error, "再戦を準備できませんでした"),
    }
}

/// ルームから退出する。
pub async fn leave_room(
    State(state): State<Arc<AppState>>,
    Path(code_raw): Path<String>,
    req: Request,
) -> Response {
    let body = match read_json_body(req.into_body()).await {
        Ok(body) => body,
        Err(response) => return response,
    };
    let result = async {
        let code = parse_room_code(&code_raw)?;
        let (token, revision) = parse_token_revision_body(&body)?;
        state.rooms.balku.leave_room(&code, &token, revision).await
    }
    .await;
    match result {
        Ok(()) => respond::ok_json(json!({ "success": true })),
        Err(error) => room_error_response(error, "退出できませんでした"),
    }
}

/// ゲーム中の行動を適用する。revision 不一致は 409、ルールエラーは 400。
pub async fn apply_move(
    State(state): State<Arc<AppState>>,
    Path(code_raw): Path<String>,
    req: Request,
) -> Response {
    let body = match read_json_body(req.into_body()).await {
        Ok(body) => body,
        Err(response) => return response,
    };
    let result = async {
        let code = parse_room_code(&code_raw)?;
        let (token, revision, action) = parse_move_body(&body)?;
        state
            .rooms
            .balku
            .apply_move(&code, &token, revision, action)
            .await
    }
    .await;
    match result {
        Ok(revision) => respond::ok_json(json!({ "success": true, "revision": revision })),
        Err(error) => room_error_response(error, "操作を処理できませんでした"),
    }
}

/// ルーム内チャットへの投稿。投稿は revision を上げ、SSE で配信される。
pub async fn post_chat(
    State(state): State<Arc<AppState>>,
    Path(code_raw): Path<String>,
    req: Request,
) -> Response {
    let body = match read_json_body(req.into_body()).await {
        Ok(body) => body,
        Err(response) => return response,
    };
    let result = async {
        let code = parse_room_code(&code_raw)?;
        let (token, text) = parse_chat_body(&body)?;
        state.rooms.balku.post_chat(&code, &token, &text).await
    }
    .await;
    match result {
        Ok((revision, message)) => respond::ok_json(json!({
            "success": true,
            "revision": revision,
            "message": message,
        })),
        Err(error) => room_error_response(error, "メッセージを送信できませんでした"),
    }
}

/// CPU の追加/削除。ホストのみ・待機中のみ。
pub async fn set_cpu(
    State(state): State<Arc<AppState>>,
    Path(code_raw): Path<String>,
    req: Request,
) -> Response {
    let body = match read_json_body(req.into_body()).await {
        Ok(body) => body,
        Err(response) => return response,
    };
    let result = async {
        let code = parse_room_code(&code_raw)?;
        let (token, action, seat) = parse_cpu_body(&body)?;
        state
            .rooms
            .balku
            .set_cpu(&code, &token, &action, seat)
            .await
    }
    .await;
    match result {
        Ok(revision) => respond::ok_json(json!({ "success": true, "revision": revision })),
        Err(error) => room_error_response(error, "CPUを操作できませんでした"),
    }
}

#[cfg(test)]
mod tests {
    use axum::http::{Method, StatusCode};
    use serde_json::json;

    use crate::api::test_support::{build_app, call, spawn_bot_api, spawn_guilds};

    async fn test_app() -> (
        axum::Router,
        std::sync::Arc<crate::api::test_support::MockState>,
    ) {
        let (base, state) = spawn_bot_api().await;
        let guilds_url = spawn_guilds(json!([])).await;
        (build_app(&base, &guilds_url, None), state)
    }

    async fn create_room(app: &axum::Router) -> (String, String) {
        let (status, body) = call(
            app.clone(),
            Method::POST,
            "/api/balku/rooms",
            None,
            Some(json!({ "displayName": "ホスト", "maxPlayers": 2, "isPublic": true })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "create: {body}");
        (
            body["code"].as_str().unwrap().to_string(),
            body["playerToken"].as_str().unwrap().to_string(),
        )
    }

    #[tokio::test]
    async fn create_join_start_move_chat_leave_flow() {
        let (app, mock) = test_app().await;
        let (code, host_token) = create_room(&app).await;

        // 永続化: モック KV にレコードが書かれている
        let stored = mock.kv_get("balku_rooms", &code).expect("room persisted");
        assert_eq!(stored["revision"], json!(1));
        assert_eq!(stored["maxPlayers"], json!(2));

        // 公開一覧に出る
        let (status, body) = call(
            app.clone(),
            Method::GET,
            "/api/balku/rooms/public",
            None,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["rooms"].as_array().unwrap().len(), 1);
        assert_eq!(body["rooms"][0]["code"], json!(code));
        assert_eq!(body["rooms"][0]["playerCount"], json!(1));

        // 参加（revision 1→2）
        let (status, body) = call(
            app.clone(),
            Method::POST,
            "/api/balku/rooms/join",
            None,
            Some(json!({ "code": code, "displayName": "ゲスト" })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "join: {body}");
        let guest_token = body["playerToken"].as_str().unwrap().to_string();

        // スナップショット取得（ホスト視点）
        let (status, view) = call(
            app.clone(),
            Method::GET,
            &format!("/api/balku/rooms/{code}?token={host_token}"),
            None,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "get: {view}");
        assert_eq!(view["revision"], json!(2));
        assert_eq!(view["status"], json!("lobby"));
        assert_eq!(view["player"]["displayName"], json!("ホスト"));
        assert_eq!(view["player"]["isHost"], json!(true));
        assert_eq!(view["state"]["players"].as_array().unwrap().len(), 2);

        // ゲストは開始できない（403）
        let (status, body) = call(
            app.clone(),
            Method::POST,
            &format!("/api/balku/rooms/{code}/start"),
            None,
            Some(json!({ "playerToken": guest_token, "expectedRevision": 2 })),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(
            body["error"],
            json!("対戦を開始できるのはルーム作成者だけです。")
        );

        // revision 不一致は 409
        let (status, _) = call(
            app.clone(),
            Method::POST,
            &format!("/api/balku/rooms/{code}/start"),
            None,
            Some(json!({ "playerToken": host_token, "expectedRevision": 1 })),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);

        // 開始（revision 2→3）
        let (status, body) = call(
            app.clone(),
            Method::POST,
            &format!("/api/balku/rooms/{code}/start"),
            None,
            Some(json!({ "playerToken": host_token, "expectedRevision": 2 })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "start: {body}");
        assert_eq!(body, json!({ "success": true, "revision": 3 }));

        // 開始後は公開一覧から消える
        let (_, body) = call(
            app.clone(),
            Method::GET,
            "/api/balku/rooms/public",
            None,
            None,
        )
        .await;
        assert_eq!(body["rooms"].as_array().unwrap().len(), 0);

        // 手番プレイヤーが endTurn（revision 3→4）
        let (status, body) = call(
            app.clone(),
            Method::POST,
            &format!("/api/balku/rooms/{code}/move"),
            None,
            Some(json!({
                "playerToken": host_token,
                "expectedRevision": 3,
                "action": { "type": "endTurn" }
            })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "move: {body}");
        assert_eq!(body["revision"], json!(4));

        // チャット投稿（revision 4→5）
        let (status, body) = call(
            app.clone(),
            Method::POST,
            &format!("/api/balku/rooms/{code}/chat"),
            None,
            Some(json!({ "playerToken": guest_token, "text": "よろしく" })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "chat: {body}");
        assert_eq!(body["revision"], json!(5));
        assert_eq!(body["message"]["text"], json!("よろしく"));
        assert_eq!(body["message"]["playerId"], json!(1));

        // ゲスト視点のスナップショットにチャットと手番交代が見える
        let (status, view) = call(
            app.clone(),
            Method::GET,
            &format!("/api/balku/rooms/{code}?token={guest_token}"),
            None,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(view["state"]["activeSeat"], json!(1));
        assert_eq!(view["chat"].as_array().unwrap().len(), 1);
        // 他人の手札は秘匿される
        let players = view["state"]["players"].as_array().unwrap();
        assert_eq!(players[0]["hand"].as_array().unwrap().len(), 0);
        assert_eq!(players[0]["handCount"], json!(8));
        // ゲストは自分の手番開始時に2枚ドローしている（8+2）
        assert_eq!(players[1]["hand"].as_array().unwrap().len(), 10);

        // ゲスト退出（revision 5→6）。対戦中なので脱落扱い、残り1社で終了。
        let (status, body) = call(
            app.clone(),
            Method::POST,
            &format!("/api/balku/rooms/{code}/leave"),
            None,
            Some(json!({ "playerToken": guest_token, "expectedRevision": 5 })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "leave: {body}");
        assert_eq!(body, json!({ "success": true }));

        let (_, view) = call(
            app.clone(),
            Method::GET,
            &format!("/api/balku/rooms/{code}?token={host_token}"),
            None,
            None,
        )
        .await;
        assert_eq!(view["status"], json!("finished"));

        // 再戦でロビーへ戻る（revision 6→7）
        let (status, body) = call(
            app.clone(),
            Method::POST,
            &format!("/api/balku/rooms/{code}/restart"),
            None,
            Some(json!({ "playerToken": host_token, "expectedRevision": 6 })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "restart: {body}");
        assert_eq!(body["revision"], json!(7));
    }

    #[tokio::test]
    async fn validation_and_auth_errors() {
        let (app, _) = test_app().await;

        // 名前が短い
        let (status, body) = call(
            app.clone(),
            Method::POST,
            "/api/balku/rooms",
            None,
            Some(json!({ "displayName": "x", "maxPlayers": 2 })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(
            body["error"],
            json!("ユーザー名は2文字以上で入力してください。")
        );

        // 人数が範囲外
        let (status, body) = call(
            app.clone(),
            Method::POST,
            "/api/balku/rooms",
            None,
            Some(json!({ "displayName": "ホスト", "maxPlayers": 5 })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(body["error"], json!("人数は2〜4人です。"));

        // 存在しないルームへの参加は 404
        let (status, body) = call(
            app.clone(),
            Method::POST,
            "/api/balku/rooms/join",
            None,
            Some(json!({ "code": "ZZZZZZ", "displayName": "ゲスト" })),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body["error"], json!("ルームが見つかりません。"));

        // コード形式が不正なら 400
        let (status, body) = call(
            app.clone(),
            Method::POST,
            "/api/balku/rooms/join",
            None,
            Some(json!({ "code": "abc", "displayName": "ゲスト" })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(body["error"], json!("ルームコードは6文字です。"));

        let (code, _) = create_room(&app).await;
        // トークンなし取得は 400
        let (status, body) = call(
            app.clone(),
            Method::GET,
            &format!("/api/balku/rooms/{code}"),
            None,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(body["error"], json!("トークンが正しくありません。"));
        // 他人のトークンは 403
        let (status, body) = call(
            app.clone(),
            Method::GET,
            &format!("/api/balku/rooms/{code}?token={}", "x".repeat(32)),
            None,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(body["error"], json!("このルームの参加権限がありません。"));
    }

    #[tokio::test]
    async fn cpu_add_and_remove_in_lobby() {
        let (app, _) = test_app().await;
        let (code, host_token) = create_room(&app).await;

        let (status, body) = call(
            app.clone(),
            Method::POST,
            &format!("/api/balku/rooms/{code}/cpu"),
            None,
            Some(json!({ "playerToken": host_token, "action": "add" })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "cpu add: {body}");
        assert_eq!(body["revision"], json!(2));

        let (_, view) = call(
            app.clone(),
            Method::GET,
            &format!("/api/balku/rooms/{code}?token={host_token}"),
            None,
            None,
        )
        .await;
        assert_eq!(view["cpuSeats"], json!([1]));
        assert_eq!(view["state"]["players"][1]["name"], json!("CPU タクト"));

        // CPU を外す（revision 2→3）
        let (status, body) = call(
            app.clone(),
            Method::POST,
            &format!("/api/balku/rooms/{code}/cpu"),
            None,
            Some(json!({ "playerToken": host_token, "action": "remove", "seat": 1 })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "cpu remove: {body}");
        assert_eq!(body["revision"], json!(3));
    }
}

#[cfg(test)]
mod sse_tests {
    use serde_json::{json, Value};

    use crate::api::test_support::{build_app, spawn_bot_api, spawn_guilds};

    /// 実サーバーを立てて SSE の初回フレームを確認する。
    #[tokio::test]
    async fn events_stream_sends_initial_view_and_room_error() {
        let (base, _state) = spawn_bot_api().await;
        let guilds_url = spawn_guilds(json!([])).await;
        let app = build_app(&base, &guilds_url, None);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        let client = reqwest::Client::new();
        let root = format!("http://{addr}");

        let created: Value = client
            .post(format!("{root}/api/balku/rooms"))
            .json(&json!({ "displayName": "ホスト", "maxPlayers": 2 }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let code = created["code"].as_str().unwrap().to_string();
        let token = created["playerToken"].as_str().unwrap().to_string();

        // 正常系: 初回フレームに現行ビューが data: で届く
        let mut response = client
            .get(format!(
                "{root}/api/balku/rooms/{code}/events?token={token}"
            ))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200);
        assert!(response
            .headers()
            .get("content-type")
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("text/event-stream"));
        let chunk = tokio::time::timeout(std::time::Duration::from_secs(5), response.chunk())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        let text = String::from_utf8_lossy(&chunk).to_string();
        assert!(text.starts_with("data: "), "first frame: {text}");
        assert!(text.contains("\"status\":\"lobby\""), "first frame: {text}");
        drop(response);

        // 異常系: 他人のトークンでは room-error イベントが届いて閉じる
        let mut response = client
            .get(format!(
                "{root}/api/balku/rooms/{code}/events?token={}",
                "x".repeat(32)
            ))
            .send()
            .await
            .unwrap();
        let chunk = tokio::time::timeout(std::time::Duration::from_secs(5), response.chunk())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        let text = String::from_utf8_lossy(&chunk).to_string();
        assert!(text.contains("event: room-error"), "error frame: {text}");
        assert!(
            text.contains("このルームの参加権限がありません。"),
            "error frame: {text}"
        );
    }
}
