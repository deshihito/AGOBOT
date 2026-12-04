//! ゲーム用 Activity 認証 API。
//!
//! 原本:
//! - deshihito/BOT web/app/api/activity/games-auth/route.ts
//! - deshihito/BOT web/lib/activity-auth.ts（PKCE コード交換）
//! - deshihito/BOT web/lib/discord-activity.ts の buildDiscordIdentity /
//!   discordAvatarUrl
//!
//! ギルド/チャンネルに紐づくトークンは発行せず、コード交換と本人確認
//! （identify）だけを行う。あわせて通常の Web ログインと同じセッション
//! Cookie を張る（Activity 内でもセッション必須の画面を通すため）。

use std::sync::Arc;
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{header, HeaderMap, HeaderValue, StatusCode, Uri};
use axum::response::Response;
use serde_json::{json, Value};

use crate::api::request::{append_set_cookie, request_is_secure};
use crate::api::respond;
use crate::auth::session::{
    create_session, session_cookie_options, set_cookie_header, AuthProvider, DiscordUser,
    SESSION_COOKIE, SESSION_MAX_AGE,
};
use crate::auth::web_sessions::create_web_session;
use crate::db::bot_api::unix_ms_now;
use crate::AppState;

/// 原本 games-auth/route.ts の NO_STORE。
pub const NO_STORE_FULL: &str = "no-store, max-age=0";

fn no_store_json(status: StatusCode, value: Value) -> Response {
    let mut response = respond::json_with_status(status, value);
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static(NO_STORE_FULL),
    );
    response
}

fn error(status: StatusCode, message: &str) -> Response {
    no_store_json(status, json!({ "error": message }))
}

// ---------------------------------------------------------- discord-activity
// 原本: lib/discord-activity.ts

/// Discord のアバター CDN URL。ハッシュが無ければデフォルトアバター。
/// デフォルトアバターの番号は (user_id >> 22) % 6（新ユーザー名制の仕様）。
pub fn discord_avatar_url(user_id: &str, avatar_hash: Option<&str>) -> String {
    if let Some(hash) = avatar_hash {
        return format!("https://cdn.discordapp.com/avatars/{user_id}/{hash}.png?size=64");
    }
    let index = user_id.parse::<u128>().map(|n| (n >> 22) % 6).unwrap_or(0);
    format!("https://cdn.discordapp.com/embed/avatars/{index}.png")
}

/// オンライン対戦で使う Discord 本人の表示情報（原本 DiscordIdentity）。
#[derive(Debug, Clone, PartialEq)]
pub struct DiscordIdentity {
    pub id: String,
    /// 表示名（global_name 優先、2〜24文字に丸める）。
    pub name: String,
    pub avatar_url: String,
}

impl DiscordIdentity {
    pub fn to_json(&self) -> Value {
        json!({ "id": self.id, "name": self.name, "avatarUrl": self.avatar_url })
    }
}

fn is_snowflake(value: &str) -> bool {
    !value.is_empty() && value.chars().count() <= 30 && value.bytes().all(|b| b.is_ascii_digit())
}

/// JS の String.length / slice（UTF-16 コードユニット単位）。
fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

fn truncate_utf16(text: &str, units: usize) -> String {
    let mut used = 0usize;
    let mut out = String::new();
    for ch in text.chars() {
        let len = ch.len_utf16();
        if used + len > units {
            break;
        }
        used += len;
        out.push(ch);
    }
    out
}

/// /users/@me 相当のユーザー表現（原本 DiscordOAuthUser）。
#[derive(Debug, Clone, PartialEq)]
pub struct DiscordOAuthUser {
    pub id: String,
    pub username: String,
    pub global_name: Option<String>,
    pub avatar: Option<String>,
}

