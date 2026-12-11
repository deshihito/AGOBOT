//! Invite tracker: identify which invite a new member used.

use std::collections::HashMap;

use std::collections::HashSet;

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

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/server_assist/features/invites.py:8:0)

pub use crate::core::support::server_assist::Feature;
// UNIMPLEMENTED: project import `core.support.server_assist` has unresolved symbol(s): get_settings, update_settings (core/support/server_assist/features/invites.py:10:0)

pub use crate::core::support::server_assist::ui::notice_line;
// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistFeatureView, channel_label (core/support/server_assist/features/invites.py:11:0)

// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistChannelSelect, AssistToggleButton, required_field (core/support/server_assist/features/invites.py:12:0)

pub use crate::core::support::messages::ASSIST_MANAGE_REQUIRED;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.server_assist.features.invites"))
}

pub const KEY: &str = "invites";

pub fn __data__invites() -> &'static HashMap<String, i64> {
    static DATA: std::sync::OnceLock<HashMap<String, i64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

pub fn reset_cache() {
    __data__invites().clear();
    _primed.clear();
}

pub fn _key(guild_id: i64, code: String) -> String {
    format!("{}:{}", guild_id, code)
}

// UNIMPLEMENTED: function settings: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/invites.py:40:0)

// UNIMPLEMENTED: function `_remember` has unannotated parameter(s): invites (core/support/server_assist/features/invites.py:48:0)

// UNIMPLEMENTED: function `prime` has unannotated parameter(s): cog (core/support/server_assist/features/invites.py:57:0)

// UNIMPLEMENTED: function `start_tasks` has unannotated parameter(s): cog (core/support/server_assist/features/invites.py:68:0)

// UNIMPLEMENTED: function `on_invite_create` has unannotated parameter(s): cog, invite (core/support/server_assist/features/invites.py:73:0)

// UNIMPLEMENTED: function `on_invite_delete` has unannotated parameter(s): cog, invite (core/support/server_assist/features/invites.py:77:0)

// UNIMPLEMENTED: function `build_embed` has unannotated parameter(s): member, invite (core/support/server_assist/features/invites.py:84:0)

// UNIMPLEMENTED: function `on_member_join` has unannotated parameter(s): cog, member (core/support/server_assist/features/invites.py:111:0)

// UNIMPLEMENTED: class InviteSettingsView: inheritance from AssistFeatureView is not supported in v1 (core/support/server_assist/features/invites.py:148:0)

// UNIMPLEMENTED: function `build_view` has unannotated parameter(s): cog (core/support/server_assist/features/invites.py:173:0)

pub fn main() {
    let mut FEATURE = Feature::new(
        KEY,
        "招待トラッカー",
        "新しいメンバーがどの招待リンクから参加したかを記録します。",
        110,
        "core.support.server_assist.features.invites".to_string(),
    );
    let mut _primed: HashSet<i64> = std::collections::HashSet::new();
}
