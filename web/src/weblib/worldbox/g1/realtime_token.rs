//! 原本 web/lib/worldbox/realtime-token.ts の移植（中継用短期トークン発行）。
//!
//! 形式: "v1." + base64url(JSON payload) + "." + base64url(HMAC-SHA256(
//! "v1." + payload部))。payload: { pid, name, ok, exp }（原本のキー順）。

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use hmac::{Hmac, Mac};
use sha2::Sha256;

use super::presence::{presence_id_for, slice_utf16, PRESENCE_NAME_MAX};

type HmacSha256 = Hmac<Sha256>;

/// 中継トークンの有効期限（ミリ秒）。
pub const REALTIME_TOKEN_TTL_MS: i64 = 10 * 60 * 1000;

/// 中継トークンを発行する。鍵が空なら None。
pub fn issue_realtime_token(
    owner_key: &str,
    username: &str,
    secret: &str,
    now: i64,
) -> Option<String> {
    if secret.is_empty() {
        return None;
    }
    let pid = presence_id_for(owner_key);
    let name = slice_utf16(username, PRESENCE_NAME_MAX);
    let exp = now + REALTIME_TOKEN_TTL_MS;
    let payload = format!(
        "{{\"pid\":{},\"name\":{},\"ok\":{},\"exp\":{}}}",
        serde_json::to_string(&pid).unwrap(),
        serde_json::to_string(&name).unwrap(),
        serde_json::to_string(owner_key).unwrap(),
        exp,
    );
    let body = URL_SAFE_NO_PAD.encode(payload.as_bytes());
    let head = format!("v1.{body}");
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).ok()?;
    mac.update(head.as_bytes());
    let sig = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
    Some(format!("{head}.{sig}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_shape_and_secret_gate() {
        assert_eq!(issue_realtime_token("discord:1", "name", "", 0), None);
        let token = issue_realtime_token("discord:1", "name", "secret", 1_000).unwrap();
        let parts: Vec<&str> = token.split('.').collect();
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0], "v1");
        let payload = URL_SAFE_NO_PAD.decode(parts[1]).unwrap();
        let text = String::from_utf8(payload).unwrap();
        assert!(text.contains("\"exp\":601000"), "{text}");
        assert!(text.contains(&format!("\"pid\":\"{}\"", presence_id_for("discord:1"))));
    }
}
