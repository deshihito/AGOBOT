//! Exact-match custom replies.

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/customreplies.py:2:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/customreplies.py:4:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/customreplies.py:5:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/customreplies.py:6:0)

// UNIMPLEMENTED: import uuid (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/customreplies.py:7:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/customreplies.py:8:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/customreplies.py:10:0)

// UNIMPLEMENTED: import core.support.panel_v2 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/customreplies.py:12:0)

// UNIMPLEMENTED: import core.support.server_assist (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/customreplies.py:13:0)

// UNIMPLEMENTED: import core.support.server_assist.ui (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/customreplies.py:14:0)

// UNIMPLEMENTED: import core.support.server_assist.ui (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/customreplies.py:15:0)

// UNIMPLEMENTED: import core.support.messages (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/customreplies.py:16:0)

const KEY: &str = "customreplies";

const MAX_REPLIES: i64 = 25;

const COOLDOWN_SECONDS: i64 = 3;

fn __data__last_sent() -> &'static HashMap<String, f64> {
    static DATA: std::sync::OnceLock<HashMap<String, f64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

fn reset_cache() {
    __data__last_sent().clear();
}

fn _normalize(raw: Any) -> Option<HashMap<String, Any>> {
    if !isinstance(raw, dict) {
        return None;
    }
    let mut trigger = (raw.get("trigger") || "".to_string()).trim().to_string();
    let mut response = (raw.get("response") || "".to_string()).trim().to_string();
    if trigger.is_empty() || response.is_empty() {
        return None;
    }
    let mut role_id = raw.get("role_id");
    let mut reaction = (raw.get("reaction") || "".to_string()).trim().to_string();
    Some(HashMap::from([
        (
            "id",
            (raw.get("id") || uuid::uuid4().hex[unimplemented!()].to_string()),
        ),
        ("trigger", trigger[unimplemented!()]),
        ("response", response[unimplemented!()]),
        (
            "role_id",
            if isinstance(role_id, int) && !isinstance(role_id, bool) {
                role_id
            } else {
                ()
            },
        ),
        (
            "match",
            if raw.get("match") == "contains" {
                "contains"
            } else {
                "exact"
            },
        ),
        ("reaction", reaction[unimplemented!()] || ()),
    ]))
}

fn _trigger_key(value: String) -> String {
    (value || "".to_string())
        .split_whitespace()
        .map(|__s| __s.to_string())
        .collect::<Vec<String>>()
        .join(" ")
        .casefold()
}

fn settings(guild_id: i64) -> HashMap<String, Any> {
    let mut raw = get_settings(guild_id, KEY);
    let mut replies = vec![];
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/customreplies.py:67:4)
    for item in raw.get("replies") || vec![] {
        let mut normalized = _normalize(item);
        if normalized == () {
            continue;
        }
        let mut trigger_key = _trigger_key(normalized["trigger"]);
        let mut dedupe_key = (trigger_key, normalized["match"]);
        if seen_triggers.contains(&dedupe_key) {
            continue;
        }
        seen_triggers.add(dedupe_key);
        replies.push(normalized);
    }
    let mut min_role_id = raw.get("min_role_id");
    HashMap::from([
        ("enabled", bool(raw.get("enabled", false))),
        ("replies", replies[unimplemented!()]),
        (
            "min_role_id",
            if isinstance(min_role_id, int) && !isinstance(min_role_id, bool) {
                min_role_id
            } else {
                ()
            },
        ),
    ])
}

const MIN_CONTAINS_TRIGGER_LENGTH: i64 = 2;

fn match_reply(
    replies: Vec<HashMap<String, Any>>,
    content: String,
) -> Option<HashMap<String, Any>> {
    let mut text = _trigger_key(content);
    if text.is_empty() {
        return None;
    }
    let mut exact = next(
        replies
            .iter()
            .filter(|reply| {
                **reply.get(&"match").cloned().unwrap_or("exact") == "exact"
                    && _trigger_key(**reply["trigger"]) == text
            })
            .map(|reply| *reply)
            .collect(),
        (),
    );
    if exact != () {
        return Some(exact);
    }
    let mut contains = replies
        .iter()
        .filter(|reply| {
            **reply.get(&"match").cloned() == "contains"
                && (_trigger_key(**reply["trigger"]).len() as i64) >= MIN_CONTAINS_TRIGGER_LENGTH
                && text.contains(_trigger_key(**reply["trigger"]))
        })
        .map(|reply| *reply)
        .collect();
    if !contains {
        return None;
    }
    Some(max(contains))
}

fn choose_response(response: String) -> String {
    "選択記法がある返信から、送信する候補を1つ選ぶ。\n\n    返信内容に ``:`` で始まる行がある場合だけ、各行を候補として扱う。\n    ``:`` のない通常行も候補に含め、候補行の先頭の ``:`` は取り除く。\n    記法がない既存の複数行返信は、従来どおり全文を返す。\n    ";
    let mut lines = response.splitlines();
    if !lines.iter().any(|line| *line.startswith(":")) {
        return response;
    }
    let mut candidates = lines
        .iter()
        .filter(|line| **line.startswith(":") || **line.strip())
        .map(|line| {
            if *line.startswith(":") {
                *line[unimplemented!()]
            } else {
                *line
            }
        })
        .collect();
    if candidates {
        random::choice(candidates)
    } else {
        response
    }
}

fn _has_min_role(author: Any, min_role_id: i64) -> bool {
    let mut permissions = getattr(author, "guild_permissions", ());
    if getattr(permissions, "administrator", false) || getattr(permissions, "manage_guild", false) {
        return true;
    }
    getattr(author, "roles", vec![])
        || vec![]
            .iter()
            .any(|role| getattr(*role, "id", ()) == min_role_id)
}

// UNIMPLEMENTED: class CustomReplySelect: inheritance from discord.ui.Select is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/customreplies.py:240:0)

// UNIMPLEMENTED: class CustomReplyRoleSelect: inheritance from discord.ui.RoleSelect is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/customreplies.py:263:0)

// UNIMPLEMENTED: class CustomReplyMinRoleSelect: inheritance from discord.ui.RoleSelect is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/customreplies.py:308:0)

// UNIMPLEMENTED: class CustomReplyAddButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/customreplies.py:343:0)

// UNIMPLEMENTED: class CustomReplyEditButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/customreplies.py:360:0)

// UNIMPLEMENTED: class CustomReplyDeleteButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/customreplies.py:376:0)

// UNIMPLEMENTED: class CustomReplyMatchButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/customreplies.py:397:0)

// UNIMPLEMENTED: class CustomReplyReactionButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/customreplies.py:427:0)

// UNIMPLEMENTED: class CustomReplyReactionModal: inheritance from discord.ui.Modal is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/customreplies.py:445:0)

// UNIMPLEMENTED: class CustomReplyModal: inheritance from discord.ui.Modal is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/customreplies.py:481:0)

// UNIMPLEMENTED: class CustomReplySettingsView: inheritance from AssistFeatureView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/customreplies.py:557:0)

fn build_view(cog: Any, guild_id: i64) -> CustomReplySettingsView {
    CustomReplySettingsView::new(cog, guild_id)
}

fn main() {
    let mut logger = logging::getLogger(__name__);
    let mut FEATURE = Feature();
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/customreplies.py:94:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/customreplies.py:156:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/customreplies.py:183:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/customreplies.py:199:0)
}
