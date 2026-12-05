//! WORLD BOX のチャット（純粋ロジック＋クライアント側 API 形状）。
//!
//! 原本: deshihito/BOT web/lib/worldbox/chat.ts（174 行）を完全移植。
//! チャンネルは3つ: 近距離（proximity、その場限り・揮発）、全体
//! （global、揮発）、ユニオン（union、ギルドボードへ流れる掲示として保持）。
//! 保存・中継はサーバー側 API（/api/worldbox/chat）が正であり、ここでは
//! 検証・整形・表示可否・URL/ボディ形状だけを担う。

use serde_json::{json, Value};

use crate::net::encode_uri_component;

/// 本文の上限文字数（掲示板と同じ）。
pub const CHAT_TEXT_MAX: usize = 120;
/// Discord イベント通知の上限文字数。
pub const CHAT_EVENT_TEXT_MAX: usize = 240;
/// 表示名の上限文字数。
pub const CHAT_NAME_MAX: usize = 24;
/// 近距離チャットの届く半径（タイル）。
pub const CHAT_PROXIMITY_RANGE: f64 = 12.0;
/// 近距離メッセージの保持時間（揮発）。
pub const CHAT_PROXIMITY_TTL_MS: f64 = 60_000.0;
/// 全体メッセージの保持時間（揮発）。
pub const CHAT_GLOBAL_TTL_MS: f64 = 300_000.0;
/// ユニオンメッセージの保持時間（掲示として長く残す）。
pub const CHAT_UNION_TTL_MS: f64 = 24.0 * 60.0 * 60_000.0;
/// チャンネルごとの保持件数。
pub const CHAT_MAX_MESSAGES: usize = 50;
/// 連続投稿の最小間隔（ミリ秒）。
pub const CHAT_MIN_INTERVAL_MS: f64 = 1_500.0;
/// HUD に同時表示する件数（原本 WorldBoxClient の表示分）。
pub const CHAT_VISIBLE_MESSAGES: usize = 6;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChatChannel {
    Proximity,
    Global,
    Union,
}

impl ChatChannel {
    pub fn as_str(&self) -> &'static str {
        match self {
            ChatChannel::Proximity => "proximity",
            ChatChannel::Global => "global",
            ChatChannel::Union => "union",
        }
    }
    pub fn from_str(s: &str) -> Option<ChatChannel> {
        Some(match s {
            "proximity" => ChatChannel::Proximity,
            "global" => ChatChannel::Global,
            "union" => ChatChannel::Union,
            _ => return None,
        })
    }
    pub fn label(&self) -> &'static str {
        match self {
            ChatChannel::Proximity => "近距離",
            ChatChannel::Global => "全体",
            ChatChannel::Union => "ユニオン",
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct ChatMessage {
    pub id: String,
    pub channel: ChatChannel,
    pub name: String,
    pub text: String,
    pub at: f64,
    /// 送信者の位置（近距離の距離判定用。ユニオンでは使わない）。
    pub x: f64,
    pub y: f64,
    /// 送信者のいる空間（近距離/全体の混線防止）。
    pub space: String,
    /// ユニオンチャンネルの宛先ギルド ID。
    pub guild_id: Option<String>,
    /// Discord 側の投稿を取り込んだもの（Bot リレー）。
    pub source: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UnionChatMode {
    Global,
    Channel,
    None,
}

impl UnionChatMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            UnionChatMode::Global => "global",
            UnionChatMode::Channel => "channel",
            UnionChatMode::None => "none",
        }
    }
}

/// ユニオン掲示の Discord 連携モード設定。
#[derive(Clone, PartialEq, Debug)]
pub struct UnionChatSettings {
    pub mode: UnionChatMode,
    /// mode = "channel" のときの専用チャンネル ID。
    pub channel_id: Option<String>,
    pub updated_at: f64,
    /// ゲーム内イベント通知を Discord へ流すか（既定 true、false のときのみ保持）。
    pub events: Option<bool>,
}

fn fallback_settings() -> UnionChatSettings {
    UnionChatSettings {
        mode: UnionChatMode::None,
        channel_id: None,
        updated_at: 0.0,
        events: None,
    }
}

fn is_channel_id(s: &str) -> bool {
    (17..=20).contains(&s.len()) && s.chars().all(|c| c.is_ascii_digit())
}

