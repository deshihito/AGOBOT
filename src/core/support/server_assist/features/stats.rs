//! Server stat voice-channel counters.

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stats.py:2:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stats.py:4:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stats.py:5:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stats.py:6:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stats.py:7:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stats.py:9:0)

// UNIMPLEMENTED: import core.support.server_assist (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stats.py:11:0)

// UNIMPLEMENTED: import core.support.server_assist.ui (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stats.py:12:0)

// UNIMPLEMENTED: import core.support.server_assist.ui (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stats.py:13:0)

// UNIMPLEMENTED: import core.support.messages (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stats.py:14:0)

const KEY: &str = "stats";

const INTERVAL_SECONDS: i64 = 600;

const MIN_RENAME_INTERVAL_SECONDS: i64 = 600;

const EDIT_TIMEOUT_SECONDS: i64 = 20;

const RATE_LIMIT_BLOCK_SECONDS: i64 = 3600;

fn settings(guild_id: i64) -> HashMap<String, Any> {
    let mut raw = get_settings(guild_id, KEY);
    fn channel_id(name: String) -> Option<i64> {
        Some(as_int(raw.get(name)))
    }
    HashMap::from([
        ("enabled", bool(raw.get("enabled", false))),
        ("member_channel_id", channel_id("member_channel_id")),
        ("online_channel_id", channel_id("online_channel_id")),
        ("boost_channel_id", channel_id("boost_channel_id")),
    ])
}

fn _counts(guild: Any) -> HashMap<String, i64> {
    let mut members = list(getattr(guild, "members", vec![]) || vec![]);
    let mut member_count = getattr(guild, "member_count", ());
    if !isinstance(member_count, int) {
        member_count = (members.len() as i64);
    }
    let mut online = members
        .iter()
        .filter(|member| {
            !getattr(**member, "bot", false)
                && getattr(**member, "status", ()) != discord.Status.offline
        })
        .count() as i64;
    let mut boosts = getattr(guild, "premium_subscription_count", 0) || 0;
    HashMap::from([
        ("member", member_count),
        ("online", online),
        ("boost", (boosts as i64)),
    ])
}

fn _as_epoch(value: Any) -> f64 {
    if isinstance(value, bool) || !isinstance(value, (int, float)) {
        return 0.0;
    }
    (value as f64)
}

fn _last_renames_by_channel(guild_id: i64) -> HashMap<i64, f64> {
    "チャンネルID → 前回改名試行の epoch 秒。\n\n    項目別（メンバー/オンライン等）ではなくチャンネル単位で持つ。\n    同じVCを複数項目に設定しても、上限はチャンネル側の予算を共有するため。\n    ";
    let mut raw = get_settings(guild_id, KEY);
    let mut stored = raw.get("last_rename_channels");
    let mut result: HashMap<i64, f64> = HashMap::new();
    if isinstance(stored, dict) {
        for (raw_id, raw_ts) in stored.items() {
            // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stats.py:83:12)
            let mut channel_id = (raw_id as i64);
            let mut epoch = _as_epoch(raw_ts);
            if epoch > 0.0 {
                result.insert(channel_id, epoch);
            }
        }
    }
    result
}

fn start_tasks(cog: Any) {
    let mut task = asyncio::create_task(_runner(cog));
    getattr(cog, "_feature_tasks", vec![]).push(task);
}

// UNIMPLEMENTED: class StatsRefreshButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stats.py:168:0)

// UNIMPLEMENTED: class StatsSettingsView: inheritance from AssistFeatureView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stats.py:188:0)

fn build_view(cog: Any, guild_id: i64) -> StatsSettingsView {
    StatsSettingsView::new(cog, guild_id)
}

fn main() {
    let mut logger = logging::getLogger(__name__);
    let mut FEATURE = Feature();
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stats.py:93:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stats.py:106:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/stats.py:153:0)
}
