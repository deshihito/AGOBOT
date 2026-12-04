//! サーバー側セッションレコード（原本: deshihito/BOT web/lib/dashboard.ts の
//! createWebSession / loadWebSession / deleteWebSession）。
//!
//! アクセストークンは bot_kv の web_sessions 名前空間だけに置き、
//! クライアントへ出さない。sid は 32 バイト乱数の hex（64 桁）。

use serde_json::{json, Value};

use crate::db::bot_api::BotApiClient;

pub const WEB_SESSIONS_NAMESPACE: &str = "web_sessions";
pub const GUILD_SETTINGS_NAMESPACE: &str = "guild_settings";
pub const GUILD_REGISTRY_NAMESPACE: &str = "guild_registry";
pub const PARTNER_ADS_NAMESPACE: &str = "partner_ads";

const SESSION_TTL_MS: i64 = 60 * 60 * 24 * 7 * 1000;

#[derive(Debug, Clone, PartialEq)]
pub struct WebSessionRecord {
    pub user_id: String,
    pub username: String,
    pub access_token: String,
    pub expires_at: i64,
    pub avatar: Option<String>,
}

impl WebSessionRecord {
    fn to_json(&self) -> Value {
        json!({
            "user_id": self.user_id,
            "username": self.username,
            "access_token": self.access_token,
            "expires_at": self.expires_at,
            "avatar": self.avatar,
        })
    }
}

/// 保存レコードの検証（原本 loadWebSession の形式チェック＋期限判定）。
/// 期限切れ・形式不正は None。
pub fn validate_web_session_record(raw: &Value, now_ms: i64) -> Option<WebSessionRecord> {
    let record = raw.as_object()?;
    let user_id = record.get("user_id").and_then(|v| v.as_str())?.to_string();
    let access_token = record
        .get("access_token")
        .and_then(|v| v.as_str())?
        .to_string();
    let expires_at = record.get("expires_at").and_then(|v| v.as_f64())?;
    if expires_at <= now_ms as f64 {
        return None;
    }
    Some(WebSessionRecord {
        user_id,
        username: record
            .get("username")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        access_token,
        expires_at: expires_at as i64,
        avatar: match record.get("avatar") {
            Some(Value::String(s)) => Some(s.clone()),
            _ => None,
        },
    })
}

/// OS の乱数源から hex 文字列を作る（原本 crypto.randomBytes(n).toString("hex")）。
pub fn random_hex(bytes: usize) -> std::io::Result<String> {
    use std::io::Read;
    let mut buf = vec![0u8; bytes];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut buf)?;
    Ok(buf.iter().map(|b| format!("{b:02x}")).collect())
}

/// 原本: createWebSession。Bot API 未設定・保存失敗時は None
/// （Cookie だけのログインとして成立させる）。
pub async fn create_web_session(
    client: Option<&BotApiClient>,
    user_id: &str,
    username: &str,
    avatar: Option<&str>,
    access_token: &str,
    now_ms: i64,
) -> Option<String> {
    let client = client?;
    let sid = random_hex(32).ok()?;
    create_web_session_with_sid(
        client,
        &sid,
        user_id,
        username,
        avatar,
        access_token,
        now_ms,
    )
    .await
}

pub async fn create_web_session_with_sid(
    client: &BotApiClient,
    sid: &str,
    user_id: &str,
    username: &str,
    avatar: Option<&str>,
    access_token: &str,
    now_ms: i64,
) -> Option<String> {
    let record = WebSessionRecord {
        user_id: user_id.to_string(),
        username: username.to_string(),
        access_token: access_token.to_string(),
        expires_at: now_ms + SESSION_TTL_MS,
        avatar: avatar.map(str::to_string),
    };
    match client
        .kv_set(WEB_SESSIONS_NAMESPACE, sid, record.to_json())
        .await
    {
        Ok(()) => Some(sid.to_string()),
        Err(error) => {
            // トークンは出さない（原本もエラーのみ記録する）。
            tracing::error!("[Dashboard] web_sessions へのセッション保存に失敗しました: {error}");
            None
        }
    }
}

/// 原本: loadWebSession。期限切れなら削除を試みて None。
pub async fn load_web_session(
    client: &BotApiClient,
    sid: &str,
    now_ms: i64,
) -> Option<WebSessionRecord> {
    let raw = match client.kv_get(WEB_SESSIONS_NAMESPACE, sid).await {
        Ok(raw) => raw?,
        Err(error) => {
            tracing::error!("[Dashboard] web_sessions の読み取りに失敗しました: {error}");
            return None;
        }
    };
    if validate_web_session_record(&raw, now_ms).is_none() {
        // 形式不正でも期限切れでも原本は削除を試みるのは期限切れだけだが、
        // 検証を通らないレコードは再利用できないため結果は同じ None。
        let expired = raw
            .get("expires_at")
            .and_then(|v| v.as_f64())
            .is_some_and(|e| e <= now_ms as f64);
        if expired {
            let _ = client.kv_delete(WEB_SESSIONS_NAMESPACE, sid).await;
        }
        return None;
    }
    validate_web_session_record(&raw, now_ms)
}

/// 原本: deleteWebSession（ベストエフォート）。
pub async fn delete_web_session(client: Option<&BotApiClient>, sid: &str) {
    if let Some(client) = client {
        let _ = client.kv_delete(WEB_SESSIONS_NAMESPACE, sid).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_700_000_000_000;

    #[test]
    fn record_validation() {
        let raw = json!({
            "user_id": "42",
            "username": "ago",
            "access_token": "token",
            "expires_at": NOW + 1000,
            "avatar": null,
        });
        let record = validate_web_session_record(&raw, NOW).unwrap();
        assert_eq!(record.user_id, "42");
        assert_eq!(record.expires_at, NOW + 1000);
        assert_eq!(record.avatar, None);
        // 期限切れ・必須フィールド欠落は None。
        let expired = json!({"user_id": "42", "access_token": "t", "expires_at": NOW});
        assert!(validate_web_session_record(&expired, NOW).is_none());
        let no_token = json!({"user_id": "42", "expires_at": NOW + 1});
        assert!(validate_web_session_record(&no_token, NOW).is_none());
        let not_object = json!("nope");
        assert!(validate_web_session_record(&not_object, NOW).is_none());
    }

    #[test]
    fn record_json_shape() {
        let record = WebSessionRecord {
            user_id: "42".to_string(),
            username: "ago".to_string(),
            access_token: "token".to_string(),
            expires_at: NOW + SESSION_TTL_MS,
            avatar: Some("hash".to_string()),
        };
        let value = record.to_json();
        assert_eq!(value["expires_at"], json!(NOW + SESSION_TTL_MS));
        assert_eq!(value["avatar"], json!("hash"));
        // 往復で検証を通る。
        assert!(validate_web_session_record(&value, NOW).is_some());
    }

    #[test]
    fn random_hex_shape() {
        let hex = random_hex(32).unwrap();
        assert_eq!(hex.len(), 64);
        assert!(hex
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
        let state = random_hex(24).unwrap();
        assert_eq!(state.len(), 48);
    }
}
