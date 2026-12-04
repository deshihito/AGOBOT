//! 認証 API（原本: deshihito/BOT web/app/api/auth/ 配下）。
//!
//! - GET  /api/auth/discord/authorize: Discord OAuth 開始
//! - GET  /api/auth/discord/callback:  Discord OAuth コールバック
//! - GET  /api/auth/me:                 ヘッダー用のログイン中ユーザー情報
//! - POST /api/auth/logout:             ログアウト（サーバー側レコードも削除）
//!
//! Google OAuth（app/api/auth/google/）は本バッチの対象外。

use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::Response;
use serde_json::json;

use crate::api::request::{
    append_set_cookie, form_urlencode, redirect_response, request_is_secure, request_url,
};
use crate::api::respond;
use crate::auth::session::{
    create_session, public_origin, read_cookie, read_session_info, resolve_oauth_next,
    session_cookie_options, set_cookie_header, state_cookie_options, DiscordUser,
    OAUTH_NEXT_COOKIE, OAUTH_STATE_COOKIE, SESSION_COOKIE,
};
use crate::auth::web_sessions::{create_web_session, delete_web_session};
use crate::db::bot_api::unix_ms_now;
use crate::weblib::dashboard_core::user_avatar_url;
use crate::AppState;

const NO_STORE_FULL: &str = "no-store, max-age=0";

fn now_ms() -> i64 {
    unix_ms_now()
}

// ---------------------------------------------------------------- authorize

/// Discord 認可 URL の組み立て（原本 authorize/route.ts）。
pub fn build_discord_authorize_url(client_id: &str, redirect_uri: &str, state: &str) -> String {
    let params = [
        ("client_id", client_id),
        ("redirect_uri", redirect_uri),
        ("response_type", "code"),
        ("scope", "identify guilds"),
        ("state", state),
    ];
    let query = params
        .iter()
        .map(|(k, v)| format!("{k}={}", form_urlencode(v)))
        .collect::<Vec<_>>()
        .join("&");
    format!("https://discord.com/oauth2/authorize?{query}")
}

pub async fn discord_authorize(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    uri: Uri,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let config = &state.config;
    let url = request_url(&headers, &uri);
    let origin = public_origin(config.discord_redirect_uri.as_deref(), &url);
    let (Some(client_id), Some(redirect_uri)) = (
        config.discord_client_id.as_deref(),
        config.discord_redirect_uri.as_deref(),
    ) else {
        return redirect_response(
            &format!("{origin}/login?error=discord_not_configured"),
            StatusCode::TEMPORARY_REDIRECT,
        );
    };
    if !config.is_discord_configured() {
        return redirect_response(
            &format!("{origin}/login?error=discord_not_configured"),
            StatusCode::TEMPORARY_REDIRECT,
        );
    }

    // 別ホストから始まった場合は正規ホストへ寄せる。
    let forwarded_host = headers
        .get("x-forwarded-host")
        .and_then(|v| v.to_str().ok());
    if let Some(canonical) = crate::auth::session::canonical_authorize_redirect(
        forwarded_host,
        &url,
        "/api/auth/discord/authorize",
        Some(redirect_uri),
    ) {
        return redirect_response(&canonical, StatusCode::TEMPORARY_REDIRECT);
    }

    let next = resolve_oauth_next(params.get("next").map(String::as_str), "/dashboard");
    let oauth_state = crate::auth::web_sessions::random_hex(24).unwrap_or_default();
    let secure = request_is_secure(&headers, &uri);
    let options = state_cookie_options(secure, crate::auth::session::STATE_MAX_AGE);
    let mut response = redirect_response(
        &build_discord_authorize_url(client_id, redirect_uri, &oauth_state),
        StatusCode::TEMPORARY_REDIRECT,
    );
    append_set_cookie(
        &mut response,
        set_cookie_header(OAUTH_STATE_COOKIE, &oauth_state, &options),
    );
    append_set_cookie(
        &mut response,
        set_cookie_header(OAUTH_NEXT_COOKIE, &next, &options),
    );
    response
}

// ---------------------------------------------------------------- callback