/// 原本 buildDiscordIdentity。不正な形は None。
/// 名前はオンライン基盤の入力規則（2〜24文字）に合わせて丸める。
pub fn build_discord_identity(user: &DiscordOAuthUser) -> Option<DiscordIdentity> {
    if !is_snowflake(&user.id) {
        return None;
    }
    let username = user.username.trim();
    let global_name = user.global_name.as_deref().unwrap_or("").trim();
    let mut name = if utf16_len(global_name) >= 2 {
        global_name.to_string()
    } else {
        username.to_string()
    };
    if utf16_len(&name) > 24 {
        name = truncate_utf16(&name, 24);
    }
    if utf16_len(&name) < 2 {
        return None;
    }
    let avatar_hash = user.avatar.as_deref().filter(|s| !s.is_empty());
    Some(DiscordIdentity {
        id: user.id.clone(),
        name,
        avatar_url: discord_avatar_url(&user.id, avatar_hash),
    })
}

// ---------------------------------------------------------- activity-auth
// 原本: lib/activity-auth.ts

/// トークン交換フォームの組み立て（原本 exchangeDiscordActivityCode）。
pub fn build_activity_token_form(
    client_id: &str,
    client_secret: &str,
    code: &str,
    code_verifier: &str,
) -> Vec<(String, String)> {
    [
        ("client_id", client_id),
        ("client_secret", client_secret),
        ("grant_type", "authorization_code"),
        ("code", code),
        ("code_verifier", code_verifier),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect()
}

/// トークン応答から access_token を取り出す。
pub fn parse_activity_access_token(token: &Value) -> Option<String> {
    token
        .get("access_token")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// /users/@me 応答のパース（原本の検証: id は snowflake、username は文字列必須）。
pub fn parse_discord_oauth_user(user: &Value) -> Option<DiscordOAuthUser> {
    let id = user.get("id").and_then(|v| v.as_str())?;
    if !is_snowflake(id) {
        return None;
    }
    let username = user.get("username").and_then(|v| v.as_str())?;
    let get = |name: &str| user.get(name).and_then(|v| v.as_str()).map(str::to_string);
    Some(DiscordOAuthUser {
        id: id.to_string(),
        username: username.to_string(),
        global_name: get("global_name"),
        avatar: get("avatar"),
    })
}

/// Activity の OAuth コード交換（PKCE）＋ /users/@me 取得。
/// 失敗は Err（呼び出し側で HTTP 応答に変換する）。
#[allow(clippy::result_unit_err)]
pub async fn exchange_discord_activity_code(
    client_id: &str,
    client_secret: &str,
    code: &str,
    code_verifier: &str,
) -> Result<(String, DiscordOAuthUser), ()> {
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|_| ())?;
    let token_response = http
        .post("https://discord.com/api/oauth2/token")
        .header(
            reqwest::header::CONTENT_TYPE,
            "application/x-www-form-urlencoded",
        )
        .form(&build_activity_token_form(
            client_id,
            client_secret,
            code,
            code_verifier,
        ))
        .send()
        .await
        .map_err(|_| ())?;
    if !token_response.status().is_success() {
        return Err(());
    }
    let token: Value = token_response.json().await.map_err(|_| ())?;
    let access_token = parse_activity_access_token(&token).ok_or(())?;

    let user_response = http
        .get("https://discord.com/api/v10/users/@me")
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
    let user = parse_discord_oauth_user(&user).ok_or(())?;
    Ok((access_token, user))
}

// ---------------------------------------------------------- route

/// PKCE verifier の形式（原本 PKCE_VERIFIER）。
pub fn is_valid_pkce_verifier(value: &str) -> bool {
    (43..=128).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'~' | b'-'))
}

/// リクエストボディの検証（原本 route の code / codeVerifier チェック）。
/// code は 1〜4096 字（JS の length = UTF-16 コードユニット）。
pub fn validate_games_auth_body(body: &Value) -> Option<(String, String)> {
    if !body.is_object() {
        return None;
    }
    let code = body.get("code")?.as_str()?;
    let code_len = utf16_len(code);
    if !(1..=4096).contains(&code_len) {
        return None;
    }
    let verifier = body.get("codeVerifier")?.as_str()?;
    if !is_valid_pkce_verifier(verifier) {
        return None;
    }
    Some((code.to_string(), verifier.to_string()))
}

