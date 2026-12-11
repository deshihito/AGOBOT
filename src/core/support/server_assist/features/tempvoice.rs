//! Temporary voice channels with a persistent control panel.

use std::collections::HashMap;

fn __xlate_monotonic() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f64()
}
fn __xlate_time_sleep(secs: f64) {
    if secs < 0.0 {
        __xlate_raise(
            "ValueError",
            "sleep length must be non-negative".to_string(),
        );
    }
    std::thread::sleep(std::time::Duration::from_secs_f64(secs));
}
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

// import logging (mapped)

// import time (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/server_assist/features/tempvoice.py:8:0)

pub use crate::core::support::server_assist::Feature;
// UNIMPLEMENTED: project import `core.support.server_assist` has unresolved symbol(s): register_persistent_views, get_settings, update_settings (core/support/server_assist/features/tempvoice.py:10:0)

pub use crate::core::support::server_assist::ui::notice_line;
// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistFeatureView, channel_label (core/support/server_assist/features/tempvoice.py:11:0)

// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistChannelSelect, AssistToggleButton, required_field (core/support/server_assist/features/tempvoice.py:12:0)

pub use crate::core::support::messages::ASSIST_MANAGE_REQUIRED;

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (core/support/server_assist/features/tempvoice.py:14:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.server_assist.features.tempvoice"))
}

pub const KEY: &str = "tempvoice";

pub const DEFAULT_TEMPLATE: &str = "{user}のVC";

pub fn __global__entries() -> &'static std::sync::Mutex<Option<KVStore>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<KVStore>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn __global__cache() -> &'static std::sync::Mutex<()> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub const _CHANNEL_EDIT_WINDOW_SECONDS: i64 = 600;

pub const _CHANNEL_EDIT_MAX_PER_WINDOW: i64 = 2;

pub fn __data__channel_edit_claims() -> &'static HashMap<i64, Vec<f64>> {
    static DATA: std::sync::OnceLock<HashMap<i64, Vec<f64>>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

pub fn _claim_channel_edit(channel_id: i64) -> bool {
    let mut now = __xlate_monotonic();
    let mut claims = __data__channel_edit_claims()
        .get(&channel_id)
        .cloned()
        .unwrap_or(vec![])
        .iter()
        .filter(|ts| now - **ts < (_CHANNEL_EDIT_WINDOW_SECONDS as f64))
        .map(|ts| *ts)
        .collect::<Vec<_>>();
    if ((claims).len() as i64) >= _CHANNEL_EDIT_MAX_PER_WINDOW {
        __data__channel_edit_claims().insert(channel_id, claims);
        return false;
    }
    claims.push(now);
    __data__channel_edit_claims().insert(channel_id, claims);
    true
}

pub fn reset_cache() {
    *__global__entries().lock().unwrap() = None;
    *__global__cache().lock().unwrap() = None;
}

pub fn _entry_store() -> KVStore {
    if __global__entries().lock().unwrap().clone().is_none() {
        *__global__entries().lock().unwrap() = Some(KVStore("server_assist_tempvoice"));
    }
    __global__entries().lock().unwrap().clone().unwrap()
}

// UNIMPLEMENTED: function _entries_cache: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/tempvoice.py:67:0)

// UNIMPLEMENTED: function `_put_entry` has unannotated parameter(s): entry (core/support/server_assist/features/tempvoice.py:74:0)

// UNIMPLEMENTED: function _pop_entry: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/tempvoice.py:81:0)

// UNIMPLEMENTED: function _find_owned: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/tempvoice.py:90:0)

// UNIMPLEMENTED: function settings: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/tempvoice.py:97:0)

// UNIMPLEMENTED: function `_build_name` has unannotated parameter(s): member (core/support/server_assist/features/tempvoice.py:114:0)

// UNIMPLEMENTED: function `build_panel_embed` has unannotated parameter(s): channel (core/support/server_assist/features/tempvoice.py:122:0)

// UNIMPLEMENTED: class TempVoiceControlView: inheritance from discord.ui.View is not supported in v1 (core/support/server_assist/features/tempvoice.py:137:0)

// UNIMPLEMENTED: function `register_views` has unannotated parameter(s): cog (core/support/server_assist/features/tempvoice.py:168:0)

// UNIMPLEMENTED: function `_allowed` has unannotated parameter(s): interaction, entry (core/support/server_assist/features/tempvoice.py:172:0)

// UNIMPLEMENTED: function `_update_panel` has unannotated parameter(s): guild, channel, entry, cog (core/support/server_assist/features/tempvoice.py:183:0)

// UNIMPLEMENTED: function `_delete_temp` has unannotated parameter(s): guild, channel (core/support/server_assist/features/tempvoice.py:197:0)

// UNIMPLEMENTED: function `_create_temp` has unannotated parameter(s): cog, guild, member, join_channel, current (core/support/server_assist/features/tempvoice.py:211:0)

// UNIMPLEMENTED: function `on_voice_state_update` has unannotated parameter(s): cog, member, before, after (core/support/server_assist/features/tempvoice.py:252:0)

// UNIMPLEMENTED: function `handle_action` has unannotated parameter(s): cog, interaction (core/support/server_assist/features/tempvoice.py:275:0)

// UNIMPLEMENTED: class TempVoiceRenameModal: inheritance from discord.ui.Modal is not supported in v1 (core/support/server_assist/features/tempvoice.py:330:0)

// UNIMPLEMENTED: class TempVoiceLimitModal: inheritance from discord.ui.Modal is not supported in v1 (core/support/server_assist/features/tempvoice.py:363:0)

// UNIMPLEMENTED: class TempVoiceTemplateButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/tempvoice.py:400:0)

// UNIMPLEMENTED: class TempVoiceLimitButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/tempvoice.py:413:0)

// UNIMPLEMENTED: class TempVoiceTemplateModal: inheritance from discord.ui.Modal is not supported in v1 (core/support/server_assist/features/tempvoice.py:426:0)

// UNIMPLEMENTED: class TempVoiceDefaultLimitModal: inheritance from discord.ui.Modal is not supported in v1 (core/support/server_assist/features/tempvoice.py:450:0)

// UNIMPLEMENTED: class TempVoiceSettingsView: inheritance from AssistFeatureView is not supported in v1 (core/support/server_assist/features/tempvoice.py:476:0)

// UNIMPLEMENTED: function `build_view` has unannotated parameter(s): cog (core/support/server_assist/features/tempvoice.py:506:0)

pub fn main() {
    let mut FEATURE = Feature::new(
        KEY,
        "一時VC",
        "参加すると専用のボイスチャンネルを自動作成し、名前変更やロックができます。",
        50,
        "core.support.server_assist.features.tempvoice".to_string(),
    );
}
