//! Event RSVP panel with persistent buttons.

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:2:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:4:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:5:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:7:0)

// UNIMPLEMENTED: import uuid (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:8:0)

// UNIMPLEMENTED: import datetime (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:9:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:10:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:12:0)

// UNIMPLEMENTED: import core.support.server_assist (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:14:0)

// UNIMPLEMENTED: import core.support.server_assist.ui (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:15:0)

// UNIMPLEMENTED: import core.support.server_assist.ui (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:16:0)

// UNIMPLEMENTED: import core.support.messages (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:17:0)

// UNIMPLEMENTED: import core.support.storage (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:18:0)

const KEY: &str = "events";

const CREATE_COOLDOWN: f64 = 60.0;

const RSVP_COOLDOWN: f64 = 2.0;

const REFRESH_COOLDOWN: f64 = 2.0;

const CHOICES: (&str, &str, &str) = ("yes", "no", "maybe");

fn __data__last_create() -> &'static HashMap<(i64, i64), f64> {
    static DATA: std::sync::OnceLock<HashMap<(i64, i64), f64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

fn __data__last_rsvp() -> &'static HashMap<(i64, i64), f64> {
    static DATA: std::sync::OnceLock<HashMap<(i64, i64), f64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

fn __data__last_refresh() -> &'static HashMap<i64, f64> {
    static DATA: std::sync::OnceLock<HashMap<i64, f64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

fn reset_cache() {
    // UNIMPLEMENTED: statement Global is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:45:4)
    let mut _entries = ();
    let mut _cache = ();
    _locks.clear();
    __data__last_create().clear();
    __data__last_rsvp().clear();
    __data__last_refresh().clear();
}

fn _store() -> KVStore {
    // UNIMPLEMENTED: statement Global is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:55:4)
    if _entries == () {
        let mut _entries = KVStore("server_assist_events");
    }
    _entries
}

// UNIMPLEMENTED: function _lock: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:74:0)

fn settings(guild_id: i64) -> HashMap<String, Any> {
    let mut raw = get_settings(guild_id, KEY);
    HashMap::from([
        ("enabled", bool(raw.get("enabled", false))),
        ("channel_id", as_int(raw.get("channel_id"))),
        ("sync_scheduled", bool(raw.get("sync_scheduled", false))),
    ])
}

// UNIMPLEMENTED: function parse_start_time: parameter `now` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:94:0)

fn _users(entry: HashMap<String, Any>, field: String) -> Vec<i64> {
    let mut raw = entry.get(&field).cloned();
    if !isinstance(raw, list) {
        return vec![];
    }
    raw.iter()
        .filter(|user| isinstance(**user, int))
        .map(|user| (*user as i64))
        .collect()
}

fn _status_label(entry: HashMap<String, Any>) -> String {
    if entry.get(&"status").cloned() == "closed" {
        "終了".to_string()
    } else {
        "受付中".to_string()
    }
    .to_string()
}

// UNIMPLEMENTED: function build_panel_embed: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:176:0)

// UNIMPLEMENTED: function build_embed: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:187:0)

// UNIMPLEMENTED: class EventPanelView: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:211:0)

// UNIMPLEMENTED: class EventRsvpButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:222:0)

// UNIMPLEMENTED: class EventRsvpView: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:240:0)

fn register_views(cog: Any) {
    register_persistent_views(
        cog,
        "イベントの永続ビューを登録できませんでした",
        EventPanelView,
        EventRsvpView,
    );
}

// UNIMPLEMENTED: class EventCreateModal: inheritance from discord.ui.Modal is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:255:0)

// UNIMPLEMENTED: class EventPanelButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:437:0)

// UNIMPLEMENTED: class EventSettingsView: inheritance from AssistFeatureView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:459:0)

fn build_view(cog: Any, guild_id: i64) -> EventSettingsView {
    EventSettingsView::new(cog, guild_id)
}

fn main() {
    let mut logger = logging::getLogger(__name__);
    let mut FEATURE = Feature();
    let mut _entries: Option<KVStore> = None;
    let mut _cache: Option<HashMap<String, HashMap<String, Any>>> = None;
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:38:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:61:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:68:0)
    let mut JST = timezone(timedelta());
    let mut SCHEDULED_DEFAULT_DURATION = timedelta();
    let mut _FULL_DATE_RE =
        re::compile("(\\d{4})[/-](\\d{1,2})[/-](\\d{1,2})[ T](\\d{1,2}):(\\d{2})");
    let mut _SHORT_DATE_RE = re::compile("(\\d{1,2})/(\\d{1,2})[ T](\\d{1,2}):(\\d{2})");
    let mut _JP_DATE_RE = re::compile("(\\d{1,2})月(\\d{1,2})日\\s*(\\d{1,2}):(\\d{2})");
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:124:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:147:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:328:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:337:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:374:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:378:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/events.py:414:0)
}