pub async fn games_auth(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    uri: Uri,
    body: Bytes,
) -> Response {
    let config = &state.config;
    let (Some(client_id), Some(client_secret)) = (
        config.discord_client_id.as_deref(),
        config.discord_client_secret.as_deref(),
    ) else {
        return error(StatusCode::SERVICE_UNAVAILABLE, "activity_not_configured");
    };

    let parsed: Value = match serde_json::from_slice(&body) {
        Ok(value) => value,
        Err(_) => return error(StatusCode::BAD_REQUEST, "invalid_request"),
    };
    let Some((code, code_verifier)) = validate_games_auth_body(&parsed) else {
        return error(StatusCode::BAD_REQUEST, "invalid_request");
    };

    let (access_token, user) =
        match exchange_discord_activity_code(client_id, client_secret, &code, &code_verifier).await
        {
            Ok(result) => result,
            Err(()) => return error(StatusCode::BAD_GATEWAY, "authorization_unavailable"),
        };
    let Some(identity) = build_discord_identity(&user) else {
        return error(StatusCode::UNAUTHORIZED, "authorization_failed");
    };
    // 通常ログイン（OAuth コールバック）と同じ形でセッションを張る。
    let session_username = user
        .global_name
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or(&user.username);
    let session_user = DiscordUser {
        id: user.id.clone(),
        username: if session_username.is_empty() {
            "Discord".to_string()
        } else {
            session_username.to_string()
        },
        avatar: Some(user.avatar.clone().filter(|s| !s.is_empty())),
        provider: Some(AuthProvider::Discord),
    };
    let sid = create_web_session(
        state.bot_api.as_ref(),
        &session_user.id,
        &session_user.username,
        session_user.avatar.as_ref().and_then(|a| a.as_deref()),
        &access_token,
        unix_ms_now(),
    )
    .await;
    let mut response = no_store_json(
        StatusCode::OK,
        json!({ "accessToken": access_token, "user": identity.to_json() }),
    );
    match create_session(
        &session_user,
        sid.as_deref(),
        config.session_secret(),
        unix_ms_now(),
    ) {
        Ok(value) => {
            let secure = request_is_secure(&headers, &uri);
            append_set_cookie(
                &mut response,
                set_cookie_header(
                    SESSION_COOKIE,
                    &value,
                    &session_cookie_options(secure, SESSION_MAX_AGE),
                ),
            );
            response
        }
        // 原本は createSession の例外も catch して 502 に倒す。
        Err(_) => error(StatusCode::BAD_GATEWAY, "authorization_unavailable"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;

    use crate::config::Config;

    #[test]
    fn pkce_verifier_validation() {
        assert!(is_valid_pkce_verifier(&"a".repeat(43)));
        assert!(is_valid_pkce_verifier(&"A0._~-".repeat(20)));
        assert!(!is_valid_pkce_verifier(&"a".repeat(42)));
        assert!(!is_valid_pkce_verifier(&"a".repeat(129)));
        assert!(!is_valid_pkce_verifier(&format!("{}+", "a".repeat(42))));
    }

    #[test]
    fn body_validation() {
        let ok = json!({ "code": "c", "codeVerifier": "v".repeat(43) });
        assert_eq!(
            validate_games_auth_body(&ok),
            Some(("c".to_string(), "v".repeat(43)))
        );
        assert_eq!(
            validate_games_auth_body(&json!({ "code": "", "codeVerifier": "v".repeat(43) })),
            None
        );
        assert_eq!(validate_games_auth_body(&json!({ "code": "c" })), None);
        assert_eq!(validate_games_auth_body(&json!(["x"])), None);
        assert_eq!(validate_games_auth_body(&json!(null)), None);
    }

    #[test]
    fn token_form_and_user_parse() {
        let form = build_activity_token_form("cid", "cs", "code", "verifier");
        assert_eq!(
            form[2],
            ("grant_type".to_string(), "authorization_code".to_string())
        );
        assert_eq!(
            form[4],
            ("code_verifier".to_string(), "verifier".to_string())
        );
        assert_eq!(
            parse_activity_access_token(&json!({ "access_token": "t" })).as_deref(),
            Some("t")
        );
        assert_eq!(parse_activity_access_token(&json!({})), None);

        let user = parse_discord_oauth_user(&json!({
            "id": "123456789012345678", "username": "ago", "global_name": "Ago", "avatar": "hash"
        }))
        .unwrap();
        assert_eq!(user.global_name.as_deref(), Some("Ago"));
        // id が snowflake でない・username が無いものは弾く。
        assert!(parse_discord_oauth_user(&json!({ "id": "abc", "username": "x" })).is_none());
        assert!(parse_discord_oauth_user(&json!({ "id": "123" })).is_none());
        // global_name / avatar が文字列でなければ null 扱い。
        let user = parse_discord_oauth_user(&json!({
            "id": "123", "username": "x", "global_name": 5, "avatar": null
        }))
        .unwrap();
        assert_eq!(user.global_name, None);
        assert_eq!(user.avatar, None);
    }

    #[test]
    fn identity_building() {
        let user = DiscordOAuthUser {
            id: "123456789012345678".to_string(),
            username: "ago".to_string(),
            global_name: Some("Ago San".to_string()),
            avatar: Some("hash1".to_string()),
        };
        let identity = build_discord_identity(&user).unwrap();
        assert_eq!(identity.name, "Ago San");
        assert_eq!(
            identity.avatar_url,
            "https://cdn.discordapp.com/avatars/123456789012345678/hash1.png?size=64"
        );
        // global_name が短すぎれば username、どちらも2文字未満なら None。
        let mut user2 = user.clone();
        user2.global_name = Some("あ".to_string());
        assert_eq!(build_discord_identity(&user2).unwrap().name, "ago");
        user2.username = "x".to_string();
        user2.global_name = None;
        assert!(build_discord_identity(&user2).is_none());
        // 長い名前は24文字に丸める。
        let mut user3 = user.clone();
        user3.global_name = Some("abcdefghijklmnopqrstuvwxyz0123".to_string());
        assert_eq!(
            build_discord_identity(&user3).unwrap().name.chars().count(),
            24
        );
        // 不正な id は None。
        let mut user4 = user.clone();
        user4.id = "not-a-snowflake".to_string();
        assert!(build_discord_identity(&user4).is_none());
    }

    #[test]
    fn avatar_url_default_index() {
        // (123456789012345678 >> 22) % 6 = 0
        assert_eq!(
            discord_avatar_url("123456789012345678", None),
            "https://cdn.discordapp.com/embed/avatars/0.png"
        );
        assert_eq!(
            discord_avatar_url("0", None),
            "https://cdn.discordapp.com/embed/avatars/0.png"
        );
    }

    #[tokio::test]
    async fn not_configured_is_503_no_store() {
        let app = crate::app(Config::from_pairs([("AGOBOT_WEB_STATIC_DIR", "/tmp")]));
        let response = app
            .oneshot(
                Request::post("/api/activity/games-auth")
                    .header("content-type", "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(
            response.headers().get(header::CACHE_CONTROL).unwrap(),
            "no-store, max-age=0"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let value: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(value, json!({ "error": "activity_not_configured" }));
    }

    #[tokio::test]
    async fn invalid_body_is_400() {
        let config = Config::from_pairs([
            ("DISCORD_CLIENT_ID", "cid"),
            ("DISCORD_CLIENT_SECRET", "cs"),
            ("AGOBOT_WEB_STATIC_DIR", "/tmp"),
        ]);
        let app = crate::app(config);
        for body_text in ["not json", "{}", r#"{"code":"c","codeVerifier":"short"}"#] {
            let response = app
                .clone()
                .oneshot(
                    Request::post("/api/activity/games-auth")
                        .header("content-type", "application/json")
                        .body(Body::from(body_text))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{body_text}");
            let body = axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .unwrap();
            let value: Value = serde_json::from_slice(&body).unwrap();
            assert_eq!(value, json!({ "error": "invalid_request" }));
        }
    }
}
