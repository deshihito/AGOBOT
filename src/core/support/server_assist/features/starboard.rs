//! Starboard: repost messages that receive enough star reactions.

#[derive(Clone, Debug)]
struct __XlateLogger {
    name: String,
}
fn __xlate_logger_levels() -> &'static std::sync::Mutex<std::collections::HashMap<String, i64>> {
    static LEVELS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, i64>>> =
        std::sync::OnceLock::new();
    LEVELS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}
impl __XlateLogger {
    fn new(name: impl AsRef<str>) -> Self {
        Self {
            name: name.as_ref().to_string(),
        }
    }
    fn set_level(&self, level: i64) {
        __xlate_logger_levels()
            .lock()
            .unwrap()
            .insert(self.name.clone(), level);
    }
    fn eff_level(&self) -> i64 {
        *__xlate_logger_levels()
            .lock()
            .unwrap()
            .get(&self.name)
            .unwrap_or(&30)
    }
    fn emit(&self, lvl: i64, msg: impl AsRef<str>) {
        if lvl >= self.eff_level() {
            eprintln!("{}", msg.as_ref());
        }
    }
    fn debug(&self, msg: impl AsRef<str>) {
        self.emit(10, msg);
    }
    fn info(&self, msg: impl AsRef<str>) {
        self.emit(20, msg);
    }
    fn warning(&self, msg: impl AsRef<str>) {
        self.emit(30, msg);
    }
    fn error(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
    fn critical(&self, msg: impl AsRef<str>) {
        self.emit(50, msg);
    }
    fn exception(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
}

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import logging (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/server_assist/features/starboard.py:8:0)

// UNIMPLEMENTED: project import `core.channel_safety` has unresolved symbol(s): channel_display_name (core/support/server_assist/features/starboard.py:10:0)

pub use crate::core::support::server_assist::Feature;
// UNIMPLEMENTED: project import `core.support.server_assist` has unresolved symbol(s): get_settings, update_settings (core/support/server_assist/features/starboard.py:11:0)

pub use crate::core::support::server_assist::ui::notice_line;
// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistFeatureView, channel_label (core/support/server_assist/features/starboard.py:12:0)

// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistChannelSelect, AssistToggleButton, channel_permission_check, required_field (core/support/server_assist/features/starboard.py:13:0)

pub use crate::core::support::messages::ASSIST_MANAGE_REQUIRED;

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (core/support/server_assist/features/starboard.py:15:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.server_assist.features.starboard"))
}

pub const KEY: &str = "starboard";

pub const DEFAULT_EMOJI: &str = "⭐";

pub const EMOJIS: &[&str] = &["⭐", "🌟", "✨", "❤️", "🔥", "👀"];

pub const MAX_DESCRIPTION: i64 = 1800;

pub fn __global__entries() -> &'static std::sync::Mutex<Option<KVStore>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<KVStore>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn __global__cache() -> &'static std::sync::Mutex<()> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn __global__cache_lock() -> &'static std::sync::Mutex<()> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn reset_cache() {
    *__global__entries().lock().unwrap() = None;
    *__global__cache().lock().unwrap() = None;
    *__global__cache_lock().lock().unwrap() = None;
    _locks.clear();
}

pub fn _entry_store() -> KVStore {
    if __global__entries().lock().unwrap().clone().is_none() {
        *__global__entries().lock().unwrap() = Some(KVStore("server_assist_starboard"));
    }
    __global__entries().lock().unwrap().clone().unwrap()
}

// UNIMPLEMENTED: function _entries_cache: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/starboard.py:54:0)

// UNIMPLEMENTED: function _lock_for: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/starboard.py:65:0)

pub fn _entry_key(guild_id: i64, message_id: i64) -> String {
    format!("{}:{}", guild_id, message_id)
}

// UNIMPLEMENTED: function `_put_entry` has unannotated parameter(s): entry (core/support/server_assist/features/starboard.py:73:0)

// UNIMPLEMENTED: function _pop_entry: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/starboard.py:80:0)

// UNIMPLEMENTED: function settings: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/starboard.py:89:0)

// UNIMPLEMENTED: function `_reaction_count` has unannotated parameter(s): message (core/support/server_assist/features/starboard.py:108:0)

// UNIMPLEMENTED: function `_author_icon` has unannotated parameter(s): message (core/support/server_assist/features/starboard.py:126:0)

// UNIMPLEMENTED: function `build_board_embed` has unannotated parameter(s): message (core/support/server_assist/features/starboard.py:132:0)

// UNIMPLEMENTED: class StarboardEmojiSelect: inheritance from discord.ui.Select is not supported in v1 (core/support/server_assist/features/starboard.py:160:0)

// UNIMPLEMENTED: class StarboardThresholdSelect: inheritance from discord.ui.Select is not supported in v1 (core/support/server_assist/features/starboard.py:183:0)

// UNIMPLEMENTED: class StarboardSelfButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/starboard.py:207:0)

// UNIMPLEMENTED: class StarboardSettingsView: inheritance from AssistFeatureView is not supported in v1 (core/support/server_assist/features/starboard.py:226:0)

// UNIMPLEMENTED: function `_delete_board` has unannotated parameter(s): guild, entry (core/support/server_assist/features/starboard.py:257:0)

// UNIMPLEMENTED: function `_handle` has unannotated parameter(s): cog, payload (core/support/server_assist/features/starboard.py:269:0)

// UNIMPLEMENTED: function `_handle_locked` has unannotated parameter(s): guild, payload, current, source_channel (core/support/server_assist/features/starboard.py:290:0)

// UNIMPLEMENTED: function `on_raw_reaction_add` has unannotated parameter(s): cog, payload (core/support/server_assist/features/starboard.py:337:0)

// UNIMPLEMENTED: function `on_raw_reaction_remove` has unannotated parameter(s): cog, payload (core/support/server_assist/features/starboard.py:341:0)

// UNIMPLEMENTED: function `on_raw_message_delete` has unannotated parameter(s): cog, payload (core/support/server_assist/features/starboard.py:345:0)

// UNIMPLEMENTED: function `build_view` has unannotated parameter(s): cog (core/support/server_assist/features/starboard.py:359:0)

pub fn main() {
    let mut FEATURE = Feature::new(
        KEY,
        "Starboard",
        "リアクションが集まったメッセージを、Starboardチャンネルへ転載します。",
        30,
        "core.support.server_assist.features.starboard".to_string(),
    );
    // UNIMPLEMENTED: annotated assignment `_locks` has an unsupported type annotation (core/support/server_assist/features/starboard.py:35:0)
}
