//! Sticky roles: restore a member's roles when they rejoin.

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stickyroles.py:2:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stickyroles.py:4:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stickyroles.py:5:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stickyroles.py:7:0)

// UNIMPLEMENTED: import core.support.server_assist (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stickyroles.py:9:0)

// UNIMPLEMENTED: import core.support.server_assist.ui (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stickyroles.py:10:0)

// UNIMPLEMENTED: import core.support.server_assist.ui (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stickyroles.py:11:0)

// UNIMPLEMENTED: import core.support.messages (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stickyroles.py:12:0)

// UNIMPLEMENTED: import core.support.storage (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stickyroles.py:13:0)

const KEY: &str = "stickyroles";

const MAX_ROLES: i64 = 25;

fn reset_cache() {
    // UNIMPLEMENTED: statement Global is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stickyroles.py:33:4)
    let mut _entries = ();
    let mut _cache = ();
}

fn _store() -> KVStore {
    // UNIMPLEMENTED: statement Global is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stickyroles.py:39:4)
    if _entries == () {
        let mut _entries = KVStore("server_assist_stickyroles");
    }
    _entries
}

fn _key(guild_id: i64, user_id: i64) -> String {
    format!("{}:{}", guild_id, user_id)
}

fn settings(guild_id: i64) -> HashMap<String, Any> {
    let mut raw = get_settings(guild_id, KEY);
    HashMap::from([
        ("enabled", bool(raw.get("enabled", false))),
        ("ignore_bots", bool(raw.get("ignore_bots", true))),
    ])
}

fn _assignable_roles(guild: Any, roles: Vec<Any>) -> Vec<Any> {
    let mut top = getattr(getattr(guild, "me", ()), "top_role", ());
    let mut result = vec![];
    for role in roles {
        if role == () || getattr(role, "is_default", || false)() || getattr(role, "managed", false)
        {
            continue;
        }
        if top != () {
            // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stickyroles.py:71:12)
            if role >= top {
                continue;
            }
        }
        if !result.contains(&role) {
            result.push(role);
        }
    }
    result[unimplemented!()]
}

// UNIMPLEMENTED: class StickySettingsView: inheritance from AssistFeatureView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stickyroles.py:118:0)

fn build_view(cog: Any, guild_id: i64) -> StickySettingsView {
    StickySettingsView::new(cog, guild_id)
}

fn main() {
    let mut logger = logging::getLogger(__name__);
    let mut FEATURE = Feature();
    let mut _entries: Option<KVStore> = None;
    let mut _cache: Option<HashMap<String, Vec<i64>>> = None;
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stickyroles.py:45:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stickyroles.py:81:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stickyroles.py:97:0)
}
