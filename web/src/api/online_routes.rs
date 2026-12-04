//! オンライン対戦ルーム API のルート群。
//!
//! 原本: deshihito/BOT web/app/api/online/[game]/rooms/route.ts ほか11本。
//! 実体は rooms::online（原本 lib/online/server.ts）。ゲームが存在しない
//! 場合は各ルート先頭で 404「ゲームが見つかりません。」になる（原本
//! assertGame）。エラーの包み方は balku ルートと同じ。

use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{Path, Query, Request, State};
use axum::response::Response;
use serde_json::json;
use tokio::sync::mpsc;

use crate::rooms::balku::{parse_player_token, parse_room_code};
use crate::rooms::online::{
    parse_chat_body, parse_cpu_body, parse_create_room_body, parse_join_room_body, parse_move_body,
    parse_token_revision_body,
};
use crate::rooms::RoomError;
use crate::weblib::online::get_online_game;
use crate::AppState;

use super::respond;
use super::room_http::{
    events_precheck_response, query_token, read_json_body, room_error_response, sse_error_message,
    sse_error_response, sse_response,
};

fn assert_game(game_id: &str) -> Result<(), RoomError> {
    if get_online_game(game_id).is_some() {
        Ok(())
    } else {
        Err(RoomError::not_found("ゲームが見つかりません。"))
    }
}

