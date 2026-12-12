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
#[allow(dead_code)]
struct __XlateLogCapture {
    target: Option<String>,
    level: i64,
    records: Vec<(i64, String, String)>,
}
fn __xlate_log_captures() -> &'static std::sync::Mutex<Vec<__XlateLogCapture>> {
    static CAPTURES: std::sync::OnceLock<std::sync::Mutex<Vec<__XlateLogCapture>>> =
        std::sync::OnceLock::new();
    CAPTURES.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}
fn __xlate_log_capture_begin(__target: Option<String>, __level: i64) {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .push(__XlateLogCapture {
            target: __target,
            level: __level,
            records: Vec::new(),
        });
}
fn __xlate_log_capture_end() -> Vec<(i64, String, String)> {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .pop()
        .map(|__c| __c.records)
        .unwrap_or_default()
}
fn __xlate_log_level_name(__lvl: i64) -> String {
    match __lvl {
        10 => "DEBUG".to_string(),
        20 => "INFO".to_string(),
        30 => "WARNING".to_string(),
        40 => "ERROR".to_string(),
        50 => "CRITICAL".to_string(),
        _ => format!("Level {}", __lvl),
    }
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
        // assertLogs capture: a matching capture replaces the
        // handler chain (propagate=False in CPython), so matching
        // records are recorded and not printed.
        let mut __captured = false;
        {
            let mut __caps = __xlate_log_captures().lock().unwrap();
            for __cap in __caps.iter_mut() {
                let __matches = match &__cap.target {
                    None => true,
                    Some(__t) => &self.name == __t || self.name.starts_with(&format!("{}.", __t)),
                };
                if __matches {
                    __captured = true;
                    if lvl >= __cap.level {
                        __cap
                            .records
                            .push((lvl, self.name.clone(), msg.as_ref().to_string()));
                    }
                }
            }
        }
        if !__captured && lvl >= self.eff_level() {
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

// UNIMPLEMENTED: function `_send` has unannotated parameter(s): guild, current (core/support/server_assist/features/serverlog.py:41:0)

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
        KEY.to_string(),
        "サーバーログ".to_string(),
        "参加・退出、メッセージ削除、ロール/チャンネルの作成削除を記録します。".to_string(),
        80,
        "core.support.server_assist.features.serverlog".to_string(),
    );
}
