//! Invite tracker: identify which invite a new member used.

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/invites.py:2:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/invites.py:4:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/invites.py:5:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/invites.py:6:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/invites.py:8:0)

// UNIMPLEMENTED: import core.support.server_assist (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/invites.py:10:0)

// UNIMPLEMENTED: import core.support.server_assist.ui (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/invites.py:11:0)

// UNIMPLEMENTED: import core.support.server_assist.ui (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/invites.py:12:0)

// UNIMPLEMENTED: import core.support.messages (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/invites.py:13:0)

const KEY: &str = "invites";

fn __data__invites() -> &'static HashMap<String, i64> {
    static DATA: std::sync::OnceLock<HashMap<String, i64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

fn reset_cache() {
    __data__invites().clear();
    _primed.clear();
}

fn _key(guild_id: i64, code: String) -> String {
    format!("{}:{}", guild_id, code)
}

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
    ])
}

fn _remember(invites: Vec<Any>) {
    for invite in invites {
        let mut guild = getattr(invite, "guild", ());
        let mut code = getattr(invite, "code", ());
        if guild == () || !code {
            continue;
        }
        __data__invites().insert(
            _key(guild.id, code),
            (getattr(invite, "uses", 0) || 0 as i64),
        );
    }
}

fn start_tasks(cog: Any) {
    let mut task = asyncio::create_task(prime(cog));
    getattr(cog, "_feature_tasks", vec![]).push(task);
}

// UNIMPLEMENTED: function build_embed: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/invites.py:84:0)

// UNIMPLEMENTED: class InviteSettingsView: inheritance from AssistFeatureView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/invites.py:148:0)

fn build_view(cog: Any, guild_id: i64) -> InviteSettingsView {
    InviteSettingsView::new(cog, guild_id)
}

fn main() {
    let mut logger = logging::getLogger(__name__);
    let mut FEATURE = Feature();
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/invites.py:28:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/invites.py:57:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/invites.py:73:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/invites.py:77:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/invites.py:111:0)
}
