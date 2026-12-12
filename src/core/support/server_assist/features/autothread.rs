//! Create a thread for every message in a configured channel.

use std::collections::HashSet;

use serde_json::Value;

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

// import asyncio (mapped)

// import logging (mapped)

// import collections (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/server_assist/features/autothread.py:9:0)

pub use crate::core::support::server_assist::Feature;
// UNIMPLEMENTED: project import `core.support.server_assist` has unresolved symbol(s): get_settings, update_settings (core/support/server_assist/features/autothread.py:11:0)

pub use crate::core::support::server_assist::ui::notice_line;
// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistFeatureView, channel_label (core/support/server_assist/features/autothread.py:12:0)

// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistChannelSelect, AssistToggleButton, required_field (core/support/server_assist/features/autothread.py:13:0)

pub use crate::core::support::messages::ASSIST_MANAGE_REQUIRED;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.server_assist.features.autothread"))
}

pub const KEY: &str = "autothread";

pub const ARCHIVE_CHOICES: &[(i64, &str)] = &[
    (60, "1時間"),
    (1440, "1日"),
    (4320, "3日"),
    (10080, "1週間"),
];

pub const DEFAULT_ARCHIVE: i64 = 1440;

pub const SEEN_LIMIT: i64 = 1000;

pub const MAX_PENDING_TASKS: i64 = 100;

pub fn __data__seen() -> &'static OrderedDict {
    static DATA: std::sync::OnceLock<OrderedDict> = std::sync::OnceLock::new();
    DATA.get_or_init(|| Vec::new())
}

pub fn __data__tasks() -> &'static HashSet<Value> {
    static DATA: std::sync::OnceLock<HashSet<Value>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::collections::HashSet::new())
}

// UNIMPLEMENTED: function settings: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/autothread.py:42:0)

// UNIMPLEMENTED: function `_thread_name` has unannotated parameter(s): message (core/support/server_assist/features/autothread.py:57:0)

pub fn reset_state() {
    __data__seen().clear();
}

pub fn _remember(message_id: i64) -> bool {
    if __data__seen().contains(&message_id) {
        return false;
    }
    // UNIMPLEMENTED: assignment target is unsupported (core/support/server_assist/features/autothread.py:70:4)
    while ((__data__seen()).len() as i64) > SEEN_LIMIT {
        __data__seen().popitem();
    }
    true
}

pub async fn drain() {
    if !(__data__tasks()).is_empty() {
        (todo!("UNIMPLEMENTED: `asyncio.gather()` requires an async runtime (tokio/async-std) and is unsupported")).await;
    }
}

// UNIMPLEMENTED: function `shutdown` has unannotated parameter(s): cog (core/support/server_assist/features/autothread.py:82:0)

// UNIMPLEMENTED: function `_create_thread` has unannotated parameter(s): message, guild_id, channel_id (core/support/server_assist/features/autothread.py:91:0)

// UNIMPLEMENTED: function `on_message` has unannotated parameter(s): cog, message (core/support/server_assist/features/autothread.py:103:0)

// UNIMPLEMENTED: class AutoThreadArchiveSelect: inheritance from discord.ui.Select is not supported in v1 (core/support/server_assist/features/autothread.py:149:0)

// UNIMPLEMENTED: class AutoThreadSettingsView: inheritance from AssistFeatureView is not supported in v1 (core/support/server_assist/features/autothread.py:173:0)

// UNIMPLEMENTED: function `build_view` has unannotated parameter(s): cog (core/support/server_assist/features/autothread.py:201:0)

pub fn main() {
    let mut FEATURE = Feature::new(
        KEY.to_string(),
        "自動スレッド".to_string(),
        "指定したチャンネルの各メッセージにスレッドを作ります。".to_string(),
        80,
        "core.support.server_assist.features.autothread".to_string(),
    );
}
