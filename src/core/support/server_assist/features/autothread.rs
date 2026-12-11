//! Create a thread for every message in a configured channel.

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
    if _tasks {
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
    // UNIMPLEMENTED: annotated assignment `_tasks` has an unsupported type annotation (core/support/server_assist/features/autothread.py:31:0)
    let mut FEATURE = Feature::new(
        KEY,
        "自動スレッド",
        "指定したチャンネルの各メッセージにスレッドを作ります。",
        80,
        "core.support.server_assist.features.autothread".to_string(),
    );
}
