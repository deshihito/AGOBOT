//! WORLD BOX の Discord チャンネル連携設定の純粋ロジック（discord 非依存）。
//!
//! 連携レコードは Web 側（web/lib/worldbox/chat-online.ts の
//! loadUnionChatSettings / storeUnionChatSettings）と同一の bot_kv
//! 名前空間 ``worldbox_union_settings``（キー = ギルド ID）に置き、
//! 保存形式も Web と厳密に一致させる:
//!
//!     {"mode": "global" | "channel" | "none",
//!      "channelId": "<17〜20桁の文字列>" | null,
//!      "updatedAt": <ミリ秒エポック>}
//!
//! を JSON 文字列化したもの。解釈規則は Web の parseUnionChatSettings
//! （および Bot ワーカー core/general/circulation/worldbox_discord.py の
//! parse_union_link）と揃える: mode "global" / "none" は channelId を
//! 持たず、mode "channel" は正しい形式の channelId が必須、旧形式
//! { chatChannelId } は mode "channel" として移行読込する。

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/support/worldbox/link.py:19:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/support/worldbox/link.py:23:0)

const UNION_SETTINGS_NS: &str = "worldbox_union_settings";

const NATIONS_NS: &str = "worldbox_nations";

const LINK_MODES: (&str, &str, &str) = ("global", "channel", "none");

fn _as_dict(raw: Any) -> Option<HashMap<String, Any>> {
    if isinstance(raw, dict) {
        return Some(raw);
    }
    if isinstance(raw, str) {
        // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/support/worldbox/link.py:37:8)
        let mut parsed = serde_json::from_str::<serde_json::Value>(&raw).unwrap();
        return Some(if parsed.is_object() { parsed } else { () });
    }
    None
}

fn is_channel_id(value: Any) -> bool {
    isinstance(value, str) && bool(_CHANNEL_ID_RE.r#match(value))
}

fn parse_union_link(raw: Any) -> (String, Option<String>) {
    "連携設定を (mode, channelId) に解釈する。旧形式 chatChannelId も読む。\n\n    Web の parseUnionChatSettings と同じ規則。不正・未保存は (\"none\", None)。\n    ";
    let mut data = _as_dict(raw);
    if data == () {
        return ("none".to_string(), None);
    }
    let mut mode = data.get("mode");
    if mode == "global" {
        return ("global".to_string(), None);
    }
    if mode == "channel" {
        let mut channel_id = data.get("channelId");
        if is_channel_id(channel_id) {
            return ("channel".to_string(), Some(channel_id));
        }
        return ("none".to_string(), None);
    }
    if mode == "none" {
        return ("none".to_string(), None);
    }
    let mut legacy = data.get("chatChannelId");
    if is_channel_id(legacy) {
        return ("channel".to_string(), Some(legacy));
    }
    ("none".to_string(), None)
}

fn parse_union_events(raw: Any) -> bool {
    "イベント通知が有効か（明示的に false でない限り True）。";
    let mut data = _as_dict(raw);
    if data == () {
        return true;
    }
    data.get("events") != false
}

fn build_union_settings_record(
    mode: String,
    channel_id: Option<String>,
    now_ms: i64,
    events: Option<bool>,
) -> String {
    "保存用レコード（JSON 文字列）を Web の storeUnionChatSettings と\n    同じ形で組み立てる。\n\n    mode \"global\" / \"none\" では channelId は常に null。mode \"channel\" は\n    正しい形式の channel_id が必須で、無ければ ValueError。\n    ";
    if !LINK_MODES.contains(&mode) {
        // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/core/support/worldbox/link.py:91:8)
        panic!("raise");
    }
    if mode == "channel" {
        if !is_channel_id(channel_id) {
            // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/core/support/worldbox/link.py:94:12)
            panic!("raise");
        }
        let mut stored_id: Option<String> = channel_id;
    } else {
        stored_id = None;
    }
    let mut payload: HashMap<String, Any> = HashMap::from([
        ("mode", mode),
        ("channelId", stored_id),
        ("updatedAt", (now_ms as i64)),
    ]);
    if events == false {
        payload.insert("events", false);
    }
    serde_json::to_string(&payload).unwrap()
}

// UNIMPLEMENTED: function parse_nation_guild_ids: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/worldbox/link.py:108:0)

// UNIMPLEMENTED: function global_reuse_channel_id: parameter `global_channel_ids` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/worldbox/link.py:122:0)

// UNIMPLEMENTED: function build_link_status_fields: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/worldbox/link.py:135:0)

fn main() {
    let mut _CHANNEL_ID_RE = re::compile("^\\d{17,20}$");
}
