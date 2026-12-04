//! セッション Cookie と OAuth 補助（原本: deshihito/BOT web/lib/auth.ts）。
//!
//! 形式: payload = { id, username, expiresAt, sid?, avatar?, provider? } を
//! JSON 化して base64url し、HMAC-SHA256（鍵は config.session_secret()）の
//! base64url 署名を `.` でつないだもの。Cookie 名は ago_session。
//! 検証は原本どおり: 署名の定数時間比較、id は数字のみ、期限切れは無効、
//! sid は 64 桁 hex でなければ落とす、provider 無しは discord 扱い。

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use hmac::{Hmac, Mac};
use serde_json::{json, Map, Value};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

pub const SESSION_COOKIE: &str = "ago_session";
pub const OAUTH_STATE_COOKIE: &str = "ago_discord_oauth_state";
pub const GOOGLE_STATE_COOKIE: &str = "ago_google_oauth_state";
pub const OAUTH_NEXT_COOKIE: &str = "ago_oauth_next";

pub const SESSION_MAX_AGE: i64 = 60 * 60 * 24 * 7;
pub const STATE_MAX_AGE: i64 = 600;

/// ログインに使ったプロバイダ。旧セッション（フィールドなし）は discord。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthProvider {
    Discord,
    Google,
}

impl AuthProvider {
    pub fn as_str(&self) -> &'static str {
        match self {
            AuthProvider::Discord => "discord",
            AuthProvider::Google => "google",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiscordUser {
    pub id: String,
    pub username: String,
    /// Discord ではアバターハッシュ、Google では画像の完全な URL。
    /// None は「フィールド自体が無い」、Some(None) は null 明示を表す
    /// （原本の `avatar?: string | null` と undefined の区別）。
    pub avatar: Option<Option<String>>,
    pub provider: Option<AuthProvider>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionInfo {
    pub id: String,
    pub username: String,
    pub avatar: Option<String>,
    pub provider: AuthProvider,
    pub sid: Option<String>,
}

/// プロバイダ種別＋プロバイダ側ユーザー ID の内部所有者キー。
/// 原本: sessionOwnerKey。
pub fn session_owner_key(provider: AuthProvider, id: &str) -> String {
    format!("{}:{}", provider.as_str(), id)
}

fn sign(value: &str, secret: &str) -> String {
    if secret.is_empty() {
        return String::new();
    }
    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC は任意長の鍵を受け付ける");
    mac.update(value.as_bytes());
    URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())
}

fn safely_equal(left: &str, right: &str) -> bool {
    let (a, b) = (left.as_bytes(), right.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// JS の String.slice(0, 80)（UTF-16 コードユニット単位の切り詰め）。
fn truncate_utf16_units(text: &str, units: usize) -> String {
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

/// 原本: createSession。署名鍵が無ければ Err（原本は例外）。
pub fn create_session(
    user: &DiscordUser,
    sid: Option<&str>,
    secret: &str,
    now_ms: i64,
) -> Result<String, String> {
    let mut payload = Map::new();
    payload.insert("id".to_string(), json!(user.id));
    payload.insert(
        "username".to_string(),
        json!(truncate_utf16_units(&user.username, 80)),
    );
    payload.insert(
        "expiresAt".to_string(),
        json!(now_ms + SESSION_MAX_AGE * 1000),
    );
    if let Some(sid) = sid {
        payload.insert("sid".to_string(), json!(sid));
    }
    if let Some(avatar) = &user.avatar {
        payload.insert(
            "avatar".to_string(),
            avatar.as_ref().map_or(Value::Null, |a| json!(a)),
        );
    }
    if let Some(provider) = user.provider {
        payload.insert("provider".to_string(), json!(provider.as_str()));
    }
    let encoded = URL_SAFE_NO_PAD.encode(serde_json::to_string(&Value::Object(payload)).unwrap());
    let signature = sign(&encoded, secret);
    if signature.is_empty() {
        return Err("session secret is not configured".to_string());
    }
    Ok(format!("{encoded}.{signature}"))
}

/// 原本: readSessionInfo。
pub fn read_session_info(value: Option<&str>, secret: &str, now_ms: i64) -> Option<SessionInfo> {
    let value = value?;
    let mut parts = value.split('.');
    let encoded = parts.next()?;
    let signature = parts.next()?;
    if parts.next().is_some() || encoded.is_empty() || signature.is_empty() {
        return None;
    }
    if !safely_equal(signature, &sign(encoded, secret)) {
        return None;
    }
    let bytes = URL_SAFE_NO_PAD.decode(encoded).ok()?;
    let payload: Value = serde_json::from_slice(&bytes).ok()?;
    let id = payload.get("id").and_then(|v| v.as_str())?;
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let username = payload.get("username").and_then(|v| v.as_str())?;
    if username.trim().is_empty() {
        return None;
    }
    let expires_at = payload.get("expiresAt").and_then(|v| v.as_f64())?;
    if expires_at <= now_ms as f64 {
        return None;
    }
    let sid = payload
        .get("sid")
        .and_then(|v| v.as_str())
        .filter(|s| {
            s.len() == 64
                && s.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
        .map(str::to_string);
    let avatar = match payload.get("avatar") {
        Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
        _ => None,
    };
    let provider = if payload.get("provider").and_then(|v| v.as_str()) == Some("google") {
        AuthProvider::Google
    } else {
        AuthProvider::Discord
    };
    Some(SessionInfo {
        id: id.to_string(),
        username: username.to_string(),
        avatar,
        provider,
        sid,
    })
}

/// 原本: readSession。
pub fn read_session(value: Option<&str>, secret: &str, now_ms: i64) -> Option<DiscordUser> {
    read_session_info(value, secret, now_ms).map(|info| DiscordUser {
        id: info.id,
        username: info.username,
        avatar: Some(info.avatar),
        provider: Some(info.provider),
    })
}

// ---------------------------------------------------------------- Cookie

/// 原本: readCookie。`(?:^|;\s*)name=([^;]+)` を探し decodeURIComponent する。
pub fn read_cookie(cookie_header: Option<&str>, name: &str) -> Option<String> {
    let header = cookie_header?;
    for part in header.split(';') {
        let part = part.trim_start();
        if let Some(rest) = part.strip_prefix(name) {
            if let Some(value) = rest.strip_prefix('=') {
                let value = value.split(';').next().unwrap_or("");
                return Some(percent_decode(value));
            }
        }
    }
    None
}

/// decodeURIComponent 相当。失敗時は元の文字列を返す（原本は例外を投げるが、
/// 自前で発行した Cookie は base64url / hex のみで到達しない経路）。
fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && bytes[i + 1].is_ascii_hexdigit()
            && bytes[i + 2].is_ascii_hexdigit()
        {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap();
            out.push(u8::from_str_radix(hex, 16).unwrap());
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CookieOptions {
    pub http_only: bool,
    pub secure: bool,
    /// "none" | "lax"
    pub same_site: &'static str,
    pub path: &'static str,
    pub max_age: i64,
}

/// Set-Cookie ヘッダー値を組み立てる。
pub fn set_cookie_header(name: &str, value: &str, options: &CookieOptions) -> String {
    let mut out = format!("{name}={value}");
    out.push_str(&format!("; Max-Age={}", options.max_age));
    out.push_str(&format!("; Path={}", options.path));
    if options.http_only {
        out.push_str("; HttpOnly");
    }
    if options.secure {
        out.push_str("; Secure");
    }
    out.push_str(match options.same_site {
        "none" => "; SameSite=None",
        _ => "; SameSite=Lax",
    });
    out
}

/// 原本: isSecureRequest。
pub fn is_secure_request(forwarded_proto: Option<&str>, url_is_https: bool) -> bool {
    let first = forwarded_proto.map(|p| p.split(',').next().unwrap_or("").trim());
    first == Some("https") || url_is_https
}

/// 原本: sessionCookieOptions。
pub fn session_cookie_options(secure: bool, max_age: i64) -> CookieOptions {
    CookieOptions {
        http_only: true,
        secure,
        same_site: if secure { "none" } else { "lax" },
        path: "/",
        max_age,
    }
}

/// 原本: stateCookieOptions。
pub fn state_cookie_options(secure: bool, max_age: i64) -> CookieOptions {
    CookieOptions {
        http_only: true,
        secure,
        same_site: "lax",
        path: "/",
        max_age,
    }
}

// ---------------------------------------------------------------- URL 補助

/// 最小の URL 分解（origin 判定に必要な範囲）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedUrl {
    pub scheme: String,
    /// ポート込みのホスト（既定ポートは落とす。URL.host 相当）。
    pub host: String,
    /// ポートなしのホスト名（URL.hostname 相当）。
    pub hostname: String,
    pub path_and_query: String,
}

pub fn parse_url(url: &str) -> Option<ParsedUrl> {
    let (scheme, rest) = url.split_once("://")?;
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    let hostport = authority.rsplit('@').next().unwrap_or("");
    let (hostname, port) = match hostport.rsplit_once(':') {
        Some((h, p)) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => {
            (h.to_string(), Some(p.to_string()))
        }
        _ => (hostport.to_string(), None),
    };
    let default_port = match scheme {
        "http" | "ws" => Some("80"),
        "https" | "wss" => Some("443"),
        _ => None,
    };
    let host = match &port {
        Some(p) if Some(p.as_str()) != default_port => format!("{hostname}:{p}"),
        _ => hostname.clone(),
    };
    let path_and_query = if authority_end < rest.len() && rest.as_bytes()[authority_end] == b'/' {
        rest[authority_end..]
            .split('#')
            .next()
            .unwrap_or("")
            .to_string()
    } else {
        "/".to_string()
    };
    Some(ParsedUrl {
        scheme: scheme.to_string(),
        host,
        hostname,
        path_and_query,
    })
}

impl ParsedUrl {
    /// URL.origin 相当。
    pub fn origin(&self) -> String {
        format!("{}://{}", self.scheme, self.host)
    }
}

/// 原本: publicOrigin。DISCORD_REDIRECT_URI の origin を優先する。
pub fn public_origin(redirect_uri: Option<&str>, request_url: &str) -> String {
    if let Some(uri) = redirect_uri {
        if let Some(parsed) = parse_url(uri) {
            return parsed.origin();
        }
    }
    parse_url(request_url)
        .map(|p| p.origin())
        .unwrap_or_default()
}

/// 原本: subdomain.ts の effectiveHost。
pub fn effective_host(forwarded_host: Option<&str>, hostname: &str) -> String {
    forwarded_host
        .map(|h| h.split(',').next().unwrap_or("").trim().to_string())
        .filter(|h| !h.is_empty())
        .unwrap_or_else(|| hostname.to_string())
}

/// 原本: resolveOAuthNext。同一サイト内のパスだけ許可する。
pub fn resolve_oauth_next(value: Option<&str>, fallback: &str) -> String {
    match value {
        Some(v)
            if !v.is_empty()
                && v.chars().count() <= 200
                && v.starts_with('/')
                && !v.starts_with("//")
                && !v.contains('\\')
                && !v.chars().any(|c| c.is_whitespace()) =>
        {
            v.to_string()
        }
        _ => fallback.to_string(),
    }
}

/// 原本: canonicalAuthorizeRedirect。
pub fn canonical_authorize_redirect(
    forwarded_host: Option<&str>,
    request_url: &str,
    pathname: &str,
    redirect_uri: Option<&str>,
) -> Option<String> {
    let redirect_uri = redirect_uri?;
    let canonical = parse_url(redirect_uri)?;
    let url = parse_url(request_url)?;
    let host = effective_host(forwarded_host, &url.hostname);
    if host == canonical.host {
        return None;
    }
    let search = url
        .path_and_query
        .split_once('?')
        .map(|(_, q)| format!("?{q}"))
        .unwrap_or_default();
    Some(format!("{}{pathname}{search}", canonical.origin()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "test-secret";
    const NOW: i64 = 1_700_000_000_000;

    fn sample_user() -> DiscordUser {
        DiscordUser {
            id: "123456789012345678".to_string(),
            username: "ago".to_string(),
            avatar: Some(Some("a_hash".to_string())),
            provider: Some(AuthProvider::Discord),
        }
    }

    #[test]
    fn session_round_trip_and_payload_shape() {
        let sid = "a".repeat(64);
        let value = create_session(&sample_user(), Some(&sid), SECRET, NOW).unwrap();
        let (encoded, signature) = value.split_once('.').unwrap();
        assert!(!signature.is_empty());
        let payload_text = String::from_utf8(URL_SAFE_NO_PAD.decode(encoded).unwrap()).unwrap();
        // 原本の JSON 形: expiresAt はミリ秒、任意フィールドは値がある時だけ。
        assert!(
            payload_text.contains("\"expiresAt\":1700604800000"),
            "{payload_text}"
        );
        assert!(payload_text.contains("\"sid\":\"aaaa"), "{payload_text}");
        let info = read_session_info(Some(&value), SECRET, NOW).unwrap();
        assert_eq!(info.id, "123456789012345678");
        assert_eq!(info.username, "ago");
        assert_eq!(info.avatar.as_deref(), Some("a_hash"));
        assert_eq!(info.provider, AuthProvider::Discord);
        assert_eq!(info.sid.as_deref(), Some(sid.as_str()));
    }

    #[test]
    fn session_rejects_tamper_expiry_and_bad_secret() {
        let value = create_session(&sample_user(), None, SECRET, NOW).unwrap();
        // 署名差し替え。
        let (encoded, _) = value.split_once('.').unwrap();
        assert!(read_session_info(Some(&format!("{encoded}.AAAA")), SECRET, NOW).is_none());
        // 余分なセグメント。
        assert!(read_session_info(Some(&format!("{value}.extra")), SECRET, NOW).is_none());
        // 期限切れ（expiresAt <= now）。
        let later = NOW + SESSION_MAX_AGE * 1000;
        assert!(read_session_info(Some(&value), SECRET, later).is_none());
        // 鍵違い・鍵なし。
        assert!(read_session_info(Some(&value), "other", NOW).is_none());
        assert!(read_session_info(Some(&value), "", NOW).is_none());
        assert!(read_session_info(None, SECRET, NOW).is_none());
        assert!(create_session(&sample_user(), None, "", NOW).is_err());
    }

    #[test]
    fn session_legacy_payload_defaults() {
        // provider / avatar / sid の無い旧形式ペイロードを手で署名して読む。
        let payload = r#"{"id":"42","username":"old","expiresAt":1700604800000}"#;
        let encoded = URL_SAFE_NO_PAD.encode(payload);
        let signature = sign(&encoded, SECRET);
        let info = read_session_info(Some(&format!("{encoded}.{signature}")), SECRET, NOW).unwrap();
        assert_eq!(info.provider, AuthProvider::Discord);
        assert_eq!(info.avatar, None);
        assert_eq!(info.sid, None);
        // sid が hex 64 桁でなければ落とす。
        let payload = r#"{"id":"42","username":"old","expiresAt":1700604800000,"sid":"xyz"}"#;
        let encoded = URL_SAFE_NO_PAD.encode(payload);
        let signature = sign(&encoded, SECRET);
        let info = read_session_info(Some(&format!("{encoded}.{signature}")), SECRET, NOW).unwrap();
        assert_eq!(info.sid, None);
        // id が数字でなければ無効。
        let payload = r#"{"id":"abc","username":"old","expiresAt":1700604800000}"#;
        let encoded = URL_SAFE_NO_PAD.encode(payload);
        let signature = sign(&encoded, SECRET);
        assert!(read_session_info(Some(&format!("{encoded}.{signature}")), SECRET, NOW).is_none());
    }

    #[test]
    fn username_truncates_at_80_utf16_units() {
        let mut user = sample_user();
        user.username = "あ".repeat(100);
        let value = create_session(&user, None, SECRET, NOW).unwrap();
        let info = read_session_info(Some(&value), SECRET, NOW).unwrap();
        assert_eq!(info.username.chars().count(), 80);
    }

    #[test]
    fn cookie_reading() {
        let header = "foo=bar; ago_session=abc.def; other=1";
        assert_eq!(
            read_cookie(Some(header), SESSION_COOKIE).as_deref(),
            Some("abc.def")
        );
        assert_eq!(
            read_cookie(Some("ago_session=x%20y"), SESSION_COOKIE).as_deref(),
            Some("x y")
        );
        assert_eq!(read_cookie(Some("notago_session=z"), SESSION_COOKIE), None);
        assert_eq!(read_cookie(None, SESSION_COOKIE), None);
        assert_eq!(read_cookie(Some(""), SESSION_COOKIE), None);
    }

    #[test]
    fn cookie_options_match_original() {
        let secure = session_cookie_options(true, SESSION_MAX_AGE);
        assert_eq!(secure.same_site, "none");
        let header = set_cookie_header(SESSION_COOKIE, "v", &secure);
        assert!(header.contains("HttpOnly"));
        assert!(header.contains("Secure"));
        assert!(header.contains("SameSite=None"));
        assert!(header.contains("Max-Age=604800"));
        let lax = session_cookie_options(false, 0);
        assert_eq!(lax.same_site, "lax");
        assert!(!set_cookie_header(SESSION_COOKIE, "", &lax).contains("Secure"));
        let state = state_cookie_options(true, STATE_MAX_AGE);
        assert_eq!(state.same_site, "lax");
        assert_eq!(state.max_age, 600);
    }

    #[test]
    fn oauth_next_validation() {
        assert_eq!(resolve_oauth_next(Some("/dashboard"), "/"), "/dashboard");
        assert_eq!(resolve_oauth_next(Some("//evil.example"), "/"), "/");
        assert_eq!(resolve_oauth_next(Some("https://evil.example"), "/"), "/");
        assert_eq!(resolve_oauth_next(Some("/a\\b"), "/"), "/");
        assert_eq!(resolve_oauth_next(Some("/a b"), "/"), "/");
        assert_eq!(resolve_oauth_next(None, "/"), "/");
        assert_eq!(resolve_oauth_next(Some(""), "/"), "/");
    }

    #[test]
    fn origin_and_canonical_redirect() {
        assert_eq!(
            public_origin(
                Some("https://agobot.app/api/auth/discord/callback"),
                "http://localhost:3000/api/auth/discord/authorize"
            ),
            "https://agobot.app"
        );
        assert_eq!(
            public_origin(None, "http://localhost:3000/x"),
            "http://localhost:3000"
        );
        // 既定ポートは origin から落ちる。
        assert_eq!(
            public_origin(None, "https://example.com:443/x"),
            "https://example.com"
        );
        // 正規ホスト上なら None、別ホストなら正規ホストの認可 URL。
        assert_eq!(
            canonical_authorize_redirect(
                None,
                "https://agobot.app/api/auth/discord/authorize?next=/one-prompter",
                "/api/auth/discord/authorize",
                Some("https://agobot.app/api/auth/discord/callback"),
            ),
            None
        );
        assert_eq!(
            canonical_authorize_redirect(
                Some("oneprompter.agobot.app"),
                "https://oneprompter.agobot.app/api/auth/discord/authorize?next=/x",
                "/api/auth/discord/authorize",
                Some("https://agobot.app/api/auth/discord/callback"),
            )
            .as_deref(),
            Some("https://agobot.app/api/auth/discord/authorize?next=/x")
        );
    }

    #[test]
    fn secure_request_detection() {
        assert!(is_secure_request(Some("https, http"), false));
        assert!(is_secure_request(Some("http"), true));
        assert!(!is_secure_request(Some("http"), false));
        assert!(!is_secure_request(None, false));
    }

    #[test]
    fn owner_key_format() {
        assert_eq!(session_owner_key(AuthProvider::Google, "42"), "google:42");
    }
}
