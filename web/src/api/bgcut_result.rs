//! 背景透過の結果受け取り（原本: deshihito/BOT web/app/api/bgcut/result/route.ts）。
//!
//! 署名付きトークンで認可し、結果画像を bot_kv（bgcut_results）へ渡す。
//! Bot がポーリングで拾って発行元チャンネルへ公開投稿する。
//! 1トークン（1ジョブ）につき1回まで。

use std::sync::Arc;

use axum::extract::{Multipart, State};
use axum::http::StatusCode;
use axum::response::Response;
use serde_json::json;

use crate::api::respond;
use crate::db::bot_api::unix_ms_now;
use crate::weblib::bgcut::{
    get_bgcut_session, save_bgcut_result, BgCutResultSave, BgCutSaveFailure,
};
use crate::weblib::bgcut_token::BgCutTokenStatus;
use crate::AppState;

const MAX_RESULT_BYTES: usize = 512 * 1024;

fn has_expected_magic(data: &[u8], format: &str) -> bool {
    if format == "PNG" {
        data.len() >= 8 && data[..8] == [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]
    } else {
        // GIF8
        data.len() >= 4 && &data[..4] == b"GIF8"
    }
}

fn bad_form() -> Response {
    respond::error_json(
        StatusCode::BAD_REQUEST,
        "リクエストの形式が正しくありません。",
    )
}

