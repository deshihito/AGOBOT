//! 原本 web/lib/worldbox/chat.ts の移植（チャット純粋ロジック）。

use serde_json::{json, Value};

use super::presence::{replace_control_chars, slice_utf16};

/// 本文の上限文字数。
pub const CHAT_TEXT_MAX: usize = 120;
/// Discord イベント通知の上限文字数。
pub const CHAT_EVENT_TEXT_MAX: usize = 240;
/// 表示名の上限文字数。
pub const CHAT_NAME_MAX: usize = 24;
/// 近距離チャットの届く半径（タイル）。
pub const CHAT_PROXIMITY_RANGE: f64 = 12.0;
/// 近距離メッセージの保持時間（揮発）。
pub const CHAT_PROXIMITY_TTL_MS: i64 = 60_000;
/// 全体メッセージの保持時間（揮発）。
pub const CHAT_GLOBAL_TTL_MS: i64 = 300_000;
/// ユニオンメッセージの保持時間（掲示として長く残す）。
pub const CHAT_UNION_TTL_MS: i64 = 24 * 60 * 60_000;
/// チャンネルごとの保持件数。
pub const CHAT_MAX_MESSAGES: usize = 50;
/// 連続投稿の最小間隔（ミリ秒）。
pub const CHAT_MIN_INTERVAL_MS: i64 = 1_500;

pub const CHAT_CHANNELS: [&str; 3] = ["proximity", "global", "union"];

#[derive(Debug, Clone, PartialEq)]
pub struct ChatMessage {
    pub id: String,
    pub channel: String,
    pub name: String,
    pub text: String,
    pub at: i64,
    pub x: f64,
    pub y: f64,
    pub space: String,
    pub guild_id: Option<String>,
    /// Discord 側の投稿を取り込んだもの（Bot リレー）。
    pub from_discord: bool,
}

impl ChatMessage {
    /// 保存・応答用の JSON（原本のオブジェクト形。任意項目は有るときだけ）。
    pub fn to_json(&self) -> Value {
        let mut map = serde_json::Map::new();
        map.insert("id".into(), json!(self.id));
        map.insert("channel".into(), json!(self.channel));
        map.insert("name".into(), json!(self.name));
        map.insert("text".into(), json!(self.text));
        map.insert("at".into(), json!(self.at));
        map.insert("x".into(), json!(self.x));
        map.insert("y".into(), json!(self.y));
        map.insert("space".into(), json!(self.space));
        if let Some(guild_id) = &self.guild_id {
            map.insert("guildId".into(), json!(guild_id));
        }
        if self.from_discord {
            map.insert("source".into(), json!("discord"));
        }
        Value::Object(map)
    }
}

/// ユニオン掲示の Discord 連携設定。
#[derive(Debug, Clone, PartialEq)]
pub struct UnionChatSettings {
    pub mode: String,
    /// mode = "channel" のときの専用チャンネル ID。
    pub channel_id: Option<String>,
    pub updated_at: i64,
    /// ゲーム内イベント通知を Discord へ流すか（false のときだけ保持）。
    pub events: Option<bool>,
}

impl UnionChatSettings {
    pub fn fallback() -> Self {
        UnionChatSettings {
            mode: "none".to_string(),
            channel_id: None,
            updated_at: 0,
            events: None,
        }
    }
}

/// Discord ID 形式（/^\d{17,20}$/）。
pub fn is_snowflake_id(s: &str) -> bool {
    (17..=20).contains(&s.len()) && s.chars().all(|c| c.is_ascii_digit())
}