/// 失敗時の戻り先（原本 callback の fail）。next が /dashboard のときだけ
/// /login?error=... に倒し、それ以外は戻り先へそのまま返す。
fn callback_fail(
    state: &AppState,
    headers: &HeaderMap,
    uri: &Uri,
    next: &str,
    code_name: &str,
) -> Response {
    let url = request_url(headers, uri);
    let origin = public_origin(state.config.discord_redirect_uri.as_deref(), &url);
    let target = if next == "/dashboard" {
        format!("/login?error={code_name}")
    } else {
        next.to_string()
    };
    let secure = request_is_secure(headers, uri);
    let mut response =
        redirect_response(&format!("{origin}{target}"), StatusCode::TEMPORARY_REDIRECT);
    append_set_cookie(
        &mut response,
        set_cookie_header(OAUTH_NEXT_COOKIE, "", &state_cookie_options(secure, 0)),
    );
    response
}

pub async fn discord_callback(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    uri: Uri,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let config = &state.config;
    let cookie_header = headers.get("cookie").and_then(|v| v.to_str().ok());
    let expected_state = read_cookie(cookie_header, OAUTH_STATE_COOKIE);
    let next = resolve_oauth_next(
        read_cookie(cookie_header, OAUTH_NEXT_COOKIE).as_deref(),
        "/dashboard",
    );
    let code = params.get("code");
    let oauth_state = params.get("state");
    let error = params.get("error");
    if error.is_some()
        || code.is_none()
        || oauth_state.is_none()
        || expected_state.is_none()
        || oauth_state != expected_state.as_ref()
    {
        return callback_fail(&state, &headers, &uri, &next, "discord_denied");
    }
    let code = code.unwrap();
    let (Some(client_id), Some(client_secret), Some(redirect_uri)) = (
        config.discord_client_id.as_deref(),
        config.discord_client_secret.as_deref(),
        config.discord_redirect_uri.as_deref(),
    ) else {
        return callback_fail(&state, &headers, &uri, &next, "discord_not_configured");
    };
    if !config.is_discord_configured() {
        return callback_fail(&state, &headers, &uri, &next, "discord_not_configured");
    }

    match exchange_and_fetch_user(client_id, client_secret, redirect_uri, code).await {
        Ok(fetched) => {
            let session_user = &fetched.user;
            // ダッシュボード用にサーバー側セッションレコードを作る
            // （失敗しても通常ログインは成立させる）。
            let sid = create_web_session(
                state.bot_api.as_ref(),
                &session_user.id,
                &session_user.username,
                session_user.avatar.as_ref().and_then(|a| a.as_deref()),
                &fetched.access_token,
                now_ms(),
            )
            .await;
            let url = request_url(&headers, &uri);
            let origin = public_origin(config.discord_redirect_uri.as_deref(), &url);
            let secure = request_is_secure(&headers, &uri);
            let mut response =
                redirect_response(&format!("{origin}{next}"), StatusCode::TEMPORARY_REDIRECT);
            match create_session(
                session_user,
                sid.as_deref(),
                config.session_secret(),
                now_ms(),
            ) {
                Ok(value) => append_set_cookie(
                    &mut response,
                    set_cookie_header(
                        SESSION_COOKIE,
                        &value,
                        &session_cookie_options(secure, crate::auth::session::SESSION_MAX_AGE),
                    ),
                ),
                Err(_) => {
                    return callback_fail(&state, &headers, &uri, &next, "discord_callback_failed")
                }
            }
            append_set_cookie(
                &mut response,
                set_cookie_header(OAUTH_STATE_COOKIE, "", &state_cookie_options(secure, 0)),
            );
            append_set_cookie(
                &mut response,
                set_cookie_header(OAUTH_NEXT_COOKIE, "", &state_cookie_options(secure, 0)),
            );
            response
        }
        Err(_) => callback_fail(&state, &headers, &uri, &next, "discord_callback_failed"),
    }
}

/// exchange の結果にアクセストークンを一時的に載せるための内部表現。
struct FetchedUser {
    user: DiscordUser,
    access_token: String,
}