pub async fn post_bgcut_result(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> Response {
    let mut token: Option<String> = None;
    let mut meta_text: Option<String> = None;
    let mut file: Option<Vec<u8>> = None;
    loop {
        match multipart.next_field().await {
            Ok(Some(field)) => {
                let name = field.name().unwrap_or("").to_string();
                match name.as_str() {
                    "token" => match field.text().await {
                        Ok(text) => token = Some(text),
                        Err(_) => return bad_form(),
                    },
                    "meta" => match field.text().await {
                        Ok(text) => meta_text = Some(text),
                        Err(_) => return bad_form(),
                    },
                    "file" => {
                        // 原本は Blob（ファイル）であることを要求する。
                        if field.file_name().is_none() {
                            return bad_form();
                        }
                        match field.bytes().await {
                            Ok(bytes) => file = Some(bytes.to_vec()),
                            Err(_) => return bad_form(),
                        }
                    }
                    _ => {
                        // 未知フィールドは読み捨てる。
                        let _ = field.bytes().await;
                    }
                }
            }
            Ok(None) => break,
            Err(_) => return bad_form(),
        }
    }
    let (Some(token), Some(meta_text), Some(data)) = (token, meta_text, file) else {
        return bad_form();
    };

    let now_seconds = unix_ms_now() / 1000;
    let payload = match get_bgcut_session(&token, state.config.bot_api_key.as_deref(), now_seconds)
    {
        BgCutTokenStatus::Unconfigured => {
            return respond::error_json(
                StatusCode::SERVICE_UNAVAILABLE,
                "この環境では利用できません。",
            )
        }
        BgCutTokenStatus::Invalid => {
            return respond::error_json(StatusCode::UNAUTHORIZED, "リンクが正しくありません。")
        }
        BgCutTokenStatus::Expired { .. } => {
            return respond::error_json(StatusCode::GONE, "リンクの有効期限が切れています。")
        }
        BgCutTokenStatus::Ok { payload } => payload,
    };

    if data.is_empty() || data.len() > MAX_RESULT_BYTES {
        return respond::error_json(
            StatusCode::PAYLOAD_TOO_LARGE,
            "結果ファイルのサイズが上限を超えています。",
        );
    }
    let meta: serde_json::Value = match serde_json::from_str(&meta_text) {
        Ok(meta) => meta,
        Err(_) => {
            return respond::error_json(
                StatusCode::BAD_REQUEST,
                "結果情報の形式が正しくありません。",
            )
        }
    };
    let format = meta.get("format").and_then(|v| v.as_str());
    if format.is_none() || !has_expected_magic(&data, format.unwrap()) {
        return respond::error_json(
            StatusCode::BAD_REQUEST,
            "結果ファイルの形式が申告と一致しません。",
        );
    }

    let Some(client) = state.bot_api.as_ref() else {
        return respond::error_json(
            StatusCode::SERVICE_UNAVAILABLE,
            "保存基盤へ接続できませんでした。時間をおいてお試しください。",
        );
    };
    match save_bgcut_result(client, &payload, &meta, &data, now_seconds).await {
        Ok(BgCutResultSave::Saved) => respond::ok_json(json!({ "ok": true })),
        Ok(BgCutResultSave::Failed(BgCutSaveFailure::Duplicate)) => {
            respond::error_json(StatusCode::CONFLICT, "このリンクでは既に投稿済みです。")
        }
        Ok(BgCutResultSave::Failed(BgCutSaveFailure::TooLarge)) => respond::error_json(
            StatusCode::PAYLOAD_TOO_LARGE,
            "結果ファイルのサイズが上限を超えています。",
        ),
        Ok(BgCutResultSave::Failed(BgCutSaveFailure::BadMeta)) => respond::error_json(
            StatusCode::BAD_REQUEST,
            "結果情報の形式が正しくありません。",
        ),
        Err(_) => respond::error_json(
            StatusCode::SERVICE_UNAVAILABLE,
            "保存基盤へ接続できませんでした。時間をおいてお試しください。",
        ),
    }
}

#[cfg(test)]
mod route_tests {
    use super::*;
    use std::sync::Mutex as StdMutex;

    use axum::body::Body;
    use axum::http::{header, Request};
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine;
    use hmac::{Hmac, Mac};
    use serde_json::json;
    use sha2::Sha256;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tower::ServiceExt;

    use crate::config::Config;

    const KEY: &str = "test-api-key";

    fn sign(payload_json: &str) -> String {
        let body = URL_SAFE_NO_PAD.encode(payload_json.as_bytes());
        let mut mac = <Hmac<Sha256>>::new_from_slice(KEY.as_bytes()).unwrap();
        mac.update(format!("v1.{body}").as_bytes());
        let sig = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
        format!("v1.{body}.{sig}")
    }

    fn token(exp: i64) -> String {
        sign(&format!(
            r#"{{"u":123456789012345678,"p":"emoji","g":987654321098765432,"c":111222333444555666,"j":"job-abcdef","exp":{exp}}}"#
        ))
    }

    fn multipart(token: &str, meta: &str, file: &[u8]) -> (String, Vec<u8>) {
        let boundary = "TESTBOUNDARY";
        let mut body = Vec::new();
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"token\"\r\n\r\n{token}\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"meta\"\r\n\r\n{meta}\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(
            format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"result.png\"\r\nContent-Type: image/png\r\n\r\n")
                .as_bytes(),
        );
        body.extend_from_slice(file);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        (format!("multipart/form-data; boundary={boundary}"), body)
    }

    const PNG_BYTES: &[u8] = &[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 1, 2, 3];
    const META: &str = r#"{"format":"PNG","filename":"emoji.png","width":128,"height":128,"inBytes":2048,"inWidth":640,"inHeight":480,"notes":[]}"#;

    async fn post(
        app: axum::Router,
        content_type: String,
        body: Vec<u8>,
    ) -> (StatusCode, serde_json::Value) {
        let response = app
            .oneshot(
                Request::post("/api/bgcut/result")
                    .header(header::CONTENT_TYPE, content_type)
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, serde_json::from_slice(&bytes).unwrap())
    }

    fn key_config() -> Config {
        Config::from_pairs([("BOT_API_KEY", KEY), ("AGOBOT_WEB_STATIC_DIR", "/tmp")])
    }

    #[tokio::test]
    async fn unconfigured_without_api_key() {
        let app = crate::app(Config::from_pairs([("AGOBOT_WEB_STATIC_DIR", "/tmp")]));
        let (ct, body) = multipart(&token(4_000_000_000), META, PNG_BYTES);
        let (status, value) = post(app, ct, body).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(value["error"], json!("この環境では利用できません。"));
    }

    #[tokio::test]
    async fn invalid_and_expired_tokens() {
        let app = crate::app(key_config());
        let (ct, body) = multipart("v1.bad.token", META, PNG_BYTES);
        let (status, value) = post(app.clone(), ct, body).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(value["error"], json!("リンクが正しくありません。"));

        let (ct, body) = multipart(&token(1000), META, PNG_BYTES);
        let (status, value) = post(app, ct, body).await;
        assert_eq!(status, StatusCode::GONE);
        assert_eq!(value["error"], json!("リンクの有効期限が切れています。"));
    }

    #[tokio::test]
    async fn size_meta_and_magic_errors() {
        let app = crate::app(key_config());
        // サイズ超過（512KiB）。
        let big = vec![0u8; MAX_RESULT_BYTES + 1];
        let (ct, body) = multipart(&token(4_000_000_000), META, &big);
        let (status, _) = post(app.clone(), ct, body).await;
        assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
        // meta が JSON でない。
        let (ct, body) = multipart(&token(4_000_000_000), "not-json", PNG_BYTES);
        let (status, value) = post(app.clone(), ct, body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(value["error"], json!("結果情報の形式が正しくありません。"));
        // 申告 PNG に対して GIF バイト列。
        let (ct, body) = multipart(&token(4_000_000_000), META, b"GIF89a......");
        let (status, value) = post(app, ct, body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(
            value["error"],
            json!("結果ファイルの形式が申告と一致しません。")
        );
    }

    /// 127.0.0.1 のモック Bot API。select は existing の有無で応答を変え、
    /// 受け取ったリクエストボディを captured に残す。
    async fn spawn_mock_bot_api(existing: bool, captured: Arc<StdMutex<Vec<String>>>) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    break;
                };
                let captured = captured.clone();
                tokio::spawn(async move {
                    let mut buf = Vec::new();
                    let mut chunk = [0u8; 16384];
                    let header_end = loop {
                        let n = socket.read(&mut chunk).await.unwrap_or(0);
                        if n == 0 {
                            return;
                        }
                        buf.extend_from_slice(&chunk[..n]);
                        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                            break pos + 4;
                        }
                    };
                    let headers = String::from_utf8_lossy(&buf[..header_end]).to_lowercase();
                    let content_length: usize = headers
                        .lines()
                        .find_map(|l| l.strip_prefix("content-length:"))
                        .and_then(|v| v.trim().parse().ok())
                        .unwrap_or(0);
                    while buf.len() < header_end + content_length {
                        let n = socket.read(&mut chunk).await.unwrap_or(0);
                        if n == 0 {
                            break;
                        }
                        buf.extend_from_slice(&chunk[..n]);
                    }
                    let body =
                        String::from_utf8_lossy(&buf[header_end..header_end + content_length])
                            .to_string();
                    captured.lock().unwrap().push(body.clone());
                    let data = if body.contains("\"action\":\"select\"") && existing {
                        r#"{"data":[{"key":"job-abcdef","value":{"status":"pending"}}]}"#
                    } else {
                        r#"{"data":[]}"#
                    };
                    let response = format!(
                        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                        data.len(),
                        data
                    );
                    socket.write_all(response.as_bytes()).await.ok();
                });
            }
        });
        format!("http://{addr}")
    }

    fn mock_config(base_url: &str) -> Config {
        Config::from_pairs([
            ("BOT_API_BASE_URL", base_url),
            ("BOT_API_KEY", KEY),
            ("AGOBOT_WEB_STATIC_DIR", "/tmp"),
        ])
    }

    #[tokio::test]
    async fn success_saves_record_with_raw_int_ids() {
        let captured = Arc::new(StdMutex::new(Vec::new()));
        let base = spawn_mock_bot_api(false, captured.clone()).await;
        let app = crate::app(mock_config(&base));
        let (ct, body) = multipart(&token(4_000_000_000), META, PNG_BYTES);
        let (status, value) = post(app, ct, body).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value, json!({ "ok": true }));
        let requests = captured.lock().unwrap();
        assert_eq!(requests.len(), 2, "{requests:?}");
        let upsert = &requests[1];
        assert!(upsert.contains("\"action\":\"upsert\""), "{upsert}");
        assert!(
            upsert.contains("\"namespace\":\"bgcut_results\""),
            "{upsert}"
        );
        // 番兵文字列が境界で生の JSON 数値に戻っている。
        assert!(
            upsert.contains("\"user_id\":123456789012345678"),
            "{upsert}"
        );
        assert!(upsert.contains("\"status\":\"pending\""), "{upsert}");
    }

    #[tokio::test]
    async fn duplicate_job_is_conflict() {
        let captured = Arc::new(StdMutex::new(Vec::new()));
        let base = spawn_mock_bot_api(true, captured.clone()).await;
        let app = crate::app(mock_config(&base));
        let (ct, body) = multipart(&token(4_000_000_000), META, PNG_BYTES);
        let (status, value) = post(app, ct, body).await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(value["error"], json!("このリンクでは既に投稿済みです。"));
        // upsert は走らない。
        assert_eq!(captured.lock().unwrap().len(), 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn magic_checks() {
        let png = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00];
        assert!(has_expected_magic(&png, "PNG"));
        assert!(!has_expected_magic(&png, "GIF"));
        assert!(has_expected_magic(b"GIF89a....", "GIF"));
        // PNG 以外の申告は原本どおり GIF として照合される。
        assert!(has_expected_magic(b"GIF87a", "WEBP"));
        assert!(!has_expected_magic(b"GIF8", "PNG"));
        assert!(!has_expected_magic(&[], "GIF"));
    }
}
