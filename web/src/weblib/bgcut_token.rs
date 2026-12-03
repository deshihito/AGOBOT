//! 背景透過の一時リンク用トークン検証（サーバー専用）。
//!
//! 原本: deshihito/BOT web/lib/bgcut/bgcut-token.ts
//! 形式は fastHTML と同じ v1.<base64url(payload JSON)>.<base64url(HMAC-SHA256)> で、
//! Bot が BOT_API_KEY で署名し、ここでは同じ鍵で検証する。署名対象は
//! "v1.<base64url(payload)>"。ペイロード: u=ユーザーID, p=用途, g=ギルドID,
//! c=チャンネルID, j=ジョブID, exp=失効時刻（unix 秒）。

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use hmac::{Hmac, Mac};
use serde_json::Value;
use sha2::Sha256;

use super::bgcut_core::BgCutPurpose;

type HmacSha256 = Hmac<Sha256>;

// Discord の ID は 2^53 を超えるため、JSON.parse の数値では精度が落ちる。
// dashboard-core の番兵文字列と同じ考え方で、ID フィールド（u/g/c）だけを
// パース前に文字列へ寄せ、ID は数字文字列として運ぶ。
#[derive(Debug, Clone, PartialEq)]
pub struct BgCutTokenPayload {
    pub user_id: String,
    pub purpose: BgCutPurpose,
    pub guild_id: String,
    pub channel_id: String,
    pub job_id: String,
    pub expires_at: f64,
}

/// 原本: parseBgcutPayloadJson。`"(u|g|c)":(\d+)` を `"$1":"$2"` に置換してから
/// JSON として解釈する（正規表現の置換を手続き的に再現）。
pub fn parse_bgcut_payload_json(text: &str) -> Result<Value, String> {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len() + 8);
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'"'
            && i + 3 < bytes.len()
            && matches!(bytes[i + 1], b'u' | b'g' | b'c')
            && bytes[i + 2] == b'"'
            && bytes[i + 3] == b':'
            && bytes.get(i + 4).is_some_and(|b| b.is_ascii_digit())
        {
            let mut j = i + 4;
            while bytes.get(j).is_some_and(|b| b.is_ascii_digit()) {
                j += 1;
            }
            out.push('"');
            out.push(bytes[i + 1] as char);
            out.push_str("\":\"");
            out.push_str(&text[i + 4..j]);
            out.push('"');
            i = j;
        } else {
            // マルチバイト文字はバイト単位でなく文字単位に進める。
            let ch_len = text[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
            out.push_str(&text[i..i + ch_len]);
            i += ch_len;
        }
    }
    serde_json::from_str(&out).map_err(|e| e.to_string())
}

#[derive(Debug, Clone, PartialEq)]
pub enum BgCutTokenStatus {
    Ok { payload: BgCutTokenPayload },
    Unconfigured,
    Invalid,
    Expired { payload: BgCutTokenPayload },
}

fn parse_payload(raw: &Value) -> Option<BgCutTokenPayload> {
    let record = raw.as_object()?;
    let purpose = match record.get("p").and_then(|v| v.as_str()) {
        Some("emoji") => BgCutPurpose::Emoji,
        Some("sticker") => BgCutPurpose::Sticker,
        _ => return None,
    };
    let id_field = |key: &str| -> Option<String> {
        match record.get(key) {
            Some(Value::String(s)) if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) => {
                Some(s.clone())
            }
            _ => None,
        }
    };
    let user_id = id_field("u")?;
    let guild_id = id_field("g")?;
    let channel_id = id_field("c")?;
    let exp = record.get("exp").and_then(|v| v.as_f64())?;
    if !exp.is_finite() || exp < 0.0 {
        return None;
    }
    let job_id = match record.get("j") {
        Some(Value::String(s)) => s.clone(),
        _ => return None,
    };
    // 原本の j.length は UTF-16 コードユニット数。
    let job_len = job_id.encode_utf16().count();
    if !(8..=64).contains(&job_len) {
        return None;
    }
    Some(BgCutTokenPayload {
        user_id,
        purpose,
        guild_id,
        channel_id,
        job_id,
        expires_at: exp,
    })
}

