//! ハンドラ共通のリクエスト補助。
//!
//! Axum の Uri は通常パス形式で来るため、原本（Next.js）が request.url
//! として受け取る絶対 URL を Host ヘッダーから再構成する。
//! 本番は Cloudflare Tunnel 越しで DISCORD_REDIRECT_URI が設定されるため、
//! publicOrigin はそちらを優先し、この再構成はフォールバック経路になる。

use axum::http::{header, HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Response};

use crate::auth::session::is_secure_request;

pub fn header_str<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|v| v.to_str().ok())
}

/// request.url 相当の絶対 URL 文字列。
pub fn request_url(headers: &HeaderMap, uri: &Uri) -> String {
    if uri.scheme().is_some() && uri.authority().is_some() {
        return uri.to_string();
    }
    let host = header_str(headers, "host").unwrap_or("localhost");
    let path_and_query = uri.path_and_query().map(|pq| pq.as_str()).unwrap_or("/");
    format!("http://{host}{path_and_query}")
}

/// 原本 lib/auth.ts の isSecureRequest（x-forwarded-proto 優先）。
pub fn request_is_secure(headers: &HeaderMap, uri: &Uri) -> bool {
    let url_is_https = uri.scheme_str() == Some("https");
    is_secure_request(header_str(headers, "x-forwarded-proto"), url_is_https)
}

/// リダイレクト応答（NextResponse.redirect の既定は 307、logout は 303）。
pub fn redirect_response(location: &str, status: StatusCode) -> Response {
    let mut response = status.into_response();
    response.headers_mut().insert(
        header::LOCATION,
        location.parse().expect("Location は有効なヘッダー値"),
    );
    response
}

/// Set-Cookie を追加する（複数可）。
pub fn append_set_cookie(response: &mut Response, cookie: String) {
    if let Ok(value) = cookie.parse() {
        response.headers_mut().append(header::SET_COOKIE, value);
    }
}

/// application/x-www-form-urlencoded の値エンコード（URLSearchParams 相当:
/// 英数と `*-._` 以外を %XX、空白は `+`）。
pub fn form_urlencode(value: &str) -> String {
    let mut out = String::new();
    for b in value.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_reconstruction() {
        let mut headers = HeaderMap::new();
        headers.insert("host", "agobot.app".parse().unwrap());
        let uri: Uri = "/api/auth/me?x=1".parse().unwrap();
        assert_eq!(
            request_url(&headers, &uri),
            "http://agobot.app/api/auth/me?x=1"
        );
        let absolute: Uri = "https://example.com:8443/a".parse().unwrap();
        assert_eq!(
            request_url(&headers, &absolute),
            "https://example.com:8443/a"
        );
    }

    #[test]
    fn form_encoding_matches_urlsearchparams() {
        assert_eq!(form_urlencode("identify guilds"), "identify+guilds");
        assert_eq!(
            form_urlencode("https://agobot.app/cb?a=b&c=d"),
            "https%3A%2F%2Fagobot.app%2Fcb%3Fa%3Db%26c%3Dd"
        );
    }
}