/// 連携設定を解釈する。旧形式 { chatChannelId } は mode "channel" として移行読込。
pub fn parse_union_chat_settings(raw: &Value) -> UnionChatSettings {
    let fallback = UnionChatSettings::fallback();
    if !raw.is_object() {
        return fallback;
    }
    let updated_at = match raw.get("updatedAt").and_then(|v| v.as_f64()) {
        Some(n) if n.is_finite() => n as i64,
        _ => 0,
    };
    let events = if raw.get("events") == Some(&Value::Bool(false)) {
        Some(false)
    } else {
        None
    };
    let with_events = |mut s: UnionChatSettings| {
        s.events = events;
        s
    };
    match raw.get("mode").and_then(|v| v.as_str()) {
        Some(m @ ("global" | "none")) => UnionChatSettings {
            mode: m.to_string(),
            channel_id: None,
            updated_at,
            events,
        },
        Some("channel") => match raw.get("channelId").and_then(|v| v.as_str()) {
            Some(id) if is_snowflake_id(id) => UnionChatSettings {
                mode: "channel".to_string(),
                channel_id: Some(id.to_string()),
                updated_at,
                events,
            },
            _ => with_events(fallback.clone()),
        },
        _ => {
            if let Some(id) = raw
                .get("chatChannelId")
                .and_then(|v| v.as_str())
                .filter(|id| is_snowflake_id(id))
            {
                return UnionChatSettings {
                    mode: "channel".to_string(),
                    channel_id: Some(id.to_string()),
                    updated_at,
                    events,
                };
            }
            fallback
        }
    }
}

/// チャンネル名として解釈できれば返す。
pub fn as_chat_channel(raw: Option<&Value>) -> Option<&str> {
    match raw.and_then(|v| v.as_str()) {
        Some(c @ ("proximity" | "global" | "union")) => Some(c),
        _ => None,
    }
}

fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// 制御文字を空白へ、空白列を1つへ畳む（原本 sanitize 系共通処理）。
fn normalize_text(raw: &str) -> String {
    let replaced = replace_control_chars(raw);
    let trimmed = replaced.trim();
    let mut out = String::with_capacity(trimmed.len());
    let mut in_ws = false;
    for c in trimmed.chars() {
        if c.is_whitespace() {
            if !in_ws {
                out.push(' ');
                in_ws = true;
            }
        } else {
            out.push(c);
            in_ws = false;
        }
    }
    out
}

/// 本文を検証・整形する。空・長すぎ・文字列でなければ None。
pub fn sanitize_chat_text(raw: Option<&Value>) -> Option<String> {
    let s = raw.and_then(|v| v.as_str())?;
    let text = normalize_text(s);
    if text.is_empty() || utf16_len(&text) > CHAT_TEXT_MAX {
        return None;
    }
    Some(text)
}

/// イベント通知テキストを整形する（最大 CHAT_EVENT_TEXT_MAX コードポイント）。
pub fn sanitize_event_text(raw: Option<&Value>) -> Option<String> {
    let s = raw.and_then(|v| v.as_str())?;
    let text = normalize_text(s);
    if text.is_empty() {
        return None;
    }
    Some(text.chars().take(CHAT_EVENT_TEXT_MAX).collect())
}

/// 表示名を整形する。
pub fn sanitize_chat_name(raw: Option<&Value>) -> String {
    let Some(s) = raw.and_then(|v| v.as_str()) else {
        return String::new();
    };
    slice_utf16(replace_control_chars(s).trim(), CHAT_NAME_MAX)
}

/// 1件のメッセージとして解釈できれば整形して返す。
pub fn parse_chat_message(raw: &Value) -> Option<ChatMessage> {
    if !raw.is_object() {
        return None;
    }
    let channel = as_chat_channel(raw.get("channel"))?.to_string();
    let text = sanitize_chat_text(raw.get("text"))?;
    let id = raw.get("id")?.as_str()?;
    if id.is_empty() || utf16_len(id) > 64 {
        return None;
    }
    let at = raw.get("at").and_then(|v| v.as_f64())?;
    if !at.is_finite() || at <= 0.0 {
        return None;
    }
    let num = |v: Option<&Value>| {
        v.and_then(|v| v.as_f64())
            .filter(|n| n.is_finite())
            .unwrap_or(0.0)
    };
    Some(ChatMessage {
        id: id.to_string(),
        channel,
        name: sanitize_chat_name(raw.get("name")),
        text,
        at: at as i64,
        x: num(raw.get("x")),
        y: num(raw.get("y")),
        space: raw
            .get("space")
            .and_then(|v| v.as_str())
            .map(|s| slice_utf16(s, 64))
            .unwrap_or_else(|| "world".to_string()),
        guild_id: raw
            .get("guildId")
            .and_then(|v| v.as_str())
            .map(|s| slice_utf16(s, 32)),
        from_discord: raw.get("source").and_then(|v| v.as_str()) == Some("discord"),
    })
}

