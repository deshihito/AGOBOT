//! API レスポンスの共通部。
//!
//! 原本（Next.js の route.ts 群）の慣習に合わせる:
//! - 成功は素の JSON オブジェクトをそのまま返す（共通の包みは無い）
//! - エラーは `{ "error": "<message>" }` ＋対応する HTTP ステータス
//!   （例: web/app/api/balku/rooms/route.ts）
//! - 動的 API は `Cache-Control: no-store` を付ける
//!   （例: web/app/api/build-status/route.ts、web/app/api/auth/me/route.ts）

use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::{json, Value};

/// 原本の NO_STORE 定数と同一値。
pub const NO_STORE: HeaderValue = HeaderValue::from_static("no-store");

/// 成功レスポンス（JSON ＋ no-store）。
pub fn ok_json(value: Value) -> Response {
    let mut response = Json(value).into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, NO_STORE);
    response
}

/// ステータス指定の成功レスポンス（JSON ＋ no-store）。
pub fn json_with_status(status: StatusCode, value: Value) -> Response {
    let mut response = (status, Json(value)).into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, NO_STORE);
    response
}

/// エラーレスポンス。原本の `{ error: message }` 形式。
pub fn error_json(status: StatusCode, message: &str) -> Response {
    let mut response = (status, Json(json!({ "error": message }))).into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, NO_STORE);
    response
}

/// 未移植・存在しない API パスへの 404。
pub fn api_not_found() -> Response {
    error_json(StatusCode::NOT_FOUND, "not_found")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn error_json_shape_matches_original() {
        let response = error_json(
            StatusCode::BAD_REQUEST,
            "リクエストの形式が正しくありません",
        );
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            response.headers().get(header::CACHE_CONTROL),
            Some(&NO_STORE)
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let value: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(
            value,
            json!({ "error": "リクエストの形式が正しくありません" })
        );
    }
}
