//! Coder 実行 API。
//!
//! 原本: deshihito/BOT web/app/api/coder/run/route.ts
//! （ユーザー取得は lib/auth.ts の getRequestUser）。
//!
//! ログイン必須。Origin チェックのうえ、HMAC-SHA256 署名つきで
//! BOT_CODER_BASE_URL の /internal/coder/run へ転送する。
//! 署名は `POST\n/internal/coder/run\n{timestamp}\n{nonce}\n{bodyHash}` の
//! HMAC-SHA256（鍵は CODER_SERVICE_SHARED_SECRET）、bodyHash は payload の
//! SHA-256 hex。

use std::sync::Arc;
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::Response;
use hmac::{Hmac, Mac};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::api::request::{header_str, request_url};
use crate::api::respond;
use crate::auth::session::{parse_url, read_cookie, read_session, SESSION_COOKIE};
use crate::auth::web_sessions::random_hex;
use crate::db::bot_api::unix_ms_now;
use crate::AppState;

type HmacSha256 = Hmac<Sha256>;

pub const CODER_PATH: &str = "/internal/coder/run";
/// 原本 route の maxDuration=300 に合わせた転送タイムアウト（AbortSignal 280 秒）。
const CODER_TIMEOUT: Duration = Duration::from_secs(280);

/// 原本 route 内の publicOrigin（このルート専用のローカル関数。
/// lib/auth.ts の publicOrigin とは違い、リクエストヘッダーから組み立てる）。
pub fn coder_public_origin(headers: &HeaderMap, uri: &Uri) -> String {
    let url = request_url(headers, uri);
    let parsed = parse_url(&url);
    let protocol = header_str(headers, "x-forwarded-proto")
        .map(|p| p.split(',').next().unwrap_or("").trim().to_string())
        .filter(|p| !p.is_empty())
        .unwrap_or_else(|| {
            parsed
                .as_ref()
                .map(|p| p.scheme.clone())
                .unwrap_or_default()
        });
    let host = header_str(headers, "x-forwarded-host")
        .map(|h| h.split(',').next().unwrap_or("").trim().to_string())
        .filter(|h| !h.is_empty())
        .or_else(|| header_str(headers, "host").map(str::to_string))
        .unwrap_or_else(|| parsed.map(|p| p.host).unwrap_or_default());
    format!("{protocol}://{host}")
}

/// 原本 coderEndpoint: BOT_CODER_BASE_URL に対して /internal/coder/run を
/// 絶対パスで解決する（ベース側のパスは捨てられる）。production では
/// https 以外を弾く。NODE_ENV は Config に無いため、判定は呼び出し側が
/// プロセス env から読んで渡す（原本も env 直読み）。
pub fn coder_endpoint(base_url: Option<&str>, is_production: bool) -> Option<String> {
    let base_url = base_url?;
    let parsed = parse_url(base_url)?;
    if parsed.scheme.is_empty() || parsed.host.is_empty() {
        return None;
    }
    if is_production && parsed.scheme != "https" {
        return None;
    }
    Some(format!("{}://{}{}", parsed.scheme, parsed.host, CODER_PATH))
}

/// 署名対象文字列（原本の HMAC 更新文字列）。
pub fn coder_signature_payload(timestamp: &str, nonce: &str, body_hash: &str) -> String {
    format!("POST\n{CODER_PATH}\n{timestamp}\n{nonce}\n{body_hash}")
}

/// payload の SHA-256 hex（原本 bodyHash）。
pub fn sha256_hex(text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    format!("{:x}", hasher.finalize())
}

