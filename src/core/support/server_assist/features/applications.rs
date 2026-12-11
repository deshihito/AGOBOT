//! Staff application form with a review workflow.

use std::collections::HashMap;

use std::collections::HashSet;

fn __get_or(v: &serde_json::Value, k: &str, default: serde_json::Value) -> serde_json::Value {
    v.get(k).cloned().unwrap_or(default)
}
fn __str_of(v: &serde_json::Value) -> String {
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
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

// import asyncio (mapped)

// import logging (mapped)

// import time (mapped)

// import uuid (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/server_assist/features/applications.py:10:0)

pub use crate::core::support::server_assist::Feature;
// UNIMPLEMENTED: project import `core.support.server_assist` has unresolved symbol(s): register_persistent_views, get_settings, update_settings (core/support/server_assist/features/applications.py:12:0)

pub use crate::core::support::server_assist::ui::notice_line;
// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistFeatureView, channel_label (core/support/server_assist/features/applications.py:13:0)

// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistChannelSelect, AssistToggleButton, required_field (core/support/server_assist/features/applications.py:14:0)

pub use crate::core::support::messages::ASSIST_MANAGE_REQUIRED;

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (core/support/server_assist/features/applications.py:16:0)

pub const KEY: &str = "applications";

pub const APPLY_COOLDOWN: f64 = 30.0;

pub fn __data_DECIDED() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "accepted".to_string(),
            "denied".to_string(),
            "on_hold".to_string(),
        ])
    })
}

pub fn __global__entries() -> &'static std::sync::Mutex<Option<KVStore>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<KVStore>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn __global__cache() -> &'static std::sync::Mutex<()> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn __data__last_apply() -> &'static HashMap<(i64, i64), f64> {
    static DATA: std::sync::OnceLock<HashMap<(i64, i64), f64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

pub fn reset_cache() {
    *__global__entries().lock().unwrap() = None;
    *__global__cache().lock().unwrap() = None;
    _review_locks.clear();
    _dm_locks.clear();
    _apply_locks.clear();
    __data__last_apply().clear();
}

// UNIMPLEMENTED: function _review_lock: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/applications.py:50:0)

// UNIMPLEMENTED: function _dm_lock: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/applications.py:54:0)

// UNIMPLEMENTED: function _apply_lock: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/applications.py:58:0)

pub fn _store() -> KVStore {
    if __global__entries().lock().unwrap().clone().is_none() {
        *__global__entries().lock().unwrap() = Some(KVStore("server_assist_applications"));
    }
    __global__entries().lock().unwrap().clone().unwrap()
}

// UNIMPLEMENTED: function _cache_data: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/applications.py:69:0)

// UNIMPLEMENTED: function `_put_entry` has unannotated parameter(s): entry (core/support/server_assist/features/applications.py:76:0)

// UNIMPLEMENTED: function settings: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/applications.py:85:0)

pub fn _status_label(status: String) -> String {
    __str_of(&__get_or(
        &HashMap::from([
            ("pending".to_string(), "審査中"),
            ("accepted".to_string(), "承認"),
            ("denied".to_string(), "不承認"),
            ("on_hold".to_string(), "保留"),
        ]),
        status,
        serde_json::json!(status),
    ))
}

// UNIMPLEMENTED: function build_panel_embed: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/applications.py:103:0)

// UNIMPLEMENTED: function `build_application_embed` has unannotated parameter(s): entry (core/support/server_assist/features/applications.py:113:0)

// UNIMPLEMENTED: class ApplicationPanelView: inheritance from discord.ui.View is not supported in v1 (core/support/server_assist/features/applications.py:129:0)

// UNIMPLEMENTED: class ApplicationReviewView: inheritance from discord.ui.View is not supported in v1 (core/support/server_assist/features/applications.py:140:0)

// UNIMPLEMENTED: function `register_views` has unannotated parameter(s): cog (core/support/server_assist/features/applications.py:164:0)

// UNIMPLEMENTED: class ApplicationModal: inheritance from discord.ui.Modal is not supported in v1 (core/support/server_assist/features/applications.py:168:0)

// UNIMPLEMENTED: function `handle_create` has unannotated parameter(s): cog, interaction (core/support/server_assist/features/applications.py:246:0)

// UNIMPLEMENTED: function `_can_review` has unannotated parameter(s): interaction (core/support/server_assist/features/applications.py:255:0)

// UNIMPLEMENTED: function `handle_review` has unannotated parameter(s): cog, interaction (core/support/server_assist/features/applications.py:263:0)

// UNIMPLEMENTED: function `_notify_applicant` has unannotated parameter(s): cog, interaction, message, entry (core/support/server_assist/features/applications.py:307:0)

// UNIMPLEMENTED: class ApplicationPanelButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/applications.py:356:0)

// UNIMPLEMENTED: class ApplicationSettingsView: inheritance from AssistFeatureView is not supported in v1 (core/support/server_assist/features/applications.py:378:0)

// UNIMPLEMENTED: function `build_view` has unannotated parameter(s): cog (core/support/server_assist/features/applications.py:406:0)

pub fn main() {
    let mut logger = __XlateLogger::new("core.support.server_assist.features.applications");
    let mut FEATURE = Feature::new(
        KEY,
        "応募フォーム",
        "スタッフ応募を受け付け、レビュー担当が承認・不承認を選べます。",
        150,
        "core.support.server_assist.features.applications".to_string(),
    );
    // UNIMPLEMENTED: annotated assignment `_review_locks` has an unsupported type annotation (core/support/server_assist/features/applications.py:34:0)
    // UNIMPLEMENTED: annotated assignment `_dm_locks` has an unsupported type annotation (core/support/server_assist/features/applications.py:35:0)
    // UNIMPLEMENTED: annotated assignment `_apply_locks` has an unsupported type annotation (core/support/server_assist/features/applications.py:36:0)
}