/// チャンネルの保持時間。
pub fn chat_ttl_ms(channel: &str) -> i64 {
    match channel {
        "proximity" => CHAT_PROXIMITY_TTL_MS,
        "global" => CHAT_GLOBAL_TTL_MS,
        _ => CHAT_UNION_TTL_MS,
    }
}

/// 保持期間を過ぎたものを落とし、新しい順に上限まで残す。
pub fn prune_chat_messages(
    mut messages: Vec<ChatMessage>,
    channel: &str,
    now: i64,
) -> Vec<ChatMessage> {
    let ttl = chat_ttl_ms(channel);
    messages.retain(|m| m.channel == channel && now - m.at <= ttl);
    messages.sort_by_key(|m| std::cmp::Reverse(m.at));
    messages.truncate(CHAT_MAX_MESSAGES);
    messages
}

/// 読み手に見えるメッセージを返す。
pub fn visible_chat_messages(
    messages: Vec<ChatMessage>,
    viewer_x: f64,
    viewer_y: f64,
    viewer_space: &str,
    viewer_guild_id: Option<&str>,
    channel: &str,
    now: i64,
) -> Vec<ChatMessage> {
    let pruned = prune_chat_messages(messages, channel, now);
    match channel {
        "proximity" => pruned
            .into_iter()
            .filter(|m| {
                m.space == viewer_space
                    && (m.x - viewer_x).hypot(m.y - viewer_y) <= CHAT_PROXIMITY_RANGE
            })
            .collect(),
        "global" => pruned
            .into_iter()
            .filter(|m| m.space == viewer_space)
            .collect(),
        _ => pruned
            .into_iter()
            .filter(|m| viewer_guild_id.is_some() && m.guild_id.as_deref() == viewer_guild_id)
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_text_rules() {
        assert_eq!(
            sanitize_chat_text(Some(&json!("  hello\n world  "))),
            Some("hello world".to_string())
        );
        assert_eq!(sanitize_chat_text(Some(&json!("   "))), None);
        assert_eq!(sanitize_chat_text(Some(&json!(42))), None);
        let long = "a".repeat(121);
        assert_eq!(sanitize_chat_text(Some(&json!(long))), None);
    }

    #[test]
    fn union_settings_legacy_migration() {
        let s = parse_union_chat_settings(&json!({ "chatChannelId": "123456789012345678" }));
        assert_eq!(s.mode, "channel");
        assert_eq!(s.channel_id.as_deref(), Some("123456789012345678"));
        let s = parse_union_chat_settings(&json!({ "mode": "channel", "channelId": "x" }));
        assert_eq!(s.mode, "none");
        let s = parse_union_chat_settings(&json!({ "mode": "global", "events": false }));
        assert_eq!(s.mode, "global");
        assert_eq!(s.events, Some(false));
    }

    #[test]
    fn proximity_visibility() {
        let now = 1_000_000;
        let mk = |x: f64, space: &str| ChatMessage {
            id: "1".into(),
            channel: "proximity".into(),
            name: "n".into(),
            text: "hi".into(),
            at: now,
            x,
            y: 0.0,
            space: space.into(),
            guild_id: None,
            from_discord: false,
        };
        let msgs = vec![mk(5.0, "world"), mk(50.0, "world"), mk(5.0, "lobby")];
        let visible = visible_chat_messages(msgs, 0.0, 0.0, "world", None, "proximity", now);
        assert_eq!(visible.len(), 1);
    }
}
