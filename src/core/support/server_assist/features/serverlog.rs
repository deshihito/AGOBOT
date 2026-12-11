//! Server activity logs for joins, leaves, deletions, roles, and channels.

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

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/server_assist/features/serverlog.py:7:0)

// UNIMPLEMENTED: project import `core.channel_safety` has unresolved symbol(s): channel_display_name (core/support/server_assist/features/serverlog.py:9:0)

pub use crate::core::support::server_assist::Feature;
// UNIMPLEMENTED: project import `core.support.server_assist` has unresolved symbol(s): get_settings, update_settings (core/support/server_assist/features/serverlog.py:10:0)

pub use crate::core::support::server_assist::ui::notice_line;
// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistFeatureView, channel_label (core/support/server_assist/features/serverlog.py:11:0)

// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistChannelSelect, AssistToggleButton, required_field (core/support/server_assist/features/serverlog.py:12:0)

pub use crate::core::support::messages::ASSIST_MANAGE_REQUIRED;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.server_assist.features.serverlog"))
}

pub const KEY: &str = "serverlog";

// UNIMPLEMENTED: function settings: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/serverlog.py:28:0)

// UNIMPLEMENTED: function `_send` has unannotated parameter(s): guild, current, embed (core/support/server_assist/features/serverlog.py:41:0)

// UNIMPLEMENTED: function `_member_embed` has unannotated parameter(s): member (core/support/server_assist/features/serverlog.py:53:0)

// UNIMPLEMENTED: function `on_member_join` has unannotated parameter(s): cog, member (core/support/server_assist/features/serverlog.py:68:0)

// UNIMPLEMENTED: function `on_member_remove` has unannotated parameter(s): cog, member (core/support/server_assist/features/serverlog.py:75:0)

// UNIMPLEMENTED: function `on_message_delete` has unannotated parameter(s): cog, message (core/support/server_assist/features/serverlog.py:82:0)

// UNIMPLEMENTED: function `on_guild_role_create` has unannotated parameter(s): cog, role (core/support/server_assist/features/serverlog.py:105:0)

// UNIMPLEMENTED: function `on_guild_role_delete` has unannotated parameter(s): cog, role (core/support/server_assist/features/serverlog.py:115:0)

// UNIMPLEMENTED: function `on_guild_channel_create` has unannotated parameter(s): cog, channel (core/support/server_assist/features/serverlog.py:125:0)

// UNIMPLEMENTED: function `on_guild_channel_delete` has unannotated parameter(s): cog, channel (core/support/server_assist/features/serverlog.py:136:0)

// UNIMPLEMENTED: class ServerLogSettingsView: inheritance from AssistFeatureView is not supported in v1 (core/support/server_assist/features/serverlog.py:147:0)

// UNIMPLEMENTED: function `build_view` has unannotated parameter(s): cog (core/support/server_assist/features/serverlog.py:182:0)

pub fn main() {
    let mut FEATURE = Feature::new(
        KEY,
        "サーバーログ",
        "参加・退出、メッセージ削除、ロール/チャンネルの作成削除を記録します。",
        80,
        "core.support.server_assist.features.serverlog".to_string(),
    );
}
