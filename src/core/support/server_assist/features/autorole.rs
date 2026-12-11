//! Automatic role assignment for new members.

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

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/server_assist/features/autorole.py:7:0)

pub use crate::core::support::messages::ASSIST_MANAGE_REQUIRED;
pub use crate::core::support::messages::ROLE_HIERARCHY_ALREADY_SET;

pub use crate::core::support::server_assist::Feature;
// UNIMPLEMENTED: project import `core.support.server_assist` has unresolved symbol(s): can_assign_roles, get_settings, update_settings (core/support/server_assist/features/autorole.py:10:0)

pub use crate::core::support::server_assist::ui::notice_line;
// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistFeatureView (core/support/server_assist/features/autorole.py:11:0)

// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistChannelSelect, AssistToggleButton, required_field (core/support/server_assist/features/autorole.py:12:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.server_assist.features.autorole"))
}

pub const KEY: &str = "autorole";

pub const MAX_ROLES: i64 = 10;

// UNIMPLEMENTED: function settings: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/autorole.py:28:0)

// UNIMPLEMENTED: function `_is_default` has unannotated parameter(s): role (core/support/server_assist/features/autorole.py:43:0)

// UNIMPLEMENTED: function `_assignable_roles` has unannotated parameter(s): guild (core/support/server_assist/features/autorole.py:48:0)

// UNIMPLEMENTED: function `_resolve_roles` has unannotated parameter(s): guild (core/support/server_assist/features/autorole.py:65:0)

// UNIMPLEMENTED: function `apply_roles` has unannotated parameter(s): guild, member (core/support/server_assist/features/autorole.py:70:0)

// UNIMPLEMENTED: class AutoRoleSelect: inheritance from discord.ui.Select is not supported in v1 (core/support/server_assist/features/autorole.py:91:0)

// UNIMPLEMENTED: class AutoRoleBotsButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/autorole.py:134:0)

// UNIMPLEMENTED: class AutoRoleTestButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/autorole.py:150:0)

// UNIMPLEMENTED: function `_toggle_require` has unannotated parameter(s): view, interaction, value (core/support/server_assist/features/autorole.py:180:0)

// UNIMPLEMENTED: class AutoRoleSettingsView: inheritance from AssistFeatureView is not supported in v1 (core/support/server_assist/features/autorole.py:188:0)

// UNIMPLEMENTED: function `on_member_join` has unannotated parameter(s): cog, member (core/support/server_assist/features/autorole.py:222:0)

// UNIMPLEMENTED: function `build_view` has unannotated parameter(s): cog (core/support/server_assist/features/autorole.py:234:0)

pub fn main() {
    let mut FEATURE = Feature::new(
        KEY,
        "自動ロール",
        "メンバーが参加したときに、指定したロールを自動で付与します。",
        20,
        "core.support.server_assist.features.autorole".to_string(),
    );
}