/// コード交換→ユーザー取得（原本 callback の fetch 2段）。
/// 成功時はセッション用ユーザーとアクセストークンを返す。
async fn exchange_and_fetch_user(
    client_id: &str,
    client_secret: &str,
    redirect_uri: &str,
    code: &str,
) -> Result<FetchedUser, ()> {
    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|_| ())?;
    let token_response = http
        .post("https://discord.com/api/oauth2/token")
        .form(&[
            ("client_id", client_id),
            ("client_secret", client_secret),
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect_uri),
        ])
        .send()
        .await
        .map_err(|_| ())?;
    if !token_response.status().is_success() {
        return Err(());
    }
    let token: serde_json::Value = token_response.json().await.map_err(|_| ())?;
    let access_token = token
        .get("access_token")
        .and_then(|v| v.as_str())
        .ok_or(())?
        .to_string();

    let user_response = http
        .get("https://discord.com/api/users/@me")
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
    let user: serde_json::Value = user_response.json().await.map_err(|_| ())?;
    let id = user
        .get("id")
        .and_then(|v| v.as_str())
        .ok_or(())?
        .to_string();
    let username = user
        .get("global_name")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| user.get("username").and_then(|v| v.as_str()))
        .unwrap_or("Discord")
        .to_string();
    let avatar = match user.get("avatar") {
        Some(serde_json::Value::String(s)) if !s.is_empty() => Some(s.clone()),
        _ => None,
    };
    Ok(FetchedUser {
        user: DiscordUser {
            id,
            username,
            avatar: Some(avatar),
            provider: Some(crate::auth::session::AuthProvider::Discord),
        },
        access_token,
    })
}

// ---------------------------------------------------------------- me

pub async fn auth_me(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let cookie_header = headers.get("cookie").and_then(|v| v.to_str().ok());
    let session = read_session_info(
        read_cookie(cookie_header, SESSION_COOKIE).as_deref(),
        state.config.session_secret(),
        now_ms(),
    );
    let body = match session {
        None => json!({ "user": null }),
        Some(session) => {
            let avatar = session.avatar.as_deref();
            let avatar_url = match avatar {
                Some(a) if a.starts_with("http") => Some(a.to_string()),
                _ if session.provider == crate::auth::session::AuthProvider::Google => None,
                _ => Some(user_avatar_url(&session.id, avatar)),
            };
            json!({
                "user": {
                    "name": session.username,
                    "avatarUrl": avatar_url,
                }
            })
        }
    };
    let mut response = respond::ok_json(body);
    response.headers_mut().insert(
        axum::http::header::CACHE_CONTROL,
        NO_STORE_FULL.parse().unwrap(),
    );
    response
}

// ---------------------------------------------------------------- logout

