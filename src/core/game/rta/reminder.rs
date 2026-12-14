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

// import socket (unused stdlib erased)

// import struct (unused stdlib erased)

// import time (mapped)

// import collections (mapped)

// import concurrent.futures (unused stdlib erased)

// import dataclasses (mapped)

// import datetime (mapped)

// UNIMPLEMENTED: import `statistics` has no Rust mapping (core/game/rta/reminder.py:11:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/rta/reminder.py:12:0)

// import discord (subset mapped)

// import discord.ext (subset mapped)

// UNIMPLEMENTED: project import `core.support.api_retry` has unresolved symbol(s): run_with_retry (core/game/rta/reminder.py:15:0)

pub use crate::core::game::rta::common::*;

pub use crate::core::game::rta::common::DEFAULT_SEND_LEAD;
pub use crate::core::game::rta::common::MAX_SEND_ATTEMPTS;
pub use crate::core::game::rta::common::PREP_LEAD;
pub use crate::core::game::rta::common::SEND_MARGIN;

// UNIMPLEMENTED: project import `core.game.rta.helpers` has unresolved symbol(s): _timing_summary (core/game/rta/reminder.py:19:0)

pub use crate::core::game::rta::types::_Reminder;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.disboard_rta")))
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct ReminderMixin {}
impl ReminderMixin {
    pub fn __xlate_placeholder() -> Self {
        Self {}
    }
    // UNIMPLEMENTED: return type of `_send_lead` cannot be determined uniquely from its return statements (core/game/rta/reminder.py:26:4)
    // UNIMPLEMENTED: function `_observe_send` has unannotated parameter(s): source, started, message (core/game/rta/reminder.py:35:4)
    // UNIMPLEMENTED: function `_send_timed` has unannotated parameter(s): channel (core/game/rta/reminder.py:44:4)
    pub fn _register(&self, rem: crate::core::game::rta::types::_Reminder) -> bool {
        let mut mid = rem.message_id;
        if (self._timers.contains(&mid) || self._done.contains(&mid)) {
            return false;
        }
        // UNIMPLEMENTED: assignment target is unsupported (core/game/rta/reminder.py:55:8)
        // UNIMPLEMENTED: assignment target is unsupported (core/game/rta/reminder.py:56:8)
        true
    }
    // UNIMPLEMENTED: function `_cancel` has unannotated parameter(s): mid (core/game/rta/reminder.py:61:4)
    // UNIMPLEMENTED: function `_cancel_guild` has unannotated parameter(s): guild_id (core/game/rta/reminder.py:70:4)
    // UNIMPLEMENTED: function `_register_reminder` has unannotated parameter(s): message, user_id, kind, event_at, due_at (core/game/rta/reminder.py:76:4)
    // UNIMPLEMENTED: function `_persist_reminder` has unannotated parameter(s): rem, superseded (core/game/rta/reminder.py:98:4)
    // UNIMPLEMENTED: function `_start_rta_timer` has unannotated parameter(s): rem (core/game/rta/reminder.py:113:4)
    // UNIMPLEMENTED: function `_mark_sent` has unannotated parameter(s): message_ids (core/game/rta/reminder.py:129:4)
    // UNIMPLEMENTED: function `_sleep_until` has unannotated parameter(s): target_fn (core/game/rta/reminder.py:143:4)
    // UNIMPLEMENTED: return type of `_fire_target` cannot be determined uniquely from its return statements (core/game/rta/reminder.py:157:4)
    pub async fn _run_reminder(&self, mut rem: crate::core::game::rta::types::_Reminder) {
        let mut mid = rem.message_id;
        // UNIMPLEMENTED: `await` inside `try`/`except` with a cancellation-catching handler, a `finally`, or outside an async function is unsupported (Rust cancellation drops the future instead of raising CancelledError) (core/game/rta/reminder.py:163:8)
    }
    // UNIMPLEMENTED: return type of `_resolve_channel` cannot be determined uniquely from its return statements (core/game/rta/reminder.py:182:4)
    pub async fn _finish(
        &self,
        rem: crate::core::game::rta::types::_Reminder,
        reason: String,
        level: i64,
    ) {
        self._done.add(rem.message_id);
        __data_logger().log(
            level,
            "Reminder finished without a send: message=%s kind=%s reason=%s",
            rem.message_id,
            rem.kind,
            reason,
        );
        (self._mark_sent(vec![rem.message_id])).await;
    }
    // UNIMPLEMENTED: return type of `_prepare` cannot be determined uniquely from its return statements (core/game/rta/reminder.py:201:4)
    // UNIMPLEMENTED: function `_fire` has unannotated parameter(s): channel, embed, reference, role_id (core/game/rta/reminder.py:241:4)
}

fn main() {}