/// ルーム作成。作成者がホスト（seat 0）になる。
pub async fn create_room(
    State(state): State<Arc<AppState>>,
    Path(game): Path<String>,
    req: Request,
) -> Response {
    let body = match read_json_body(req.into_body()).await {
        Ok(body) => body,
        Err(response) => return response,
    };
    let result = async {
        assert_game(&game)?;
        let (display_name, max_players, is_public, options, avatar_url) =
            parse_create_room_body(&body)?;
        state
            .rooms
            .online
            .create_room(
                &game,
                display_name,
                max_players,
                is_public,
                options,
                avatar_url,
            )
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
pub async fn join_room(
    State(state): State<Arc<AppState>>,
    Path(game): Path<String>,
    req: Request,
) -> Response {
    let body = match read_json_body(req.into_body()).await {
        Ok(body) => body,
        Err(response) => return response,
    };
    let result = async {
        assert_game(&game)?;
        let (code, display_name, avatar_url) = parse_join_room_body(&body)?;
        state
            .rooms
            .online
            .join_room(&game, &code, display_name, avatar_url)
            .await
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
pub async fn public_rooms(
    State(state): State<Arc<AppState>>,
    Path(game): Path<String>,
) -> Response {
    let result = async {
        assert_game(&game)?;
        state.rooms.online.list_public_rooms(&game).await
    }
    .await;
    match result {
        Ok(rooms) => respond::ok_json(json!({ "rooms": rooms })),
        Err(error) => room_error_response(error, "ルーム一覧を取得できませんでした"),
    }
}

/// ルームのスナップショット取得（閲覧者別に秘匿済み）。ポーリング用。
pub async fn get_room(
    State(state): State<Arc<AppState>>,
    Path((game, code_raw)): Path<(String, String)>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let result = async {
        assert_game(&game)?;
        let code = parse_room_code(&code_raw)?;
        let token = parse_player_token(query_token(&query).as_ref())?;
        state.rooms.online.get_room(&game, &code, &token).await
    }
    .await;
    match result {
        Ok(view) => respond::ok_json(view),
        Err(error) => room_error_response(error, "ルームを取得できませんでした"),
    }
}

/// SSE（主同期経路）。
pub async fn events(
    State(state): State<Arc<AppState>>,
    Path((game, code_raw)): Path<(String, String)>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let parsed = (|| {
        assert_game(&game)?;
        let code = parse_room_code(&code_raw)?;
        let token = parse_player_token(query_token(&query).as_ref())?;
        Ok::<(String, String), RoomError>((code, token))
    })();
    let (code, token) = match parsed {
        Ok(pair) => pair,
        Err(error) => return events_precheck_response(error),
    };
    let (tx, rx) = mpsc::unbounded_channel();
    match state.rooms.online.subscribe(&game, &code, &token, tx).await {
        Ok((view, sub_id)) => {
            let stores = state.rooms.clone();
            let touch_game = game.clone();
            let touch_code = code.clone();
            let touch_token = token.clone();
            sse_response(
                view,
                rx,
                move || {
                    let stores = stores.clone();
                    let game = touch_game.clone();
                    let code = touch_code.clone();
                    let token = touch_token.clone();
                    Box::pin(async move {
                        let _ = stores.online.touch_room(&game, &code, &token).await;
                    })
                },
                move || {
                    let stores = state.rooms.clone();
                    Box::pin(async move {
                        stores.online.unsubscribe(&code, sub_id).await;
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
    Path((game, code_raw)): Path<(String, String)>,
    req: Request,
) -> Response {
    let body = match read_json_body(req.into_body()).await {
        Ok(body) => body,
        Err(response) => return response,
    };
    let result = async {
        assert_game(&game)?;
        let code = parse_room_code(&code_raw)?;
        let (token, revision) = parse_token_revision_body(&body)?;
        state
            .rooms
            .online
            .start_game(&game, &code, &token, revision)
            .await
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
    Path((game, code_raw)): Path<(String, String)>,
    req: Request,
) -> Response {
    let body = match read_json_body(req.into_body()).await {
        Ok(body) => body,
        Err(response) => return response,
    };
    let result = async {
        assert_game(&game)?;
        let code = parse_room_code(&code_raw)?;
        let (token, revision) = parse_token_revision_body(&body)?;
        state
            .rooms
            .online
            .restart_game(&game, &code, &token, revision)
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
    Path((game, code_raw)): Path<(String, String)>,
    req: Request,
) -> Response {
    let body = match read_json_body(req.into_body()).await {
        Ok(body) => body,
        Err(response) => return response,
    };
    let result = async {
        assert_game(&game)?;
        let code = parse_room_code(&code_raw)?;
        let (token, revision) = parse_token_revision_body(&body)?;
        state
            .rooms
            .online
            .leave_room(&game, &code, &token, revision)
            .await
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
    Path((game, code_raw)): Path<(String, String)>,
    req: Request,
) -> Response {
    let body = match read_json_body(req.into_body()).await {
        Ok(body) => body,
        Err(response) => return response,
    };
    let result = async {
        assert_game(&game)?;
        let code = parse_room_code(&code_raw)?;
        let (token, revision, action) = parse_move_body(&body)?;
        state
            .rooms
            .online
            .apply_move(&game, &code, &token, revision, action)
            .await
    }
    .await;
    match result {
        Ok(revision) => respond::ok_json(json!({ "success": true, "revision": revision })),
        Err(error) => room_error_response(error, "操作を処理できませんでした"),
    }
}

/// ルーム内チャットへの投稿。
pub async fn post_chat(
    State(state): State<Arc<AppState>>,
    Path((game, code_raw)): Path<(String, String)>,
    req: Request,
) -> Response {
    let body = match read_json_body(req.into_body()).await {
        Ok(body) => body,
        Err(response) => return response,
    };
    let result = async {
        assert_game(&game)?;
        let code = parse_room_code(&code_raw)?;
        let (token, text) = parse_chat_body(&body)?;
        state
            .rooms
            .online
            .post_chat(&game, &code, &token, &text)
            .await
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
    Path((game, code_raw)): Path<(String, String)>,
    req: Request,
) -> Response {
    let body = match read_json_body(req.into_body()).await {
        Ok(body) => body,
        Err(response) => return response,
    };
    let result = async {
        assert_game(&game)?;
        let code = parse_room_code(&code_raw)?;
        let (token, action, seat) = parse_cpu_body(&body)?;
        state
            .rooms
            .online
            .set_cpu(&game, &code, &token, &action, seat)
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
    use serde_json::{json, Value};

    use crate::api::test_support::{build_app, call, spawn_bot_api, spawn_guilds};

    async fn test_app() -> axum::Router {
        let (base, _state) = spawn_bot_api().await;
        let guilds_url = spawn_guilds(json!([])).await;
        build_app(&base, &guilds_url, None)
    }

    #[tokio::test]
    async fn reversi_full_flow() {
        let app = test_app().await;

        // 作成（revision 1）
        let (status, body) = call(
            app.clone(),
            Method::POST,
            "/api/online/reversi/rooms",
            None,
            Some(json!({ "displayName": "ホスト" })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "create: {body}");
        let code = body["code"].as_str().unwrap().to_string();
        let host_token = body["playerToken"].as_str().unwrap().to_string();

        // 開始前の move は 400
        let (status, body) = call(
            app.clone(),
            Method::POST,
            &format!("/api/online/reversi/rooms/{code}/move"),
            None,
            Some(json!({
                "playerToken": host_token,
                "expectedRevision": 1,
                "action": { "type": "place", "index": 19 }
            })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(body["error"], json!("対戦が開始されていません。"));

        // 参加（revision 1→2）
        let (status, body) = call(
            app.clone(),
            Method::POST,
            "/api/online/reversi/rooms/join",
            None,
            Some(json!({ "code": code, "displayName": "ゲスト" })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "join: {body}");
        let guest_token = body["playerToken"].as_str().unwrap().to_string();

        // ロビービュー
        let (status, view) = call(
            app.clone(),
            Method::GET,
            &format!("/api/online/reversi/rooms/{code}?token={host_token}"),
            None,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "get: {view}");
        assert_eq!(view["status"], json!("lobby"));
        assert_eq!(view["state"], Value::Null);
        assert_eq!(view["players"].as_array().unwrap().len(), 2);
        assert_eq!(view["minPlayers"], json!(2));
        assert_eq!(view["cpuSupported"], json!(true));

        // 開始（revision 2→3）
        let (status, body) = call(
            app.clone(),
            Method::POST,
            &format!("/api/online/reversi/rooms/{code}/start"),
            None,
            Some(json!({ "playerToken": host_token, "expectedRevision": 2 })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "start: {body}");
        assert_eq!(body["revision"], json!(3));

        // ホスト視点: 合法手が見える
        let (_, view) = call(
            app.clone(),
            Method::GET,
            &format!("/api/online/reversi/rooms/{code}?token={host_token}"),
            None,
            None,
        )
        .await;
        assert_eq!(view["status"], json!("playing"));
        assert_eq!(view["state"]["yourLegalMoves"], json!([19, 26, 37, 44]));
        assert_eq!(view["state"]["counts"], json!([2, 2]));

        // ホストが 19 に打つ（revision 3→4）
        let (status, body) = call(
            app.clone(),
            Method::POST,
            &format!("/api/online/reversi/rooms/{code}/move"),
            None,
            Some(json!({
                "playerToken": host_token,
                "expectedRevision": 3,
                "action": { "type": "place", "index": 19 }
            })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "move: {body}");
        assert_eq!(body["revision"], json!(4));

        // ゲストの手番になっている
        let (_, view) = call(
            app.clone(),
            Method::GET,
            &format!("/api/online/reversi/rooms/{code}?token={guest_token}"),
            None,
            None,
        )
        .await;
        assert_eq!(view["state"]["turn"], json!(1));
        assert_eq!(view["state"]["counts"], json!([4, 1]));

        // 対戦中の退出は onPlayerLeft で相手の勝ちになる（revision 4→5）
        let (status, body) = call(
            app.clone(),
            Method::POST,
            &format!("/api/online/reversi/rooms/{code}/leave"),
            None,
            Some(json!({ "playerToken": guest_token, "expectedRevision": 4 })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "leave: {body}");

        let (_, view) = call(
            app.clone(),
            Method::GET,
            &format!("/api/online/reversi/rooms/{code}?token={host_token}"),
            None,
            None,
        )
        .await;
        assert_eq!(view["status"], json!("finished"));
        assert_eq!(view["state"]["winner"], json!(0));

        // 再戦でロビーへ戻る（revision 5→6）
        let (status, body) = call(
            app.clone(),
            Method::POST,
            &format!("/api/online/reversi/rooms/{code}/restart"),
            None,
            Some(json!({ "playerToken": host_token, "expectedRevision": 5 })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "restart: {body}");
        assert_eq!(body["revision"], json!(6));
        let (_, view) = call(
            app.clone(),
            Method::GET,
            &format!("/api/online/reversi/rooms/{code}?token={host_token}"),
            None,
            None,
        )
        .await;
        assert_eq!(view["status"], json!("lobby"));
    }

    #[tokio::test]
    async fn unknown_game_is_404() {
        let app = test_app().await;
        let (status, body) = call(
            app.clone(),
            Method::POST,
            "/api/online/nosuchgame/rooms",
            None,
            Some(json!({ "displayName": "ホスト" })),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body["error"], json!("ゲームが見つかりません。"));

        let (status, body) = call(
            app.clone(),
            Method::GET,
            "/api/online/nosuchgame/rooms/public",
            None,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body["error"], json!("ゲームが見つかりません。"));
    }

    #[tokio::test]
    async fn connect4_cpu_room_starts() {
        let app = test_app().await;
        let (status, body) = call(
            app.clone(),
            Method::POST,
            "/api/online/connect4/rooms",
            None,
            Some(json!({ "displayName": "ホスト" })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "create: {body}");
        let code = body["code"].as_str().unwrap().to_string();
        let host_token = body["playerToken"].as_str().unwrap().to_string();

        // CPU 追加（revision 1→2）
        let (status, body) = call(
            app.clone(),
            Method::POST,
            &format!("/api/online/connect4/rooms/{code}/cpu"),
            None,
            Some(json!({ "playerToken": host_token, "action": "add" })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "cpu: {body}");
        assert_eq!(body["revision"], json!(2));

        let (_, view) = call(
            app.clone(),
            Method::GET,
            &format!("/api/online/connect4/rooms/{code}?token={host_token}"),
            None,
            None,
        )
        .await;
        assert_eq!(view["cpuSeats"], json!([1]));
        assert_eq!(view["players"][1]["name"], json!("CPU 1"));

        // 開始できる（revision 2→3）
        let (status, body) = call(
            app.clone(),
            Method::POST,
            &format!("/api/online/connect4/rooms/{code}/start"),
            None,
            Some(json!({ "playerToken": host_token, "expectedRevision": 2 })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "start: {body}");
        assert_eq!(body["revision"], json!(3));
    }
}