pub async fn auth_logout(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    uri: Uri,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let cookie_header = headers.get("cookie").and_then(|v| v.to_str().ok());
    let session = read_session_info(
        read_cookie(cookie_header, SESSION_COOKIE).as_deref(),
        state.config.session_secret(),
        now_ms(),
    );
    if let Some(sid) = session.as_ref().and_then(|s| s.sid.as_deref()) {
        delete_web_session(state.bot_api.as_ref(), sid).await;
    }
    let next = resolve_oauth_next(params.get("next").map(String::as_str), "/");
    let url = request_url(&headers, &uri);
    let origin = public_origin(state.config.discord_redirect_uri.as_deref(), &url);
    let secure = request_is_secure(&headers, &uri);
    let mut response = redirect_response(&format!("{origin}{next}"), StatusCode::SEE_OTHER);
    append_set_cookie(
        &mut response,
        set_cookie_header(SESSION_COOKIE, "", &session_cookie_options(secure, 0)),
    );
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{header, Request};
    use tower::ServiceExt;

    use crate::auth::session::{create_session, AuthProvider};
    use crate::config::Config;

    fn discord_config() -> Config {
        Config::from_pairs([
            ("DISCORD_CLIENT_ID", "cid"),
            ("DISCORD_CLIENT_SECRET", "csecret"),
            ("DISCORD_SESSION_SECRET", "ssecret"),
            (
                "DISCORD_REDIRECT_URI",
                "https://agobot.app/api/auth/discord/callback",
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

    #[tokio::test]
    async fn authorize_redirects_to_discord_with_state_cookies() {
        let app = crate::app(discord_config());
        let response = app
            .oneshot(
                Request::get("/api/auth/discord/authorize?next=/one-prompter")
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
            location.starts_with("https://discord.com/oauth2/authorize?"),
            "{location}"
        );
        assert!(location.contains("client_id=cid"), "{location}");
        assert!(location.contains("scope=identify+guilds"), "{location}");
        assert!(location.contains("state="), "{location}");
        let cookies = set_cookies(&response);
        assert!(
            cookies
                .iter()
                .any(|c| c.starts_with("ago_discord_oauth_state=")),
            "{cookies:?}"
        );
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
                Request::get("/api/auth/discord/authorize")
                    .header("host", "example.test")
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
        assert_eq!(
            location,
            "http://example.test/login?error=discord_not_configured"
        );
    }

    #[tokio::test]
    async fn callback_denied_paths() {
        // パラメータ不足 → discord_denied（next=/dashboard なので /login へ）。
        let app = crate::app(discord_config());
        let response = app
            .clone()
            .oneshot(
                Request::get("/api/auth/discord/callback")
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
        assert_eq!(location, "https://agobot.app/login?error=discord_denied");

        // state 不一致 → discord_denied。
        let response = app
            .oneshot(
                Request::get("/api/auth/discord/callback?code=x&state=bbb")
                    .header("host", "agobot.app")
                    .header("cookie", "ago_discord_oauth_state=aaa")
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
        assert_eq!(location, "https://agobot.app/login?error=discord_denied");
    }

    #[tokio::test]
    async fn me_returns_null_or_user() {
        let app = crate::app(discord_config());
        let response = app
            .clone()
            .oneshot(Request::get("/api/auth/me").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get(header::CACHE_CONTROL).unwrap(),
            "no-store, max-age=0"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(value, json!({ "user": null }));

        // セッション Cookie あり。
        let cookie = create_session(
            &DiscordUser {
                id: "123456789012345678".to_string(),
                username: "ago".to_string(),
                avatar: Some(Some("hash1".to_string())),
                provider: Some(AuthProvider::Discord),
            },
            None,
            "ssecret",
            unix_ms_now(),
        )
        .unwrap();
        let response = app
            .oneshot(
                Request::get("/api/auth/me")
                    .header("cookie", format!("ago_session={cookie}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(
            value,
            json!({
                "user": {
                    "name": "ago",
                    "avatarUrl": "https://cdn.discordapp.com/avatars/123456789012345678/hash1.png?size=64",
                }
            })
        );
    }

    #[tokio::test]
    async fn logout_clears_cookie_and_redirects_303() {
        let app = crate::app(discord_config());
        let response = app
            .clone()
            .oneshot(
                Request::post("/api/auth/logout?next=/dashboard")
                    .header("host", "agobot.app")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        let location = response
            .headers()
            .get(header::LOCATION)
            .unwrap()
            .to_str()
            .unwrap();
        assert_eq!(location, "https://agobot.app/dashboard");
        let cookies = set_cookies(&response);
        assert!(
            cookies
                .iter()
                .any(|c| c.starts_with("ago_session=;") && c.contains("Max-Age=0")),
            "{cookies:?}"
        );

        // 外部 URL の next は弾いて "/" へ。
        let response = app
            .oneshot(
                Request::post("/api/auth/logout?next=https://evil.example")
                    .header("host", "agobot.app")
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
        assert_eq!(location, "https://agobot.app/");
    }

    #[test]
    fn authorize_url_shape() {
        let url = build_discord_authorize_url(
            "cid",
            "https://agobot.app/api/auth/discord/callback",
            "state123",
        );
        assert_eq!(
            url,
            "https://discord.com/oauth2/authorize?client_id=cid&redirect_uri=https%3A%2F%2Fagobot.app%2Fapi%2Fauth%2Fdiscord%2Fcallback&response_type=code&scope=identify+guilds&state=state123"
        );
    }
}
