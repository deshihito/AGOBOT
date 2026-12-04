//! Google OAuth API（原本: deshihito/BOT web/app/api/auth/google/authorize/route.ts
//! ＋ app/api/auth/google/callback/route.ts、lib/auth.ts の該当部）。
//!
//! - GET /api/auth/google/authorize: Google OAuth 開始
//! - GET /api/auth/google/callback:  Google OAuth コールバック
//!
//! Discord 版（api/auth_routes.rs）のパターンを踏襲する。Google ログインでは
//! ダッシュボード用セッションレコード（Discord トークン前提）は作らず、
//! 署名付き Cookie のセッションだけで識別する（原本どおり）。

use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::Response;
use serde_json::Value;

use crate::api::request::{
    append_set_cookie, form_urlencode, redirect_response, request_is_secure, request_url,
};
use crate::auth::session::{
    canonical_authorize_redirect, create_session, parse_url, public_origin, read_cookie,
    resolve_oauth_next, session_cookie_options, set_cookie_header, state_cookie_options,
    AuthProvider, DiscordUser, GOOGLE_STATE_COOKIE, OAUTH_NEXT_COOKIE, SESSION_COOKIE,
    SESSION_MAX_AGE, STATE_MAX_AGE,
};
use crate::auth::web_sessions::random_hex;
use crate::config::Config;
use crate::db::bot_api::unix_ms_now;
use crate::AppState;

// ---------------------------------------------------------------- authorize

/// Google 認可 URL の組み立て（原本 authorize/route.ts）。
/// スコープは識別子・名前・アイコン程度の最小限（openid profile email）。
pub fn build_google_authorize_url(client_id: &str, redirect_uri: &str, state: &str) -> String {
    let params = [
        ("client_id", client_id),
        ("redirect_uri", redirect_uri),
        ("response_type", "code"),
        ("scope", "openid profile email"),
        ("state", state),
    ];
    let query = params
        .iter()
        .map(|(k, v)| format!("{k}={}", form_urlencode(v)))
        .collect::<Vec<_>>()
        .join("&");
    format!("https://accounts.google.com/o/oauth2/v2/auth?{query}")
}

pub async fn google_authorize(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    uri: Uri,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let config = &state.config;
    let url = request_url(&headers, &uri);
    let origin = public_origin(config.discord_redirect_uri.as_deref(), &url);
    let (Some(client_id), Some(redirect_uri)) = (
        config.google_client_id.as_deref(),
        config.google_redirect_uri.as_deref(),
    ) else {
        return redirect_response(
            &format!("{origin}/login?error=google_not_configured"),
            StatusCode::TEMPORARY_REDIRECT,
        );
    };
    if !config.is_google_configured() {
        return redirect_response(
            &format!("{origin}/login?error=google_not_configured"),
            StatusCode::TEMPORARY_REDIRECT,
        );
    }

    // 別ホスト（専用サブドメイン等）から始まった場合は正規ホストへ寄せる。
    let forwarded_host = headers
        .get("x-forwarded-host")
        .and_then(|v| v.to_str().ok());
    if let Some(canonical) = canonical_authorize_redirect(
        forwarded_host,
        &url,
        "/api/auth/google/authorize",
        Some(redirect_uri),
    ) {
        return redirect_response(&canonical, StatusCode::TEMPORARY_REDIRECT);
    }

    // ログイン後に戻る先（同一サイト内のパスだけ許可）。未指定は One Prompter へ。
    let next = resolve_oauth_next(params.get("next").map(String::as_str), "/one-prompter");
    let oauth_state = random_hex(24).unwrap_or_default();
    let secure = request_is_secure(&headers, &uri);
    let options = state_cookie_options(secure, STATE_MAX_AGE);
    let mut response = redirect_response(
        &build_google_authorize_url(client_id, redirect_uri, &oauth_state),
        StatusCode::TEMPORARY_REDIRECT,
    );
    append_set_cookie(
        &mut response,
        set_cookie_header(GOOGLE_STATE_COOKIE, &oauth_state, &options),
    );
    append_set_cookie(
        &mut response,
        set_cookie_header(OAUTH_NEXT_COOKIE, &next, &options),
    );
    response
}

// ---------------------------------------------------------------- callback

