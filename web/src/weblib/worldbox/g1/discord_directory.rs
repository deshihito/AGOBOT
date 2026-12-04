//! 原本 web/lib/worldbox/discord-directory.ts のうち、g1 の chat ルートが
//! 必要とする範囲（parseDiscordDirectory / resolveLinkedChannelId）の移植。

use serde_json::Value;

use super::chat::{is_snowflake_id, UnionChatSettings};
use super::presence::slice_utf16;

pub const DIRECTORY_MAX_CHANNELS: usize = 100;

#[derive(Debug, Clone, PartialEq)]
pub struct DiscordDirectoryChannel {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiscordDirectory {
    pub channels: Vec<DiscordDirectoryChannel>,
    /// そのサーバーのグローバルチャット連携チャンネル（無ければ None）。
    pub global_chat_channel_id: Option<String>,
    pub updated_at: i64,
}

/// 原本 parseDiscordDirectory。
pub fn parse_discord_directory(raw: &Value) -> Option<DiscordDirectory> {
    if !raw.is_object() {
        return None;
    }
    let list = raw.get("channels")?.as_array()?;
    let mut channels: Vec<DiscordDirectoryChannel> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for c in list {
        if !c.is_object() {
            continue;
        }
        let Some(id) = c.get("id").and_then(|v| v.as_str()) else {
            continue;
        };
        if !is_snowflake_id(id) || !seen.insert(id.to_string()) {
            continue;
        }
        let name = match c.get("name").and_then(|v| v.as_str()) {
            Some(n) if !n.is_empty() => slice_utf16(n, 100),
            _ => id.to_string(),
        };
        channels.push(DiscordDirectoryChannel {
            id: id.to_string(),
            name,
        });
        if channels.len() >= DIRECTORY_MAX_CHANNELS {
            break;
        }
    }
    let global_chat_channel_id = raw
        .get("globalChatChannelId")
        .and_then(|v| v.as_str())
        .filter(|id| is_snowflake_id(id))
        .map(str::to_string);
    let updated_at = match raw.get("updatedAt").and_then(|v| v.as_f64()) {
        Some(n) if n.is_finite() => n as i64,
        _ => 0,
    };
    Some(DiscordDirectory {
        channels,
        global_chat_channel_id,
        updated_at,
    })
}

/// 連携設定とディレクトリから、実際に使うチャンネル ID を解決する。
pub fn resolve_linked_channel_id(
    settings: &UnionChatSettings,
    directory: Option<&DiscordDirectory>,
) -> Option<String> {
    match settings.mode.as_str() {
        "channel" => settings.channel_id.clone(),
        "global" => directory.and_then(|d| d.global_chat_channel_id.clone()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn resolve_by_mode() {
        let settings = UnionChatSettings {
            mode: "global".into(),
            channel_id: None,
            updated_at: 0,
            events: None,
        };
        let dir = parse_discord_directory(&json!({
            "channels": [{ "id": "123456789012345678", "name": "chat" }],
            "globalChatChannelId": "123456789012345678",
            "updatedAt": 5
        }))
        .unwrap();
        assert_eq!(
            resolve_linked_channel_id(&settings, Some(&dir)).as_deref(),
            Some("123456789012345678")
        );
        assert_eq!(resolve_linked_channel_id(&settings, None), None);
    }
}
