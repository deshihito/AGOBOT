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

// UNIMPLEMENTED: import `socket` has no Rust mapping (core/game/rta/clock.py:4:0)

// UNIMPLEMENTED: import `struct` has no Rust mapping (core/game/rta/clock.py:5:0)

// import time (mapped)

// import collections (mapped)

// UNIMPLEMENTED: import `concurrent.futures` has no Rust mapping (core/game/rta/clock.py:8:0)

// import dataclasses (mapped)

// import datetime (mapped)

// UNIMPLEMENTED: import `statistics` has no Rust mapping (core/game/rta/clock.py:11:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/rta/clock.py:12:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/rta/clock.py:13:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/rta/clock.py:14:0)

// UNIMPLEMENTED: project import `core.support.api_retry` has unresolved symbol(s): run_with_retry (core/game/rta/clock.py:15:0)

// UNIMPLEMENTED: project import `core.game.rta.common` has unresolved symbol(s): * (core/game/rta/clock.py:17:0)

pub use crate::core::game::rta::common::CLOCK_MIN_SAMPLES;
pub use crate::core::game::rta::common::CLOCK_STALE_AFTER;
pub use crate::core::game::rta::common::CLOCK_WINDOW;
pub use crate::core::game::rta::common::NTP_FRESH_SECONDS;

// UNIMPLEMENTED: class _BoundedSet: field `_limit` has no usable type annotation (from the __init__ parameter) (core/game/rta/clock.py:23:0)

// UNIMPLEMENTED: class DiscordClock: field `_mono` has no usable type annotation (from the __init__ parameter) (core/game/rta/clock.py:40:0)

pub const _NTP_EPOCH_OFFSET: i64 = 2208988800;

// UNIMPLEMENTED: function `_unix_to_ntp_bytes` has unannotated parameter(s): ts (core/game/rta/clock.py:135:0)

// UNIMPLEMENTED: function `_ntp_bytes_to_unix` has unannotated parameter(s): raw (core/game/rta/clock.py:141:0)

// UNIMPLEMENTED: function `_ntp_offset_and_delay` has unannotated parameter(s): t1, t2, t3, t4 (core/game/rta/clock.py:146:0)

// UNIMPLEMENTED: function `_query_ntp_once` has unannotated parameter(s): addr, timeout (core/game/rta/clock.py:151:0)

// UNIMPLEMENTED: return type of `_query_ntp_offset` cannot be determined uniquely from its return statements (core/game/rta/clock.py:179:0)

pub fn main() {
    let mut logger = __XlateLogger::new(&format!("{}", "cogs.disboard_rta"));
}
