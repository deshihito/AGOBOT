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

// UNIMPLEMENTED: import `socket` has no Rust mapping (core/game/rta/entry.py:4:0)

// UNIMPLEMENTED: import `struct` has no Rust mapping (core/game/rta/entry.py:5:0)

// import time (mapped)

// import collections (mapped)

// UNIMPLEMENTED: import `concurrent.futures` has no Rust mapping (core/game/rta/entry.py:8:0)

// import dataclasses (mapped)

// import datetime (mapped)

// UNIMPLEMENTED: import `statistics` has no Rust mapping (core/game/rta/entry.py:11:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/rta/entry.py:12:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/rta/entry.py:13:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/rta/entry.py:14:0)

// UNIMPLEMENTED: project import `core.support.api_retry` has unresolved symbol(s): run_with_retry (core/game/rta/entry.py:15:0)

pub use crate::core::game::rta::clock::_query_ntp_offset;
pub use crate::core::game::rta::clock::_NTP_EPOCH_OFFSET;
// UNIMPLEMENTED: project import `core.game.rta.clock` has unresolved symbol(s): logger, _BoundedSet, DiscordClock, _unix_to_ntp_bytes, _ntp_bytes_to_unix, _ntp_offset_and_delay, _query_ntp_once (core/game/rta/entry.py:16:0)

pub use crate::core::game::rta::common::CLOCK_MIN_SAMPLES;
pub use crate::core::game::rta::common::CLOCK_STALE_AFTER;
pub use crate::core::game::rta::common::CLOCK_WINDOW;
pub use crate::core::game::rta::common::DCAFE_BOT_ID;
pub use crate::core::game::rta::common::DEFAULT_SEND_LEAD;
pub use crate::core::game::rta::common::DICOALL_BOT_ID;
pub use crate::core::game::rta::common::DISBOARD_BOT_ID;
pub use crate::core::game::rta::common::DISCOM_BOT_ID;
pub use crate::core::game::rta::common::DISCORD_EPOCH_MS;
pub use crate::core::game::rta::common::DISOKU_BOT_ID;
pub use crate::core::game::rta::common::DSIO_BOT_ID;
pub use crate::core::game::rta::common::MAX_SEND_ATTEMPTS;
pub use crate::core::game::rta::common::NTP_FRESH_SECONDS;
pub use crate::core::game::rta::common::NTP_REFRESH_SECONDS;
pub use crate::core::game::rta::common::PREP_LEAD;
pub use crate::core::game::rta::common::RECONCILE_SECONDS;
pub use crate::core::game::rta::common::REMINDER_ANCHOR;
pub use crate::core::game::rta::common::SABACHA_BOT_ID;
pub use crate::core::game::rta::common::SEND_MARGIN;
pub use crate::core::game::rta::common::SHARKBOT_BOT_ID;
pub use crate::core::game::rta::common::TAKASUMI_BOT_ID;
// UNIMPLEMENTED: project import `core.game.rta.common` has unresolved symbol(s): logger, COOLDOWN, STALE_SECONDS, PERMANENT_HTTP_STATUS, ACTION_CHOICES, EVENT_TYPE_CHOICES, LEADERBOARD_SCOPE_CHOICES, ALLOWED_CHANNEL_TYPES (core/game/rta/entry.py:17:0)

// UNIMPLEMENTED: project import `core.game.rta.detect` has unresolved symbol(s): logger, _JST, _named_field_next_time, _sabacha_next_time, detect_event (core/game/rta/entry.py:18:0)

pub use crate::core::game::rta::events::EventsMixin;
// UNIMPLEMENTED: project import `core.game.rta.events` has unresolved symbol(s): logger (core/game/rta/entry.py:19:0)

// UNIMPLEMENTED: project import `core.game.rta.helpers` has unresolved symbol(s): logger, _collect_embed_text, _collect_component_text, _collect_message_text, _has_rich_content, _white_embed, _snowflake_ts, _snowflake_datetime, _parse_dt, _rank_line, _interaction_id, _event_time, _timing_summary (core/game/rta/entry.py:20:0)

pub use crate::core::game::rta::reminder::ReminderMixin;
// UNIMPLEMENTED: project import `core.game.rta.reminder` has unresolved symbol(s): logger (core/game/rta/entry.py:21:0)

pub use crate::core::game::rta::settings::SettingsMixin;
// UNIMPLEMENTED: project import `core.game.rta.settings` has unresolved symbol(s): logger (core/game/rta/entry.py:22:0)

pub use crate::core::game::rta::types::_Reminder;
// UNIMPLEMENTED: project import `core.game.rta.types` has unresolved symbol(s): logger, _GONE (core/game/rta/entry.py:23:0)

// UNIMPLEMENTED: project import `core.game.rta.views` has unresolved symbol(s): logger, BumpRtaRoleView, RtaBoardView (core/game/rta/entry.py:24:0)

pub use crate::core::game::rta::worker::WorkerMixin;
// UNIMPLEMENTED: project import `core.game.rta.worker` has unresolved symbol(s): logger (core/game/rta/entry.py:25:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.disboard_rta")))
}

// UNIMPLEMENTED: class BumpRta: inheritance from SettingsMixin, ReminderMixin, WorkerMixin, EventsMixin, commands.Cog is not supported in v1 (core/game/rta/entry.py:30:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/rta/entry.py:71:0)

fn main() {}
