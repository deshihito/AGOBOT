//! Warning panel: record a warning, log it, and notify the member.

use std::collections::HashMap;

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

// import datetime (mapped)

// import logging (mapped)

// import time (mapped)

// import uuid (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/server_assist/features/warnings.py:11:0)

pub use crate::core::support::server_assist::Feature;
// UNIMPLEMENTED: project import `core.support.server_assist` has unresolved symbol(s): as_int, get_settings, register_persistent_views, update_settings (core/support/server_assist/features/warnings.py:13:0)

pub use crate::core::support::server_assist::ui::notice_line;
// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistFeatureView, channel_label (core/support/server_assist/features/warnings.py:14:0)

// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistChannelSelect, AssistToggleButton, required_field (core/support/server_assist/features/warnings.py:15:0)

pub use crate::core::support::messages::ASSIST_MANAGE_REQUIRED;

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (core/support/server_assist/features/warnings.py:17:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.server_assist.features.warnings"))
}

pub const KEY: &str = "warnings";

pub const MAX_WARNINGS: i64 = 100;

pub const WARN_COOLDOWN: f64 = 3.0;

pub fn __global__entries() -> &'static std::sync::Mutex<Option<KVStore>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<KVStore>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn __global__cache() -> &'static std::sync::Mutex<()> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn __data__last_warn() -> &'static HashMap<(i64, i64, i64), f64> {
    static DATA: std::sync::OnceLock<HashMap<(i64, i64, i64), f64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

pub fn reset_cache() {
    *__global__entries().lock().unwrap() = None;
    *__global__cache().lock().unwrap() = None;
    _locks.clear();
    __data__last_warn().clear();
}

pub fn _store() -> KVStore {
    if __global__entries().lock().unwrap().clone().is_none() {
        *__global__entries().lock().unwrap() = Some(KVStore("server_assist_warnings"));
    }
    __global__entries().lock().unwrap().clone().unwrap()
}

// UNIMPLEMENTED: function _cache_data: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/warnings.py:54:0)

pub fn _cache_key(guild_id: i64, user_id: i64) -> String {
    format!("{}:{}", guild_id, user_id)
}

// UNIMPLEMENTED: function _lock: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/warnings.py:65:0)

pub const ESCALATION_ACTIONS: (&str, &str) = ("timeout", "kick");

pub const ESCALATION_THRESHOLDS: (i64, i64, i64, i64, i64) = (2, 3, 4, 5, 10);

pub const ESCALATION_PRESETS: ((&str, i64), (&str, i64), (&str, i64), (&str, i64)) = (
    ("timeout", 10),
    ("timeout", 60),
    ("timeout", 1440),
    ("kick", 0),
);

// UNIMPLEMENTED: function settings: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/warnings.py:75:0)

// UNIMPLEMENTED: function `escalation_action_for` has unannotated parameter(s): current (core/support/server_assist/features/warnings.py:94:0)

// UNIMPLEMENTED: function `escalation_label` has unannotated parameter(s): current (core/support/server_assist/features/warnings.py:104:0)

// UNIMPLEMENTED: function `apply_escalation` has unannotated parameter(s): guild, current (core/support/server_assist/features/warnings.py:111:0)

// UNIMPLEMENTED: function `can_warn` has unannotated parameter(s): interaction (core/support/server_assist/features/warnings.py:143:0)

// UNIMPLEMENTED: function build_panel_embed: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/warnings.py:157:0)

// UNIMPLEMENTED: function build_log_embed: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/warnings.py:168:0)

// UNIMPLEMENTED: function `_record` has unannotated parameter(s): warning (core/support/server_assist/features/warnings.py:182:0)

// UNIMPLEMENTED: class WarningMemberSelect: inheritance from discord.ui.UserSelect is not supported in v1 (core/support/server_assist/features/warnings.py:200:0)

// UNIMPLEMENTED: class WarningPanelView: inheritance from discord.ui.View is not supported in v1 (core/support/server_assist/features/warnings.py:224:0)

// UNIMPLEMENTED: function `register_views` has unannotated parameter(s): cog (core/support/server_assist/features/warnings.py:231:0)

// UNIMPLEMENTED: class WarningReasonModal: inheritance from discord.ui.Modal is not supported in v1 (core/support/server_assist/features/warnings.py:235:0)

// UNIMPLEMENTED: class WarningRoleSelect: inheritance from discord.ui.Select is not supported in v1 (core/support/server_assist/features/warnings.py:317:0)

// UNIMPLEMENTED: class WarningPanelButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/warnings.py:348:0)

// UNIMPLEMENTED: class WarningEscalationThresholdButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/warnings.py:370:0)

// UNIMPLEMENTED: class WarningEscalationActionButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/warnings.py:388:0)

// UNIMPLEMENTED: class WarningSettingsView: inheritance from AssistFeatureView is not supported in v1 (core/support/server_assist/features/warnings.py:413:0)

// UNIMPLEMENTED: function `build_view` has unannotated parameter(s): cog (core/support/server_assist/features/warnings.py:450:0)

pub fn main() {
    let mut FEATURE = Feature::new(
        KEY,
        "警告",
        "メンバーへの警告を記録し、ログとDMで通知します。",
        100,
        "core.support.server_assist.features.warnings".to_string(),
    );
    // UNIMPLEMENTED: annotated assignment `_locks` has an unsupported type annotation (core/support/server_assist/features/warnings.py:35:0)
}
