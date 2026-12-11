//! Sticky roles: restore a member's roles when they rejoin.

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

// import logging (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/server_assist/features/stickyroles.py:7:0)

pub use crate::core::support::server_assist::Feature;
// UNIMPLEMENTED: project import `core.support.server_assist` has unresolved symbol(s): get_settings, update_settings (core/support/server_assist/features/stickyroles.py:9:0)

pub use crate::core::support::server_assist::ui::notice_line;
// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistFeatureView (core/support/server_assist/features/stickyroles.py:10:0)

// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistChannelSelect, AssistToggleButton, required_field (core/support/server_assist/features/stickyroles.py:11:0)

pub use crate::core::support::messages::ASSIST_MANAGE_REQUIRED;

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (core/support/server_assist/features/stickyroles.py:13:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.server_assist.features.stickyroles"))
}

pub const KEY: &str = "stickyroles";

pub const MAX_ROLES: i64 = 25;

pub fn __global__entries() -> &'static std::sync::Mutex<Option<KVStore>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<KVStore>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn __global__cache() -> &'static std::sync::Mutex<Option<HashMap<String, Vec<i64>>>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<HashMap<String, Vec<i64>>>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn reset_cache() {
    *__global__entries().lock().unwrap() = None;
    *__global__cache().lock().unwrap() = None;
}

pub fn _store() -> KVStore {
    if __global__entries().lock().unwrap().clone().is_none() {
        *__global__entries().lock().unwrap() = Some(KVStore("server_assist_stickyroles"));
    }
    __global__entries().lock().unwrap().clone().unwrap()
}

pub async fn _cache_data() -> HashMap<String, Vec<i64>> {
    if __global__cache().lock().unwrap().clone().is_none() {
        *__global__cache().lock().unwrap() = Some(dict((_store().load_all()).await));
    }
    __global__cache().lock().unwrap().clone().unwrap()
}

pub fn _key(guild_id: i64, user_id: i64) -> String {
    format!("{}:{}", guild_id, user_id)
}

// UNIMPLEMENTED: function settings: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/stickyroles.py:56:0)

// UNIMPLEMENTED: function `_assignable_roles` has unannotated parameter(s): guild, roles (core/support/server_assist/features/stickyroles.py:64:0)

// UNIMPLEMENTED: function `on_member_remove` has unannotated parameter(s): cog, member (core/support/server_assist/features/stickyroles.py:81:0)

// UNIMPLEMENTED: function `on_member_join` has unannotated parameter(s): cog, member (core/support/server_assist/features/stickyroles.py:97:0)

// UNIMPLEMENTED: class StickySettingsView: inheritance from AssistFeatureView is not supported in v1 (core/support/server_assist/features/stickyroles.py:118:0)

// UNIMPLEMENTED: function `build_view` has unannotated parameter(s): cog (core/support/server_assist/features/stickyroles.py:142:0)

pub fn main() {
    let mut FEATURE = Feature::new(
        KEY,
        "ロール復元",
        "退出したメンバーのロールを保存し、再参加時に戻します。",
        130,
        "core.support.server_assist.features.stickyroles".to_string(),
    );
}
