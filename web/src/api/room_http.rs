//! ルーム系ルート（balku / online）の HTTP 共通部。
//!
//! 原本: deshihito/BOT web/app/api/balku/rooms/**/route.ts 群の共通作法。
//! - リクエスト JSON のパース失敗は 400 { error: "リクエストの形式が
//!   正しくありません" }（末尾の句点なし。ルート側の文言）
//! - RoomError（原本 BalkuRoomError / OnlineRoomError）はステータスと
//!   メッセージをそのまま返し、それ以外はルートごとの 500 フォール
//!   バック文言で包む
//! - SSE は接続直後に現行ビューを送り、以後は publish されるビューを
//!   流す。15秒ごとの heartbeat コメントと、2秒ごとの進行 touch を回す

use std::collections::HashMap;
use std::convert::Infallible;
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use axum::body::Body;
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{sse::Event, IntoResponse, Response, Sse};
use serde_json::{json, Value};
use tokio::sync::mpsc;
use tokio_stream::wrappers::UnboundedReceiverStream;

use crate::rooms::RoomError;

use super::respond;

/// リクエストボディを JSON として読む。失敗は原本ルートの 400 応答。
pub async fn read_json_body(body: Body) -> Result<Value, Response> {
    let bytes = match axum::body::to_bytes(body, 4 * 1024 * 1024).await {
        Ok(bytes) => bytes,
        Err(_) => {
            return Err(respond::error_json(
                StatusCode::BAD_REQUEST,
                "リクエストの形式が正しくありません",
            ))
        }
    };
    serde_json::from_slice(&bytes).map_err(|_| {
        respond::error_json(
            StatusCode::BAD_REQUEST,
            "リクエストの形式が正しくありません",
        )
    })
}

/// RoomError を HTTP 応答へ変換する。Internal は 500 フォールバック文言。
pub fn room_error_response(error: RoomError, fallback: &str) -> Response {
    match error {
        RoomError::Known(status, message) => {
            let status = StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_REQUEST);
            respond::error_json(status, &message)
        }
        RoomError::Internal(_) => respond::error_json(StatusCode::INTERNAL_SERVER_ERROR, fallback),
    }
}

/// events ルートの事前検証エラー用 JSON 応答（原本 events/route.ts の
/// try/catch 先頭節: RoomError はそのまま、それ以外は 400 +
/// 「リクエストが正しくありません」）。
pub fn events_precheck_response(error: RoomError) -> Response {
    match error {
        RoomError::Known(status, message) => {
            let status = StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_REQUEST);
            respond::error_json(status, &message)
        }
        RoomError::Internal(_) => {
            respond::error_json(StatusCode::BAD_REQUEST, "リクエストが正しくありません")
        }
    }
}

/// クエリ文字列から token パラメータを取り出す（URLSearchParams.get 相当）。
pub fn query_token(query: &HashMap<String, String>) -> Option<Value> {
    query.get("token").map(|token| Value::String(token.clone()))
}

type BoxFuture = Pin<Box<dyn Future<Output = ()> + Send>>;

/// SSE 応答を組み立てる。初回ビュー → publish ビューの順に流し、
/// heartbeat（15秒）と進行 touch（2秒）を裏で回す。切断時は
/// unsubscribe を呼んで購読を解除する。
pub fn sse_response(
    initial_view: Value,
    rx: mpsc::UnboundedReceiver<Value>,
    touch: impl Fn() -> BoxFuture + Send + 'static,
    unsubscribe: impl FnOnce() -> BoxFuture + Send + 'static,
) -> Response {
    let (out_tx, out_rx) = mpsc::unbounded_channel::<Result<Event, Infallible>>();
    let _ = out_tx.send(Ok(Event::default().data(initial_view.to_string())));
    tokio::spawn(async move {
        let mut rx = rx;
        let mut heartbeat = tokio::time::interval(Duration::from_millis(15_000));
        heartbeat.tick().await; // 初回即発火を消費する（setInterval 相当に寄せる）
        let mut progress = tokio::time::interval(Duration::from_millis(2_000));
        progress.tick().await;
        loop {
            tokio::select! {
                message = rx.recv() => {
                    match message {
                        Some(view) => {
                            if out_tx.send(Ok(Event::default().data(view.to_string()))).is_err() {
                                break;
                            }
                        }
                        None => break,
                    }
                }
                _ = heartbeat.tick() => {
                    if out_tx.send(Ok(Event::default().comment("heartbeat"))).is_err() {
                        break;
                    }
                }
                _ = progress.tick() => {
                    touch().await;
                }
            }
        }
        unsubscribe().await;
    });
    let stream = UnboundedReceiverStream::new(out_rx);
    let mut response = Sse::new(stream).into_response();
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache, no-transform"),
    );
    response.headers_mut().insert(
        header::HeaderName::from_static("x-accel-buffering"),
        HeaderValue::from_static("no"),
    );
    response
}

/// 購読登録に失敗したときの SSE 応答（room-error を1件送って閉じる）。
pub fn sse_error_response(message: &str) -> Response {
    let event = Event::default()
        .event("room-error")
        .data(json!({ "error": message }).to_string());
    let stream = tokio_stream::once(Ok::<Event, Infallible>(event));
    let mut response = Sse::new(stream).into_response();
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache, no-transform"),
    );
    response.headers_mut().insert(
        header::HeaderName::from_static("x-accel-buffering"),
        HeaderValue::from_static("no"),
    );
    response
}

/// RoomError から SSE 用のエラーメッセージを取り出す。
pub fn sse_error_message(error: &RoomError, fallback: &str) -> String {
    match error {
        RoomError::Known(_, message) => message.clone(),
        RoomError::Internal(_) => fallback.to_string(),
    }
}
