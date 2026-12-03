//! Webhookビルダーの純粋ロジック。
//! 元: core/support/server_assist/features/webhookbuilder.py
//!
//! 設定の正規化、Webhook 表示名のサニタイズ、アバター URL の検証を
//! 移植する。Webhook の取得・作成・実投稿は対象外。
//!
//! Python 版との差分: 表示名のサニタイズは正規表現 `(?i)discord` /
//! `(?i)clyde` の置換を、ASCII 大文字小文字を区別しない手続き的な
//! 走査で再現する（マッチは ASCII のため等価）。

use super::{setting_bool, Json};

pub const KEY: &str = "webhook";
pub const LABEL: &str = "Webhookビルダー";
pub const DESCRIPTION: &str = "Webhookを使って、名前とアイコンを変えたメッセージを投稿します。";
pub const ORDER: u32 = 95;

pub const WEBHOOK_NAME: &str = "AGOBOT-Webhook";
pub const POST_COOLDOWN: f64 = 3.0;

const ZWSP: char = '\u{200b}';

/// Webhookビルダーの設定（`settings` の正規化結果）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebhookSettings {
    pub enabled: bool,
    pub channel_id: Option<i64>,
}

/// `settings(guild_id)`: 生の設定 dict を正規化する。
/// channel_id は bool を除く `isinstance(int)` 判定。
pub fn settings(raw: &Json) -> WebhookSettings {
    WebhookSettings {
        enabled: setting_bool(raw, "enabled"),
        channel_id: raw.get("channel_id").and_then(|v| v.as_int()),
    }
}

/// 大文字小文字を区別せずに `needle` の出現箇所へゼロ幅スペースを差し込む。
/// `keep` はマッチの先頭からそのまま残す文字数で、残りの前に ZWSP を入れる
/// （Python 版の `re.sub` の置換関数と同じ）。
fn insert_zwsp(text: &str, needle: &str, keep: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    let needle_chars: Vec<char> = needle.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if i + needle_chars.len() <= chars.len()
            && chars[i..i + needle_chars.len()]
                .iter()
                .zip(needle_chars.iter())
                .all(|(a, b)| a.eq_ignore_ascii_case(b))
        {
            for (j, ch) in chars[i..i + needle_chars.len()].iter().enumerate() {
                if j == keep {
                    out.push(ZWSP);
                }
                out.push(*ch);
            }
            i += needle_chars.len();
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// `sanitize_username`: Webhook の表示名に使えない文字列を避ける。
/// "discord" / "clyde" にはゼロ幅スペースを差し込み、"everyone" / "here"
/// （小文字化して一致）には「さん」を付ける。80文字まで。
pub fn sanitize_username(name: Option<&str>) -> Option<String> {
    let text = name.unwrap_or("").trim();
    if text.is_empty() {
        return None;
    }
    let mut text = insert_zwsp(text, "discord", 4);
    text = insert_zwsp(&text, "clyde", 3);
    let lowered = text.to_lowercase();
    if lowered == "everyone" || lowered == "here" {
        text = format!("{}さん", text);
    }
    let truncated: String = text.chars().take(80).collect();
    let truncated = truncated.trim();
    if truncated.is_empty() {
        None
    } else {
        Some(truncated.to_string())
    }
}

/// `valid_avatar_url`: http(s) で始まる11文字以上の URL だけを通し、
/// 1000文字に切って返す。
pub fn valid_avatar_url(value: Option<&str>) -> Option<String> {
    let text = value.unwrap_or("").trim();
    if (text.starts_with("http://") || text.starts_with("https://")) && text.chars().count() > 10 {
        Some(text.chars().take(1000).collect())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::super::obj;
    use super::*;

    #[test]
    fn settings_matches_oracle() {
        let s = settings(&obj(vec![
            ("enabled", Json::Bool(true)),
            ("channel_id", Json::Int(4)),
        ]));
        assert_eq!(
            s,
            WebhookSettings {
                enabled: true,
                channel_id: Some(4)
            }
        );
        let s = settings(&obj(vec![("channel_id", Json::Bool(true))]));
        assert_eq!(s.channel_id, None);
    }

    #[test]
    fn sanitize_matches_oracle() {
        assert_eq!(sanitize_username(None), None);
        assert_eq!(sanitize_username(Some("")), None);
        assert_eq!(sanitize_username(Some("  ")), None);
        assert_eq!(
            sanitize_username(Some("Discord User")).as_deref(),
            Some("Disc\u{200b}ord User")
        );
        assert_eq!(
            sanitize_username(Some("DISCORD")).as_deref(),
            Some("DISC\u{200b}ORD")
        );
        assert_eq!(
            sanitize_username(Some("xdiscordy")).as_deref(),
            Some("xdisc\u{200b}ordy")
        );
        assert_eq!(
            sanitize_username(Some("Clyde")).as_deref(),
            Some("Cly\u{200b}de")
        );
        assert_eq!(
            sanitize_username(Some("clyde!")).as_deref(),
            Some("cly\u{200b}de!")
        );
        assert_eq!(
            sanitize_username(Some("everyone")).as_deref(),
            Some("everyoneさん")
        );
        assert_eq!(sanitize_username(Some("Here")).as_deref(), Some("Hereさん"));
        assert_eq!(
            sanitize_username(Some("hereさん")).as_deref(),
            Some("hereさん")
        );
        assert_eq!(
            sanitize_username(Some("my discord clyde name")).as_deref(),
            Some("my disc\u{200b}ord cly\u{200b}de name")
        );
        assert_eq!(sanitize_username(Some("disc")).as_deref(), Some("disc"));
        let long = sanitize_username(Some(&"ab".repeat(50))).unwrap();
        assert_eq!(long.chars().count(), 80);
    }

    #[test]
    fn avatar_url_matches_oracle() {
        assert_eq!(
            valid_avatar_url(Some("https://a.com/x.png")).as_deref(),
            Some("https://a.com/x.png")
        );
        assert_eq!(valid_avatar_url(Some("http://a.b")), None); // 10文字ちょうどは不可
        assert_eq!(valid_avatar_url(Some("ftp://x")), None);
        assert_eq!(valid_avatar_url(Some("")), None);
        assert_eq!(valid_avatar_url(None), None);
        assert_eq!(
            valid_avatar_url(Some("https://short")).as_deref(),
            Some("https://short")
        );
    }
}
