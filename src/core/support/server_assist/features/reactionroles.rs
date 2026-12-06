//! Reaction roles: map emoji reactions on a message to roles.

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/reactionroles.py:2:0)

// UNIMPLEMENTED: import core.support.emojis (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/reactionroles.py:3:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/reactionroles.py:5:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/reactionroles.py:7:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/reactionroles.py:9:0)

// UNIMPLEMENTED: import core.support.messages (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/reactionroles.py:11:0)

// UNIMPLEMENTED: import core.support.server_assist (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/reactionroles.py:12:0)

// UNIMPLEMENTED: import core.support.server_assist.ui (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/reactionroles.py:13:0)

// UNIMPLEMENTED: import core.support.server_assist.ui (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/reactionroles.py:14:0)

const KEY: &str = "reactionroles";

const MAX_MAPPINGS: i64 = 25;

fn settings(guild_id: i64) -> HashMap<String, Any> {
    let mut raw = get_settings(guild_id, KEY);
    let mut mappings: HashMap<String, i64> = HashMap::new();
    let mut raw_mappings = raw.get("mappings");
    if isinstance(raw_mappings, dict) {
        for (emoji, role_id) in raw_mappings.items() {
            // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/reactionroles.py:36:12)
            let mut role_int = (role_id as i64);
            let mut emoji_text = (emoji.to_string()).trim().to_string();
            if emoji_text && role_int > 0 {
                mappings.insert(emoji_text, role_int);
            }
        }
    }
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
        (
            "message_id",
            if isinstance(raw.get("message_id"), int) {
                raw.get("message_id")
            } else {
                ()
            },
        ),
        ("mappings", dict(list(mappings.iter())[unimplemented!()])),
    ])
}

fn parse_mappings(value: String) -> HashMap<String, i64> {
    let mut mappings: HashMap<String, i64> = HashMap::new();
    for token in re::split("[\\n,]+", value || "") {
        token = token.strip();
        if !token {
            continue;
        }
        let mut separator = if token.contains(&"=") {
            "="
        } else {
            if token.contains(&":") {
                ":"
            } else {
                ()
            }
        };
        if separator == () {
            // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/reactionroles.py:59:12)
            panic!("raise");
        }
        (emoji, role_text) = token.split(separator, 1);
        let mut emoji = emoji.strip();
        // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/reactionroles.py:62:8)
        let mut role_id = (role_text.strip() as i64);
        if !emoji || role_id <= 0 {
            // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/reactionroles.py:67:12)
            panic!("raise");
        }
        mappings.insert(emoji, role_id);
    }
    if (mappings.len() as i64) > MAX_MAPPINGS {
        // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/reactionroles.py:70:8)
        panic!("raise");
    }
    mappings
}

fn _emoji(value: String) -> Any {
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/reactionroles.py:75:4)
    return discord.PartialEmoji.from_str(value);
}

fn _role_allowed(guild: Any, role: Any) -> bool {
    if role == () || getattr(role, "managed", false) {
        return false;
    }
    let mut top_role = getattr(getattr(guild, "me", ()), "top_role", ());
    if top_role != () {
        // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/reactionroles.py:123:8)
        if role >= top_role {
            return false;
        }
    }
    true
}

// UNIMPLEMENTED: class ReactionRoleMessageButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/reactionroles.py:166:0)

// UNIMPLEMENTED: class ReactionRoleMappingButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/reactionroles.py:179:0)

// UNIMPLEMENTED: class ReactionRoleRefreshButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/reactionroles.py:194:0)

// UNIMPLEMENTED: class ReactionRoleMessageModal: inheritance from discord.ui.Modal is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/reactionroles.py:212:0)

// UNIMPLEMENTED: class ReactionRoleMappingModal: inheritance from discord.ui.Modal is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/reactionroles.py:241:0)

// UNIMPLEMENTED: function _toggle_require: parameter `view` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/reactionroles.py:279:0)

// UNIMPLEMENTED: class ReactionRoleSettingsView: inheritance from AssistFeatureView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/reactionroles.py:293:0)

fn build_view(cog: Any, guild_id: i64) -> ReactionRoleSettingsView {
    ReactionRoleSettingsView::new(cog, guild_id)
}

fn main() {
    let mut logger = logging::getLogger(__name__);
    let mut FEATURE = Feature();
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/reactionroles.py:81:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/reactionroles.py:91:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/reactionroles.py:108:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/reactionroles.py:131:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/reactionroles.py:158:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/reactionroles.py:162:0)
}