/// JS の Buffer.from(str, "base64url") 相当の寛容なデコード:
/// アルファベット外の文字は読み飛ばし、パディング不足は補う。
fn base64url_decode_lenient(text: &str) -> Option<Vec<u8>> {
    let filtered: String = text
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    URL_SAFE_NO_PAD.decode(filtered).ok()
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// 原本: verifyBgcutToken。now_seconds は unix 秒。
pub fn verify_bgcut_token(
    token: &str,
    api_key: Option<&str>,
    now_seconds: i64,
) -> BgCutTokenStatus {
    let Some(api_key) = api_key.filter(|k| !k.is_empty()) else {
        return BgCutTokenStatus::Unconfigured;
    };
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 || parts[0] != "v1" {
        return BgCutTokenStatus::Invalid;
    }
    let mut mac =
        HmacSha256::new_from_slice(api_key.as_bytes()).expect("HMAC は任意長の鍵を受け付ける");
    mac.update(format!("v1.{}", parts[1]).as_bytes());
    let expected = mac.finalize().into_bytes();

    let given = base64url_decode_lenient(parts[2]);
    let payload = base64url_decode_lenient(parts[1])
        .and_then(|bytes| {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            parse_bgcut_payload_json(&text).ok()
        })
        .and_then(|raw| parse_payload(&raw));
    let (Some(given), Some(payload)) = (given, payload) else {
        return BgCutTokenStatus::Invalid;
    };
    if given.len() != expected.len() || !constant_time_eq(&given, &expected) {
        return BgCutTokenStatus::Invalid;
    }
    if payload.expires_at <= now_seconds as f64 {
        return BgCutTokenStatus::Expired { payload };
    }
    BgCutTokenStatus::Ok { payload }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine;

    const KEY: &str = "test-api-key";

    fn sign(payload_json: &str, key: &str) -> String {
        let body = URL_SAFE_NO_PAD.encode(payload_json.as_bytes());
        let mut mac = HmacSha256::new_from_slice(key.as_bytes()).unwrap();
        mac.update(format!("v1.{body}").as_bytes());
        let sig = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
        format!("v1.{body}.{sig}")
    }

    fn payload_json(exp: i64) -> String {
        format!(
            r#"{{"u":123456789012345678,"p":"emoji","g":987654321098765432,"c":111222333444555666,"j":"job-abcdef","exp":{exp}}}"#
        )
    }

    #[test]
    fn payload_json_id_rewrite() {
        let raw = parse_bgcut_payload_json(&payload_json(2000)).unwrap();
        assert_eq!(raw["u"], Value::String("123456789012345678".to_string()));
        assert_eq!(raw["exp"], serde_json::json!(2000));
    }

    #[test]
    fn verify_ok_expired_invalid() {
        let token = sign(&payload_json(2000), KEY);
        match verify_bgcut_token(&token, Some(KEY), 1000) {
            BgCutTokenStatus::Ok { payload } => {
                assert_eq!(payload.user_id, "123456789012345678");
                assert_eq!(payload.guild_id, "987654321098765432");
                assert_eq!(payload.purpose, BgCutPurpose::Emoji);
                assert_eq!(payload.job_id, "job-abcdef");
            }
            other => panic!("expected Ok, got {other:?}"),
        }
        // 失効境界: exp <= now で expired。
        assert!(matches!(
            verify_bgcut_token(&token, Some(KEY), 2000),
            BgCutTokenStatus::Expired { .. }
        ));
        // 鍵が違えば invalid。
        assert_eq!(
            verify_bgcut_token(&token, Some("wrong-key"), 1000),
            BgCutTokenStatus::Invalid
        );
        // ペイロードを差し替えて署名を使い回すと invalid。
        let valid = sign(&payload_json(2000), KEY);
        let sig = valid.rsplit('.').next().unwrap();
        let other_body = URL_SAFE_NO_PAD.encode(payload_json(3000).as_bytes());
        let tampered = format!("v1.{other_body}.{sig}");
        assert_eq!(
            verify_bgcut_token(&tampered, Some(KEY), 1000),
            BgCutTokenStatus::Invalid
        );
        // 形式不正・未設定。
        assert_eq!(
            verify_bgcut_token("v2.x.y", Some(KEY), 1000),
            BgCutTokenStatus::Invalid
        );
        assert_eq!(
            verify_bgcut_token(&token, None, 1000),
            BgCutTokenStatus::Unconfigured
        );
        assert_eq!(
            verify_bgcut_token(&token, Some(""), 1000),
            BgCutTokenStatus::Unconfigured
        );
    }

    #[test]
    fn verify_accepts_token_signed_by_original_node() {
        // 原本 bgcut-token.ts と同じ手順（node:crypto の createHmac）で
        // 生成した固定トークン。署名・ペイロード解釈の相互運用を固定する。
        let token = "v1.eyJ1IjoxMjM0NTY3ODkwMTIzNDU2NzgsInAiOiJlbW9qaSIsImciOjk4NzY1NDMyMTA5ODc2NTQzMiwiYyI6MTExMjIyMzMzNDQ0NTU1NjY2LCJqIjoiam9iLWFiY2RlZiIsImV4cCI6MjAwMH0.peC_REiP8_wy0nJMUhJrZAi3c_WbQ9sRfyB50qoQ_pc";
        match verify_bgcut_token(token, Some(KEY), 1000) {
            BgCutTokenStatus::Ok { payload } => {
                assert_eq!(payload.user_id, "123456789012345678");
                assert_eq!(payload.expires_at, 2000.0);
            }
            other => panic!("expected Ok, got {other:?}"),
        }
    }

    #[test]
    fn verify_rejects_bad_payload() {
        // 用途が不正。
        let bad_purpose = sign(&payload_json(2000).replace("\"emoji\"", "\"video\""), KEY);
        assert_eq!(
            verify_bgcut_token(&bad_purpose, Some(KEY), 1000),
            BgCutTokenStatus::Invalid
        );
        // ジョブIDが短すぎる。
        let short_job = sign(&payload_json(2000).replace("job-abcdef", "short"), KEY);
        assert_eq!(
            verify_bgcut_token(&short_job, Some(KEY), 1000),
            BgCutTokenStatus::Invalid
        );
    }
}
