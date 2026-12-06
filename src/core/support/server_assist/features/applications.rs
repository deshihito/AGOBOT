//! Staff application form with a review workflow.

use std::collections::HashMap;

fn __get_or(v: &serde_json::Value, k: &str, default: serde_json::Value) -> serde_json::Value {
    v.get(k).cloned().unwrap_or(default)
}
fn __str_of(v: &serde_json::Value) -> String {
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
}

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:2:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:4:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:5:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:6:0)

// UNIMPLEMENTED: import uuid (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:7:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:8:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:10:0)

// UNIMPLEMENTED: import core.support.server_assist (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:12:0)

// UNIMPLEMENTED: import core.support.server_assist.ui (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:13:0)

// UNIMPLEMENTED: import core.support.server_assist.ui (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:14:0)

// UNIMPLEMENTED: import core.support.messages (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:15:0)

// UNIMPLEMENTED: import core.support.storage (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:16:0)

const KEY: &str = "applications";

const APPLY_COOLDOWN: f64 = 30.0;

fn __data__last_apply() -> &'static HashMap<(i64, i64), f64> {
    static DATA: std::sync::OnceLock<HashMap<(i64, i64), f64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

fn reset_cache() {
    // UNIMPLEMENTED: statement Global is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:41:4)
    let mut _entries = ();
    let mut _cache = ();
    _review_locks.clear();
    _dm_locks.clear();
    _apply_locks.clear();
    __data__last_apply().clear();
}

// UNIMPLEMENTED: function _review_lock: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:50:0)

// UNIMPLEMENTED: function _dm_lock: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:54:0)

// UNIMPLEMENTED: function _apply_lock: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:58:0)

fn _store() -> KVStore {
    // UNIMPLEMENTED: statement Global is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:63:4)
    if _entries == () {
        let mut _entries = KVStore("server_assist_applications");
    }
    _entries
}

fn settings(guild_id: i64) -> HashMap<String, Any> {
    let mut raw = get_settings(guild_id, KEY);
    HashMap::from([
        ("enabled", bool(raw.get("enabled", false))),
        (
            "panel_channel_id",
            if isinstance(raw.get("panel_channel_id"), int) {
                raw.get("panel_channel_id")
            } else {
                ()
            },
        ),
        (
            "review_channel_id",
            if isinstance(raw.get("review_channel_id"), int) {
                raw.get("review_channel_id")
            } else {
                ()
            },
        ),
    ])
}

fn _status_label(status: String) -> String {
    __str_of(&__get_or(
        &HashMap::from([
            ("pending", "審査中"),
            ("accepted", "承認"),
            ("denied", "不承認"),
            ("on_hold", "保留"),
        ]),
        status,
        status,
    ))
}

// UNIMPLEMENTED: function build_panel_embed: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:103:0)

// UNIMPLEMENTED: function build_application_embed: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:113:0)

// UNIMPLEMENTED: class ApplicationPanelView: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:129:0)

// UNIMPLEMENTED: class ApplicationReviewView: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:140:0)

fn register_views(cog: Any) {
    register_persistent_views(
        cog,
        "応募フォームの永続ビューを登録できませんでした",
        ApplicationPanelView,
        ApplicationReviewView,
    );
}

// UNIMPLEMENTED: class ApplicationModal: inheritance from discord.ui.Modal is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:168:0)

// UNIMPLEMENTED: function _can_review: parameter `interaction` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:255:0)

// UNIMPLEMENTED: class ApplicationPanelButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:356:0)

// UNIMPLEMENTED: class ApplicationSettingsView: inheritance from AssistFeatureView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:378:0)

fn build_view(cog: Any, guild_id: i64) -> ApplicationSettingsView {
    ApplicationSettingsView::new(cog, guild_id)
}

fn main() {
    let mut logger = logging::getLogger(__name__);
    let mut DECIDED = unimplemented!();
    let mut FEATURE = Feature();
    let mut _entries: Option<KVStore> = None;
    let mut _cache: Option<HashMap<String, HashMap<String, Any>>> = None;
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:34:0)
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:35:0)
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:36:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:69:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:76:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:246:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:263:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/server_assist/features/applications.py:307:0)
}