/// HMAC-SHA256 署名（hex）。組み立てを純関数にしてテスト可能にする。
pub fn coder_signature(secret: &str, timestamp: &str, nonce: &str, payload: &str) -> String {
    let body_hash = sha256_hex(payload);
    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC は任意長の鍵を受け付ける");
    mac.update(coder_signature_payload(timestamp, nonce, &body_hash).as_bytes());
    mac.finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// 転送ペイロード（原本: JSON.stringify({ prompt, user })）。
/// user は getRequestUser（= readSession）の形 { id, username, avatar, provider }。
pub fn build_coder_payload(prompt: &str, user: &crate::auth::session::DiscordUser) -> String {
    let avatar = match &user.avatar {
        Some(Some(a)) => json!(a),
        _ => Value::Null,
    };
    let provider = user
        .provider
        .unwrap_or(crate::auth::session::AuthProvider::Discord)
        .as_str();
    json!({
        "prompt": prompt,
        "user": {
            "id": user.id,
            "username": user.username,
            "avatar": avatar,
            "provider": provider,
        },
    })
    .to_string()
}

/// 入力検証（原本: prompt は trim 後 1〜4000 字）。
pub fn validate_coder_prompt(body: &Value) -> Option<String> {
    let prompt = body.get("prompt")?.as_str()?.trim();
    if prompt.is_empty() || prompt.encode_utf16().count() > 4000 {
        return None;
    }
    Some(prompt.to_string())
}

/// 転送先応答のパース（原本: answer は trim 後非空の文字列のみ）。
pub fn parse_coder_answer(data: &Value) -> Option<String> {
    let answer = data.get("answer")?.as_str()?.trim();
    if answer.is_empty() {
        None
    } else {
        Some(answer.to_string())
    }
}

fn is_production_env() -> bool {
    std::env::var("NODE_ENV")
        .map(|v| v == "production")
        .unwrap_or(false)
}

pub async fn coder_run(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    uri: Uri,
    body: Bytes,
) -> Response {
    let config = &state.config;
    // 原本 getRequestUser: セッション Cookie が無ければ 401。
    let cookie_header = headers.get("cookie").and_then(|v| v.to_str().ok());
    let Some(user) = read_session(
        read_cookie(cookie_header, SESSION_COOKIE).as_deref(),
        config.session_secret(),
        unix_ms_now(),
    ) else {
        return respond::error_json(StatusCode::UNAUTHORIZED, "ログインしてください。");
    };

    if let Some(origin) = header_str(&headers, "origin") {
        if origin != coder_public_origin(&headers, &uri) {
            return respond::error_json(StatusCode::FORBIDDEN, "リクエストを確認できません。");
        }
    }

    let parsed: Value = match serde_json::from_slice(&body) {
        Ok(value) => value,
        Err(_) => return respond::error_json(StatusCode::BAD_REQUEST, "入力を確認できません。"),
    };
    let Some(prompt) = validate_coder_prompt(&parsed) else {
        return respond::error_json(StatusCode::BAD_REQUEST, "入力を確認してください。");
    };

    let endpoint = coder_endpoint(config.coder_base_url.as_deref(), is_production_env());
    let (Some(endpoint), Some(service_secret)) = (endpoint, config.coder_service_secret.as_deref())
    else {
        return respond::error_json(StatusCode::SERVICE_UNAVAILABLE, "利用できません。");
    };

    let payload = build_coder_payload(&prompt, &user);
    let timestamp = (unix_ms_now() / 1000).to_string();
    let nonce = random_hex(24).unwrap_or_default();
    let signature = coder_signature(service_secret, &timestamp, &nonce, &payload);

    let http = match reqwest::Client::builder().timeout(CODER_TIMEOUT).build() {
        Ok(http) => http,
        Err(_) => return respond::error_json(StatusCode::BAD_GATEWAY, "回答を取得できません。"),
    };
    let response = http
        .post(&endpoint)
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .header("X-AGO-Coder-Timestamp", &timestamp)
        .header("X-AGO-Coder-Nonce", &nonce)
        .header("X-AGO-Coder-Signature", &signature)
        .body(payload)
        .send()
        .await;
    let data: Value = match response {
        Ok(response) if response.status().is_success() => match response.json().await {
            Ok(data) => data,
            Err(_) => {
                return respond::error_json(StatusCode::BAD_GATEWAY, "回答を取得できません。")
            }
        },
        _ => return respond::error_json(StatusCode::BAD_GATEWAY, "回答を取得できません。"),
    };
    match parse_coder_answer(&data) {
        Some(answer) => respond::ok_json(json!({ "answer": answer })),
        None => respond::error_json(StatusCode::BAD_GATEWAY, "回答を取得できません。"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{header, Request};
    use tower::ServiceExt;

    use crate::auth::session::{create_session, AuthProvider, DiscordUser};
    use crate::config::Config;

    #[test]
    fn endpoint_resolution() {
        // 絶対パス解決: ベースのパスは捨てられ、オリジンだけが残る。
        assert_eq!(
            coder_endpoint(Some("https://coder.example:8443/base/path"), false).as_deref(),
            Some("https://coder.example:8443/internal/coder/run")
        );
        assert_eq!(
            coder_endpoint(Some("http://127.0.0.1:9000"), false).as_deref(),
            Some("http://127.0.0.1:9000/internal/coder/run")
        );
        // production では https 以外を弾く。
        assert_eq!(coder_endpoint(Some("http://127.0.0.1:9000"), true), None);
        assert!(coder_endpoint(Some("https://coder.example"), true).is_some());
        assert_eq!(coder_endpoint(None, false), None);
        assert_eq!(coder_endpoint(Some("not a url"), false), None);
    }

    #[test]
    fn signature_matches_manual_hmac() {
        // 既知の組み立て: bodyHash は payload の SHA-256、署名対象は改行区切り。
        let payload = "{\"prompt\":\"hi\"}";
        let body_hash = sha256_hex(payload);
        assert_eq!(
            body_hash,
            "14479f4e87d340fe0ca0d522d87a5b3a028ebb1af24fbb8d3ef4553044fc6db6"
        );
        let mut mac = HmacSha256::new_from_slice(b"shared-secret").unwrap();
        mac.update(
            format!("POST\n/internal/coder/run\n1700000000\nnonce123\n{body_hash}").as_bytes(),
        );
        let expected: String = mac
            .finalize()
            .into_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(
            coder_signature("shared-secret", "1700000000", "nonce123", payload),
            expected
        );
        assert_eq!(
            coder_signature_payload("1", "n", "h"),
            "POST\n/internal/coder/run\n1\nn\nh"
        );
    }

    #[test]
    fn payload_and_answer_shapes() {
        let user = DiscordUser {
            id: "42".to_string(),
            username: "ago".to_string(),
            avatar: Some(None),
            provider: Some(AuthProvider::Google),
        };
        let payload = build_coder_payload("  hi  ".trim(), &user);
        let value: Value = serde_json::from_str(&payload).unwrap();
        assert_eq!(
            value,
            json!({
                "prompt": "hi",
                "user": { "id": "42", "username": "ago", "avatar": null, "provider": "google" },
            })
        );
        assert_eq!(
            parse_coder_answer(&json!({ "answer": " 答え " })).as_deref(),
            Some("答え")
        );
        assert_eq!(parse_coder_answer(&json!({ "answer": "  " })), None);
        assert_eq!(parse_coder_answer(&json!({})), None);
        assert_eq!(
            validate_coder_prompt(&json!({ "prompt": " x " })).as_deref(),
            Some("x")
        );
        assert_eq!(validate_coder_prompt(&json!({ "prompt": "" })), None);
        assert_eq!(
            validate_coder_prompt(&json!({ "prompt": "a".repeat(4001) })),
            None
        );
        assert_eq!(validate_coder_prompt(&json!({ "prompt": 5 })), None);
    }

    #[test]
    fn public_origin_from_headers() {
        let mut headers = HeaderMap::new();
        headers.insert("host", "agobot.app".parse().unwrap());
        headers.insert("x-forwarded-proto", "https, http".parse().unwrap());
        headers.insert("x-forwarded-host", "one.agobot.app, other".parse().unwrap());
        let uri: Uri = "/api/coder/run".parse().unwrap();
        assert_eq!(
            coder_public_origin(&headers, &uri),
            "https://one.agobot.app"
        );
        // フォワードヘッダーが無ければ host ヘッダーと http。
        let mut headers = HeaderMap::new();
        headers.insert("host", "localhost:3000".parse().unwrap());
        assert_eq!(coder_public_origin(&headers, &uri), "http://localhost:3000");
    }

    fn coder_config() -> Config {
        Config::from_pairs([
            ("DISCORD_CLIENT_SECRET", "csecret"),
            ("BOT_CODER_BASE_URL", "https://coder.example"),
            ("CODER_SERVICE_SHARED_SECRET", "shared"),
            ("AGOBOT_WEB_STATIC_DIR", "/tmp"),
        ])
    }

    fn session_cookie() -> String {
        create_session(
            &DiscordUser {
                id: "42".to_string(),
                username: "ago".to_string(),
                avatar: Some(None),
                provider: Some(AuthProvider::Discord),
            },
            None,
            "csecret",
            unix_ms_now(),
        )
        .unwrap()
    }

    #[tokio::test]
    async fn requires_login_then_origin_then_input() {
        let app = crate::app(coder_config());
        // 未ログイン → 401。
        let response = app
            .clone()
            .oneshot(
                Request::post("/api/coder/run")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"prompt":"hi"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&body).unwrap(),
            json!({ "error": "ログインしてください。" })
        );

        // Origin 不一致 → 403。
        let response = app
            .clone()
            .oneshot(
                Request::post("/api/coder/run")
                    .header("host", "agobot.app")
                    .header("origin", "https://evil.example")
                    .header("cookie", format!("ago_session={}", session_cookie()))
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"prompt":"hi"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);

        // JSON でない → 400 入力を確認できません。
        let response = app
            .clone()
            .oneshot(
                Request::post("/api/coder/run")
                    .header("cookie", format!("ago_session={}", session_cookie()))
                    .header("content-type", "application/json")
                    .body(Body::from("not json"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&body).unwrap(),
            json!({ "error": "入力を確認できません。" })
        );

        // prompt 空 → 400 入力を確認してください。
        let response = app
            .oneshot(
                Request::post("/api/coder/run")
                    .header("cookie", format!("ago_session={}", session_cookie()))
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"prompt":"  "}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&body).unwrap(),
            json!({ "error": "入力を確認してください。" })
        );
    }

    #[tokio::test]
    async fn not_configured_is_503() {
        let config = Config::from_pairs([
            ("DISCORD_CLIENT_SECRET", "csecret"),
            ("AGOBOT_WEB_STATIC_DIR", "/tmp"),
        ]);
        let app = crate::app(config);
        let response = app
            .oneshot(
                Request::post("/api/coder/run")
                    .header("cookie", format!("ago_session={}", session_cookie()))
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"prompt":"hi"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&body).unwrap(),
            json!({ "error": "利用できません。" })
        );
        let _ = header::ORIGIN;
    }
}
