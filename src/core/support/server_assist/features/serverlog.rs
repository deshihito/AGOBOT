//! Server activity logs for joins, leaves, deletions, roles, and channels.

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/serverlog.py:2:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/serverlog.py:4:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/serverlog.py:5:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/serverlog.py:7:0)

// UNIMPLEMENTED: import core.channel_safety (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/serverlog.py:9:0)

// UNIMPLEMENTED: import core.support.server_assist (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/serverlog.py:10:0)

// UNIMPLEMENTED: import core.support.server_assist.ui (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/serverlog.py:11:0)

// UNIMPLEMENTED: import core.support.server_assist.ui (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/serverlog.py:12:0)

// UNIMPLEMENTED: import core.support.messages (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/serverlog.py:13:0)

const KEY: &str = "serverlog";

fn settings(guild_id: i64) -> HashMap<String, Any> {
    let mut raw = get_settings(guild_id, KEY);
    HashMap::from([
        ("enabled", bool(raw.get("enabled", false))),
        (
            "channel_id",
            if isinstance(raw.get("channel_id"), int) {
                raw.get("channel_id")
            } else {
                ()
            },
        ),
        ("log_joins", bool(raw.get("log_joins", true))),
        ("log_leaves", bool(raw.get("log_leaves", true))),
        (
            "log_message_delete",
            bool(raw.get("log_message_delete", true)),
        ),
        ("log_roles", bool(raw.get("log_roles", true))),
        ("log_channels", bool(raw.get("log_channels", true))),
    ])
}

// UNIMPLEMENTED: function _member_embed: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/serverlog.py:53:0)

// UNIMPLEMENTED: class ServerLogSettingsView: inheritance from AssistFeatureView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/serverlog.py:147:0)

fn build_view(cog: Any, guild_id: i64) -> ServerLogSettingsView {
    ServerLogSettingsView::new(cog, guild_id)
}

fn main() {
    let mut logger = logging::getLogger(__name__);
    let mut FEATURE = Feature();
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/serverlog.py:41:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/serverlog.py:68:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/serverlog.py:75:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/serverlog.py:82:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/serverlog.py:105:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/serverlog.py:115:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/serverlog.py:125:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/serverlog.py:136:0)
}
