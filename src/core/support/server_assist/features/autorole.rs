//! Automatic role assignment for new members.

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autorole.py:2:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autorole.py:4:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autorole.py:5:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autorole.py:7:0)

// UNIMPLEMENTED: import core.support.messages (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autorole.py:9:0)

// UNIMPLEMENTED: import core.support.server_assist (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autorole.py:10:0)

// UNIMPLEMENTED: import core.support.server_assist.ui (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autorole.py:11:0)

// UNIMPLEMENTED: import core.support.server_assist.ui (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autorole.py:12:0)

const KEY: &str = "autorole";

const MAX_ROLES: i64 = 10;

fn settings(guild_id: i64) -> HashMap<String, Any> {
    let mut raw = get_settings(guild_id, KEY);
    let mut role_ids: Vec<i64> = vec![];
    let mut values = raw.get("role_ids");
    if isinstance(values, list) {
        for value in values {
            if isinstance(value, int) && !isinstance(value, bool) && !role_ids.contains(&value) {
                role_ids.push(value);
            }
        }
    }
    HashMap::from([
        ("enabled", bool(raw.get("enabled", false))),
        ("role_ids", role_ids[unimplemented!()]),
        ("include_bots", bool(raw.get("include_bots", false))),
    ])
}

fn _is_default(role: Any) -> bool {
    let mut marker = getattr(role, "is_default", false);
    bool(if callable(marker) { marker() } else { marker })
}

fn _assignable_roles(guild: Any, limit: Option<i64>) -> Vec<Any> {
    let mut me = getattr(guild, "me", ());
    let mut top = getattr(me, "top_role", ());
    let mut roles: Vec<Any> = vec![];
    for role in getattr(guild, "roles", vec![]) || vec![] {
        if _is_default(role) || getattr(role, "managed", false) {
            continue;
        }
        if top != () {
            // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autorole.py:56:12)
            if role >= top {
                continue;
            }
        }
        roles.push(role);
    }
    if limit != () {
        roles[unimplemented!()]
    } else {
        roles
    }
}

fn _resolve_roles(guild: Any, role_ids: Vec<i64>) -> Vec<Any> {
    let mut assignable = unimplemented!();
    role_ids
        .iter()
        .filter(|role_id| assignable.contains(&**role_id))
        .map(|role_id| assignable[(*role_id) as usize])
        .collect()
}

// UNIMPLEMENTED: class AutoRoleSelect: inheritance from discord.ui.Select is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autorole.py:91:0)

// UNIMPLEMENTED: class AutoRoleBotsButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autorole.py:134:0)

// UNIMPLEMENTED: class AutoRoleTestButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autorole.py:150:0)

// UNIMPLEMENTED: function _toggle_require: parameter `view` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autorole.py:180:0)

// UNIMPLEMENTED: class AutoRoleSettingsView: inheritance from AssistFeatureView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autorole.py:188:0)

fn build_view(cog: Any, guild_id: i64) -> AutoRoleSettingsView {
    AutoRoleSettingsView::new(cog, guild_id)
}

fn main() {
    let mut logger = logging::getLogger(__name__);
    let mut FEATURE = Feature();
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autorole.py:70:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autorole.py:222:0)
}