/// JS の文字列長（UTF-16 コードユニット数）。
fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// JS の slice(0, max) 相当（UTF-16 単位で切り、サロゲート対は割らない）。
fn utf16_truncate(s: &str, max_units: usize) -> String {
    let mut used = 0usize;
    let mut out = String::new();
    for ch in s.chars() {
        let n = ch.len_utf16();
        if used + n > max_units {
            break;
        }
        used += n;
        out.push(ch);
    }
    out
}

fn finite_or_zero(v: Option<&Value>) -> f64 {
    v.and_then(|n| n.as_f64())
        .filter(|n| n.is_finite())
        .unwrap_or(0.0)
}

fn clean_text(raw: &str) -> String {
    let replaced: String = raw
        .chars()
        .map(|c| {
            if (c as u32) <= 0x1f || (c as u32) == 0x7f {
                ' '
            } else {
                c
            }
        })
        .collect();
    replaced.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 連携設定を解釈する。旧形式 { chatChannelId } は mode "channel"
/// （空なら "none"）として移行読込する。
pub fn parse_union_chat_settings(raw: &Value) -> UnionChatSettings {
    let Some(v) = raw.as_object() else {
        return fallback_settings();
    };
    let updated_at = v
        .get("updatedAt")
        .and_then(|n| n.as_f64())
        .filter(|n| n.is_finite())
        .unwrap_or(0.0);
    let events = if v.get("events").and_then(|b| b.as_bool()) == Some(false) {
        Some(false)
    } else {
        None
    };
    match v.get("mode").and_then(|m| m.as_str()) {
        Some("global") => {
            return UnionChatSettings {
                mode: UnionChatMode::Global,
                channel_id: None,
                updated_at,
                events,
            }
        }
        Some("none") => {
            return UnionChatSettings {
                mode: UnionChatMode::None,
                channel_id: None,
                updated_at,
                events,
            }
        }
        Some("channel") => {
            return match v.get("channelId").and_then(|c| c.as_str()) {
                Some(id) if is_channel_id(id) => UnionChatSettings {
                    mode: UnionChatMode::Channel,
                    channel_id: Some(id.to_string()),
                    updated_at,
                    events,
                },
                _ => UnionChatSettings {
                    events,
                    ..fallback_settings()
                },
            }
        }
        _ => {}
    }
    // 旧形式: chatChannelId の手入力
    if let Some(id) = v.get("chatChannelId").and_then(|c| c.as_str()) {
        if is_channel_id(id) {
            return UnionChatSettings {
                mode: UnionChatMode::Channel,
                channel_id: Some(id.to_string()),
                updated_at,
                events,
            };
        }
    }
    fallback_settings()
}

pub fn is_chat_channel(raw: &Value) -> Option<ChatChannel> {
    raw.as_str().and_then(ChatChannel::from_str)
}

/// 本文を検証・整形する。空・長すぎ・文字列でなければ None。
pub fn sanitize_chat_text(raw: &Value) -> Option<String> {
    let raw = raw.as_str()?;
    let text = clean_text(raw);
    if text.is_empty() || utf16_len(&text) > CHAT_TEXT_MAX {
        return None;
    }
    Some(text)
}

/// イベント通知テキストを整形する（最大 CHAT_EVENT_TEXT_MAX 文字）。
pub fn sanitize_event_text(raw: &Value) -> Option<String> {
    let raw = raw.as_str()?;
    let text = clean_text(raw);
    if text.is_empty() {
        return None;
    }
    Some(text.chars().take(CHAT_EVENT_TEXT_MAX).collect())
}

pub fn sanitize_chat_name(raw: &Value) -> String {
    let Some(raw) = raw.as_str() else {
        return String::new();
    };
    utf16_truncate(&clean_text(raw), CHAT_NAME_MAX)
}

/// 1件のメッセージとして解釈できれば整形して返す。
pub fn parse_chat_message(raw: &Value) -> Option<ChatMessage> {
    let v = raw.as_object()?;
    let channel = is_chat_channel(v.get("channel")?)?;
    let text = sanitize_chat_text(v.get("text")?)?;
    let id = v.get("id")?.as_str()?;
    if id.is_empty() || utf16_len(id) > 64 {
        return None;
    }
    let at = v
        .get("at")?
        .as_f64()
        .filter(|n| n.is_finite() && *n > 0.0)?;
    Some(ChatMessage {
        id: id.to_string(),
        channel,
        name: sanitize_chat_name(v.get("name").unwrap_or(&Value::Null)),
        text,
        at,
        x: finite_or_zero(v.get("x")),
        y: finite_or_zero(v.get("y")),
        space: v
            .get("space")
            .and_then(|s| s.as_str())
            .map(|s| utf16_truncate(s, 64))
            .unwrap_or_else(|| "world".to_string()),
        guild_id: v
            .get("guildId")
            .and_then(|s| s.as_str())
            .map(|s| utf16_truncate(s, 32)),
        source: if v.get("source").and_then(|s| s.as_str()) == Some("discord") {
            Some("discord".to_string())
        } else {
            None
        },
    })
}

/// API レスポンス（{ messages: [...] }）から表示用メッセージを取り出す。
/// サーバー応答は検証済みの形だが、原本クライアントが name/text/at/source
/// だけを読む表示用ビューも壊れた要素は落とす。
pub fn parse_chat_messages(raw: &Value) -> Vec<ChatMessage> {
    let Some(list) = raw.get("messages").and_then(|m| m.as_array()) else {
        return Vec::new();
    };
    list.iter().filter_map(parse_chat_message).collect()
}

pub fn chat_ttl_ms(channel: ChatChannel) -> f64 {
    match channel {
        ChatChannel::Proximity => CHAT_PROXIMITY_TTL_MS,
        ChatChannel::Global => CHAT_GLOBAL_TTL_MS,
        ChatChannel::Union => CHAT_UNION_TTL_MS,
    }
}

/// 保持期間を過ぎたものを落とし、新しい順に上限まで残す。
pub fn prune_chat_messages(
    messages: &[ChatMessage],
    channel: ChatChannel,
    now: f64,
) -> Vec<ChatMessage> {
    let ttl = chat_ttl_ms(channel);
    let mut kept: Vec<ChatMessage> = messages
        .iter()
        .filter(|m| m.channel == channel && now - m.at <= ttl)
        .cloned()
        .collect();
    kept.sort_by(|a, b| b.at.partial_cmp(&a.at).unwrap_or(std::cmp::Ordering::Equal));
    kept.truncate(CHAT_MAX_MESSAGES);
    kept
}

#[derive(Clone, PartialEq, Debug)]
pub struct ChatViewer {
    pub x: f64,
    pub y: f64,
    pub space: String,
    pub guild_id: Option<String>,
}

/// 読み手に見えるメッセージを返す。
/// 近距離は同じ空間で CHAT_PROXIMITY_RANGE 以内だけ。全体は同じ空間だけ
/// （ロビーとワールドで混ざらない）。ユニオンは同じギルドだけ。
pub fn visible_chat_messages(
    messages: &[ChatMessage],
    viewer: &ChatViewer,
    channel: ChatChannel,
    now: f64,
) -> Vec<ChatMessage> {
    let pruned = prune_chat_messages(messages, channel, now);
    match channel {
        ChatChannel::Proximity => pruned
            .into_iter()
            .filter(|m| {
                m.space == viewer.space
                    && (m.x - viewer.x).hypot(m.y - viewer.y) <= CHAT_PROXIMITY_RANGE
            })
            .collect(),
        ChatChannel::Global => pruned
            .into_iter()
            .filter(|m| m.space == viewer.space)
            .collect(),
        ChatChannel::Union => pruned
            .into_iter()
            .filter(|m| viewer.guild_id.is_some() && m.guild_id == viewer.guild_id)
            .collect(),
    }
}

/// HUD 表示用: 新しい順の配列から直近 CHAT_VISIBLE_MESSAGES 件を古い順へ。
pub fn hud_chat_lines(messages: &[ChatMessage]) -> Vec<&ChatMessage> {
    messages
        .iter()
        .take(CHAT_VISIBLE_MESSAGES)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect()
}

/// GET /api/worldbox/chat の URL（原本 WorldBoxClient の取得形）。
pub fn chat_get_url(channel: ChatChannel, space: &str) -> String {
    format!(
        "/api/worldbox/chat?channel={}&space={}",
        channel.as_str(),
        encode_uri_component(space)
    )
}

/// POST /api/worldbox/chat のボディ（原本 WorldBoxClient の送信形）。
pub fn chat_post_body(channel: ChatChannel, text: &str, space: &str) -> Value {
    json!({ "channel": channel.as_str(), "text": text, "space": space })
}

/// 送信可否（原本: 空でなく、最小間隔を過ぎていること）。
pub fn can_send_chat(text: &str, last_sent_at: f64, now: f64) -> bool {
    !text.trim().is_empty() && now - last_sent_at >= CHAT_MIN_INTERVAL_MS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(channel: ChatChannel, at: f64, x: f64, space: &str) -> ChatMessage {
        ChatMessage {
            id: format!("m{at}"),
            channel,
            name: "n".into(),
            text: "hi".into(),
            at,
            x,
            y: 0.0,
            space: space.into(),
            guild_id: None,
            source: None,
        }
    }

    #[test]
    fn sanitize_rules() {
        assert_eq!(
            sanitize_chat_text(&json!("  a\u{1}  b\tc ")),
            Some("a b c".to_string())
        );
        assert_eq!(sanitize_chat_text(&json!("   ")), None);
        assert_eq!(sanitize_chat_text(&json!(3)), None);
        let long = "a".repeat(121);
        assert_eq!(sanitize_chat_text(&json!(long)), None);
        assert_eq!(
            sanitize_chat_name(&json!("  abcdefghijklmnopqrstuvwxyz  ")).len(),
            24
        );
        assert_eq!(
            sanitize_event_text(&json!("x".repeat(300))).map(|s| s.chars().count()),
            Some(240)
        );
    }

    #[test]
    fn settings_parse_and_legacy() {
        let s = parse_union_chat_settings(
            &json!({ "mode": "channel", "channelId": "12345678901234567", "updatedAt": 5, "events": false }),
        );
        assert_eq!(s.mode, UnionChatMode::Channel);
        assert_eq!(s.channel_id.as_deref(), Some("12345678901234567"));
        assert_eq!(s.events, Some(false));
        let legacy = parse_union_chat_settings(&json!({ "chatChannelId": "123456789012345678" }));
        assert_eq!(legacy.mode, UnionChatMode::Channel);
        let bad = parse_union_chat_settings(&json!({ "mode": "channel", "channelId": "x" }));
        assert_eq!(bad.mode, UnionChatMode::None);
        assert_eq!(parse_union_chat_settings(&json!(null)), fallback_settings());
    }

    #[test]
    fn prune_and_visibility() {
        let now = 1_000_000.0;
        let msgs = vec![
            msg(ChatChannel::Proximity, now - 1_000.0, 3.0, "world"),
            msg(ChatChannel::Proximity, now - 2_000.0, 30.0, "world"),
            msg(ChatChannel::Proximity, now - 61_000.0, 1.0, "world"),
            msg(ChatChannel::Global, now - 1_000.0, 0.0, "lobby"),
        ];
        let viewer = ChatViewer {
            x: 0.0,
            y: 0.0,
            space: "world".into(),
            guild_id: None,
        };
        let vis = visible_chat_messages(&msgs, &viewer, ChatChannel::Proximity, now);
        assert_eq!(vis.len(), 1);
        assert_eq!(vis[0].x, 3.0);
        let glob = visible_chat_messages(&msgs, &viewer, ChatChannel::Global, now);
        assert!(glob.is_empty()); // 別空間は混ざらない
    }

    #[test]
    fn api_shapes() {
        assert_eq!(
            chat_get_url(ChatChannel::Union, "lobby 2"),
            "/api/worldbox/chat?channel=union&space=lobby%202"
        );
        assert_eq!(
            chat_post_body(ChatChannel::Global, "hi", "world"),
            json!({ "channel": "global", "text": "hi", "space": "world" })
        );
        assert!(can_send_chat(" hi ", 0.0, CHAT_MIN_INTERVAL_MS));
        assert!(!can_send_chat("hi", 100.0, 200.0));
        assert!(!can_send_chat("  ", 0.0, 99_999.0));
    }

    #[test]
    fn parse_message_validation() {
        let ok = parse_chat_message(&json!({
            "id": "a1", "channel": "global", "name": " n ", "text": " hello ",
            "at": 10, "x": 1, "y": 2, "space": "world", "source": "discord"
        }))
        .unwrap();
        assert_eq!(ok.text, "hello");
        assert_eq!(ok.source.as_deref(), Some("discord"));
        assert!(
            parse_chat_message(&json!({ "id": "a1", "channel": "x", "text": "hi", "at": 10 }))
                .is_none()
        );
        assert!(parse_chat_message(
            &json!({ "id": "a1", "channel": "global", "text": "hi", "at": 0 })
        )
        .is_none());
    }
}