/// 着地先 URL の基点（原本 callback の googleOrigin）。
/// 登録済み redirect_uri（Google 側）のオリジンを正とし、不正なら
/// 共通の publicOrigin に倒す。
pub fn google_origin(config: &Config, request_url: &str) -> String {
    if let Some(redirect_uri) = config.google_redirect_uri.as_deref() {
        if let Some(parsed) = parse_url(redirect_uri) {
            return parsed.origin();
        }
    }
    public_origin(config.discord_redirect_uri.as_deref(), request_url)
}

/// トークン交換フォームの組み立て（原本 callback の URLSearchParams）。
pub fn build_google_token_form(
    client_id: &str,
    client_secret: &str,
    code: &str,
    redirect_uri: &str,
) -> Vec<(String, String)> {
    [
        ("client_id", client_id),
        ("client_secret", client_secret),
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", redirect_uri),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect()
}

/// トークン応答から access_token を取り出す（原本: 無ければ例外）。
pub fn parse_google_access_token(token: &Value) -> Option<String> {
    token
        .get("access_token")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// userinfo 応答（原本の { sub, name, email, picture }）。
#[derive(Debug, Clone, PartialEq)]
pub struct GoogleUserInfo {
    pub sub: String,
    pub name: Option<String>,
    pub email: Option<String>,
    pub picture: Option<String>,
}

/// userinfo 応答のパース＋セッション用ユーザーへの変換（原本 callback）。
/// sub は数字文字列の識別子。セッション側の ID 検証（数字のみ）と
/// 揃わない形は弾く。
pub fn parse_google_userinfo(user: &Value) -> Option<GoogleUserInfo> {
    let sub = user.get("sub").and_then(|v| v.as_str())?;
    if sub.is_empty() || !sub.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let get = |name: &str| user.get(name).and_then(|v| v.as_str()).map(str::to_string);
    Some(GoogleUserInfo {
        sub: sub.to_string(),
        name: get("name"),
        email: get("email"),
        picture: get("picture"),
    })
}

/// 原本の sessionUser 組み立て。
/// username は name → email の @ 前 → "Google" の順。
/// avatar にはプロフィール画像の完全な URL を入れる。
pub fn build_google_session_user(info: &GoogleUserInfo) -> DiscordUser {
    let username = info
        .name
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| {
            info.email
                .as_deref()
                .and_then(|email| email.split('@').next())
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        })
        .unwrap_or_else(|| "Google".to_string());
    let avatar = info
        .picture
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    DiscordUser {
        id: info.sub.clone(),
        username,
        avatar: Some(avatar),
        provider: Some(AuthProvider::Google),
    }
}

pub async fn google_callback(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    uri: Uri,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let config = &state.config;
    let url = request_url(&headers, &uri);
    let cookie_header = headers.get("cookie").and_then(|v| v.to_str().ok());
    let expected_state = read_cookie(cookie_header, GOOGLE_STATE_COOKIE);
    // 認可開始時に保存した戻り先。未保存は One Prompter へ。
    let next = resolve_oauth_next(
        read_cookie(cookie_header, OAUTH_NEXT_COOKIE).as_deref(),
        "/one-prompter",
    );
    let secure = request_is_secure(&headers, &uri);
    // 失敗時も成功時も、state / next の Cookie は消して戻り先へ返す（原本 back）。
    let back = |state: &AppState, next: &str, secure: bool| -> Response {
        let url = request_url(&headers, &uri);
        let origin = google_origin(&state.config, &url);
        let mut response =
            redirect_response(&format!("{origin}{next}"), StatusCode::TEMPORARY_REDIRECT);
        append_set_cookie(
            &mut response,
            set_cookie_header(GOOGLE_STATE_COOKIE, "", &state_cookie_options(secure, 0)),
        );
        append_set_cookie(
            &mut response,
            set_cookie_header(OAUTH_NEXT_COOKIE, "", &state_cookie_options(secure, 0)),
        );
        response
    };

    let code = params.get("code");
    let oauth_state = params.get("state");
    let error = params.get("error");
    if error.is_some()
        || code.is_none()
        || oauth_state.is_none()
        || expected_state.is_none()
        || oauth_state != expected_state.as_ref()
    {
        return back(&state, &next, secure);
    }
    let code = code.unwrap();
    let (Some(client_id), Some(client_secret), Some(redirect_uri)) = (
        config.google_client_id.as_deref(),
        config.google_client_secret.as_deref(),
        config.google_redirect_uri.as_deref(),
    ) else {
        return back(&state, &next, secure);
    };
    if !config.is_google_configured() {
        return back(&state, &next, secure);
    }

    let session_user =
        match exchange_and_fetch_user(client_id, client_secret, redirect_uri, code).await {
            Ok(user) => user,
            Err(()) => return back(&state, &next, secure),
        };
    let origin = google_origin(config, &url);
    let mut response =
        redirect_response(&format!("{origin}{next}"), StatusCode::TEMPORARY_REDIRECT);
    match create_session(&session_user, None, config.session_secret(), unix_ms_now()) {
        Ok(value) => append_set_cookie(
            &mut response,
            set_cookie_header(
                SESSION_COOKIE,
                &value,
                &session_cookie_options(secure, SESSION_MAX_AGE),
            ),
        ),
        Err(_) => return back(&state, &next, secure),
    }
    append_set_cookie(
        &mut response,
        set_cookie_header(GOOGLE_STATE_COOKIE, "", &state_cookie_options(secure, 0)),
    );
    append_set_cookie(
        &mut response,
        set_cookie_header(OAUTH_NEXT_COOKIE, "", &state_cookie_options(secure, 0)),
    );
    response
}

/// コード交換→userinfo 取得（原本 callback の fetch 2段）。
async fn exchange_and_fetch_user(
    client_id: &str,
    client_secret: &str,
    redirect_uri: &str,
    code: &str,
) -> Result<DiscordUser, ()> {
    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|_| ())?;
    let token_response = http
        .post("https://oauth2.googleapis.com/token")
        .form(&build_google_token_form(
            client_id,
            client_secret,
            code,
            redirect_uri,
        ))
        .send()
        .await
        .map_err(|_| ())?;
    if !token_response.status().is_success() {
        return Err(());
    }
    let token: Value = token_response.json().await.map_err(|_| ())?;
    let access_token = parse_google_access_token(&token).ok_or(())?;

    let user_response = http
        .get("https://openidconnect.googleapis.com/v1/userinfo")
        .header(
            reqwest::header::AUTHORIZATION,
            format!("Bearer {access_token}"),
        )
        .send()
        .await
        .map_err(|_| ())?;
    if !user_response.status().is_success() {
        return Err(());
    }
    let user: Value = user_response.json().await.map_err(|_| ())?;
    let info = parse_google_userinfo(&user).ok_or(())?;
    Ok(build_google_session_user(&info))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{header, Request};
    use serde_json::json;
    use tower::ServiceExt;

    fn google_config() -> Config {
        Config::from_pairs([
            ("GOOGLE_CLIENT_ID", "gid"),
            ("GOOGLE_CLIENT_SECRET", "gsecret"),
            ("DISCORD_SESSION_SECRET", "ssecret"),
            (
                "GOOGLE_REDIRECT_URI",
                "https://agobot.app/api/auth/google/callback",
            ),
            ("AGOBOT_WEB_STATIC_DIR", "/tmp"),
        ])
    }

    fn set_cookies(response: &Response) -> Vec<String> {
        response
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .map(|v| v.to_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn authorize_url_shape() {
        let url = build_google_authorize_url(
            "gid",
            "https://agobot.app/api/auth/google/callback",
            "state123",
        );
        assert_eq!(
            url,
            "https://accounts.google.com/o/oauth2/v2/auth?client_id=gid&redirect_uri=https%3A%2F%2Fagobot.app%2Fapi%2Fauth%2Fgoogle%2Fcallback&response_type=code&scope=openid+profile+email&state=state123"
        );
    }

    #[test]
    fn token_form_and_access_token_parse() {
        let form = build_google_token_form("gid", "gsecret", "code1", "https://example/cb");
        assert_eq!(
            form,
            vec![
                ("client_id".to_string(), "gid".to_string()),
                ("client_secret".to_string(), "gsecret".to_string()),
                ("grant_type".to_string(), "authorization_code".to_string()),
                ("code".to_string(), "code1".to_string()),
                ("redirect_uri".to_string(), "https://example/cb".to_string()),
            ]
        );
        assert_eq!(
            parse_google_access_token(&json!({ "access_token": "tok" })).as_deref(),
            Some("tok")
        );
        assert_eq!(parse_google_access_token(&json!({})), None);
        assert_eq!(
            parse_google_access_token(&json!({ "access_token": "" })),
            None
        );
    }

    #[test]
    fn userinfo_parse_and_session_user() {
        let info = parse_google_userinfo(&json!({
            "sub": "1234567890", "name": "Ago User", "email": "ago@example.com",
            "picture": "https://lh3.example/photo"
        }))
        .unwrap();
        let user = build_google_session_user(&info);
        assert_eq!(user.id, "1234567890");
        assert_eq!(user.username, "Ago User");
        assert_eq!(
            user.avatar,
            Some(Some("https://lh3.example/photo".to_string()))
        );
        assert_eq!(user.provider, Some(AuthProvider::Google));

        // name が無ければ email の @ 前、それも無ければ "Google"。
        let info =
            parse_google_userinfo(&json!({ "sub": "42", "email": "taro@example.com" })).unwrap();
        assert_eq!(build_google_session_user(&info).username, "taro");
        let info = parse_google_userinfo(&json!({ "sub": "42" })).unwrap();
        let user = build_google_session_user(&info);
        assert_eq!(user.username, "Google");
        assert_eq!(user.avatar, Some(None));

        // sub が数字でなければ弾く。
        assert!(parse_google_userinfo(&json!({ "sub": "abc" })).is_none());
        assert!(parse_google_userinfo(&json!({})).is_none());
    }

    #[test]
    fn google_origin_prefers_google_redirect_uri() {
        let config = google_config();
        assert_eq!(
            google_origin(&config, "http://localhost:3000/api/auth/google/callback"),
            "https://agobot.app"
        );
        // redirect_uri が URL として不正なら publicOrigin（Discord 側→リクエスト）に倒す。
        let config = Config::from_pairs([
            ("GOOGLE_REDIRECT_URI", "not a url"),
            ("AGOBOT_WEB_STATIC_DIR", "/tmp"),
        ]);
        assert_eq!(
            google_origin(&config, "http://localhost:3000/x"),
            "http://localhost:3000"
        );
    }

    #[tokio::test]
    async fn authorize_redirects_with_state_cookies() {
        let app = crate::app(google_config());
        let response = app
            .oneshot(
                Request::get("/api/auth/google/authorize")
                    .header("host", "agobot.app")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::TEMPORARY_REDIRECT);
        let location = response
            .headers()
            .get(header::LOCATION)
            .unwrap()
            .to_str()
            .unwrap();
        assert!(
            location.starts_with("https://accounts.google.com/o/oauth2/v2/auth?"),
            "{location}"
        );
        assert!(
            location.contains("scope=openid+profile+email"),
            "{location}"
        );
        let cookies = set_cookies(&response);
        assert!(
            cookies
                .iter()
                .any(|c| c.starts_with("ago_google_oauth_state=")),
            "{cookies:?}"
        );
        // next 未指定は /one-prompter。
        assert!(
            cookies
                .iter()
                .any(|c| c.starts_with("ago_oauth_next=/one-prompter")),
            "{cookies:?}"
        );
    }

    #[tokio::test]
    async fn authorize_not_configured_redirects_to_login_error() {
        let app = crate::app(Config::from_pairs([("AGOBOT_WEB_STATIC_DIR", "/tmp")]));
        let response = app
            .oneshot(
                Request::get("/api/auth/google/authorize")
                    .header("host", "example.test")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let location = response
            .headers()
            .get(header::LOCATION)
            .unwrap()
            .to_str()
            .unwrap();
        assert_eq!(
            location,
            "http://example.test/login?error=google_not_configured"
        );
    }

    #[tokio::test]
    async fn callback_state_mismatch_goes_back_and_clears_cookies() {
        let app = crate::app(google_config());
        let response = app
            .oneshot(
                Request::get("/api/auth/google/callback?code=x&state=bbb")
                    .header("host", "agobot.app")
                    .header(
                        "cookie",
                        "ago_google_oauth_state=aaa; ago_oauth_next=/one-prompter",
                    )
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::TEMPORARY_REDIRECT);
        let location = response
            .headers()
            .get(header::LOCATION)
            .unwrap()
            .to_str()
            .unwrap();
        // 着地先は Google redirect_uri のオリジン＋next。
        assert_eq!(location, "https://agobot.app/one-prompter");
        let cookies = set_cookies(&response);
        assert!(
            cookies
                .iter()
                .any(|c| c.starts_with("ago_google_oauth_state=;") && c.contains("Max-Age=0")),
            "{cookies:?}"
        );
        assert!(
            cookies
                .iter()
                .any(|c| c.starts_with("ago_oauth_next=;") && c.contains("Max-Age=0")),
            "{cookies:?}"
        );
    }
}
