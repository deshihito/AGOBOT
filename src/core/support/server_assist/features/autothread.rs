//! Create a thread for every message in a configured channel.

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autothread.py:2:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autothread.py:4:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autothread.py:5:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autothread.py:7:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autothread.py:9:0)

// UNIMPLEMENTED: import core.support.server_assist (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autothread.py:11:0)

// UNIMPLEMENTED: import core.support.server_assist.ui (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autothread.py:12:0)

// UNIMPLEMENTED: import core.support.server_assist.ui (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autothread.py:13:0)

// UNIMPLEMENTED: import core.support.messages (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autothread.py:14:0)

const KEY: &str = "autothread";

const ARCHIVE_CHOICES: &[(i64, &str)] = &[
    (60, "1時間"),
    (1440, "1日"),
    (4320, "3日"),
    (10080, "1週間"),
];

const DEFAULT_ARCHIVE: i64 = 1440;

const SEEN_LIMIT: i64 = 1000;

const MAX_PENDING_TASKS: i64 = 100;

fn settings(guild_id: i64) -> HashMap<String, Any> {
    let mut raw = get_settings(guild_id, KEY);
    let mut channel_id = raw.get("channel_id");
    let mut archive = raw.get("archive_minutes");
    HashMap::from([
        ("enabled", bool(raw.get("enabled", false))),
        (
            "channel_id",
            if isinstance(channel_id, int) && !isinstance(channel_id, bool) {
                channel_id
            } else {
                ()
            },
        ),
        (
            "archive_minutes",
            if ARCHIVE_CHOICES.iter().any(|(k, _)| *k == archive) {
                archive
            } else {
                DEFAULT_ARCHIVE
            },
        ),
    ])
}

fn _thread_name(message: Any) -> String {
    let mut content = (getattr(message, "content", "") || "".to_string())
        .trim()
        .to_string();
    let mut first_line = if content {
        content.splitlines()[0].strip()
    } else {
        ""
    };
    first_line || "新しいスレッド"[unimplemented!()]
}

fn reset_state() {
    _seen.clear();
}

fn _remember(message_id: i64) -> bool {
    if _seen.contains(&message_id) {
        return false;
    }
    _seen[(message_id) as usize] = ();
    while (_seen.len() as i64) > SEEN_LIMIT {
        _seen.popitem();
    }
    true
}

// UNIMPLEMENTED: class AutoThreadArchiveSelect: inheritance from discord.ui.Select is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autothread.py:149:0)

// UNIMPLEMENTED: class AutoThreadSettingsView: inheritance from AssistFeatureView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autothread.py:173:0)

fn build_view(cog: Any, guild_id: i64) -> AutoThreadSettingsView {
    AutoThreadSettingsView::new(cog, guild_id)
}

fn main() {
    let mut logger = logging::getLogger(__name__);
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autothread.py:30:0)
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autothread.py:31:0)
    let mut FEATURE = Feature();
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autothread.py:76:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autothread.py:82:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autothread.py:91:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/autothread.py:103:0)
}
