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

// import asyncio (mapped)

// import logging (mapped)

// import re (mapped)

// UNIMPLEMENTED: import `socket` has no Rust mapping (core/game/rta/events.py:4:0)

// UNIMPLEMENTED: import `struct` has no Rust mapping (core/game/rta/events.py:5:0)

// import time (mapped)

// import collections (mapped)

// UNIMPLEMENTED: import `concurrent.futures` has no Rust mapping (core/game/rta/events.py:8:0)

// import dataclasses (mapped)

// import datetime (mapped)

// UNIMPLEMENTED: import `statistics` has no Rust mapping (core/game/rta/events.py:11:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/rta/events.py:12:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/rta/events.py:13:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/rta/events.py:14:0)

// project import `core` resolved via crate::

// UNIMPLEMENTED: project import `core.support.api_retry` has unresolved symbol(s): run_with_retry (core/game/rta/events.py:16:0)

pub use crate::core::game::rta::common::*;

pub use crate::core::game::rta::common::DISBOARD_BOT_ID;
pub use crate::core::game::rta::common::DISOKU_BOT_ID;

// UNIMPLEMENTED: project import `core.game.rta.detect` has unresolved symbol(s): detect_event (core/game/rta/events.py:20:0)

// UNIMPLEMENTED: project import `core.game.rta.helpers` has unresolved symbol(s): _has_rich_content, _parse_dt, _rank_line, _snowflake_ts (core/game/rta/events.py:21:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.disboard_rta")))
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct EventsMixin {}
impl EventsMixin {
    pub fn __xlate_placeholder() -> Self {
        Self {}
    }
    pub const _combined_write_disabled: bool = false;
    // UNIMPLEMENTED: decorator `@commands.Cog.listener()` is unsupported by default (core/game/rta/events.py:32:4)
    // UNIMPLEMENTED: function `on_message` has unannotated parameter(s): message (core/game/rta/events.py:32:4)
    // UNIMPLEMENTED: decorator `@commands.Cog.listener()` is unsupported by default (core/game/rta/events.py:41:4)
    // UNIMPLEMENTED: function `on_message_edit` has unannotated parameter(s): before, after (core/game/rta/events.py:41:4)
    // UNIMPLEMENTED: function `_handle_message` has unannotated parameter(s): message (core/game/rta/events.py:46:4)
    // UNIMPLEMENTED: function `_record_ranks` has unannotated parameter(s): gid, kind, elapsed, bump_message_id (core/game/rta/events.py:82:4)
    // UNIMPLEMENTED: function `_combined_ranks_fallback` has unannotated parameter(s): gid, elapsed (core/game/rta/events.py:150:4)
    // UNIMPLEMENTED: function `_record_rta_event` has unannotated parameter(s): message, kind, user_id, event_at (core/game/rta/events.py:226:4)
}

fn main() {}
