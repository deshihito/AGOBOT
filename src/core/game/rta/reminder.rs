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

// import asyncio (mapped)

// import logging (mapped)

// import re (mapped)

// UNIMPLEMENTED: import `socket` has no Rust mapping (core/game/rta/reminder.py:4:0)

// UNIMPLEMENTED: import `struct` has no Rust mapping (core/game/rta/reminder.py:5:0)

// import time (mapped)

// import collections (mapped)

// UNIMPLEMENTED: import `concurrent.futures` has no Rust mapping (core/game/rta/reminder.py:8:0)

// import dataclasses (mapped)

// import datetime (mapped)

// UNIMPLEMENTED: import `statistics` has no Rust mapping (core/game/rta/reminder.py:11:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/rta/reminder.py:12:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/rta/reminder.py:13:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/rta/reminder.py:14:0)

// UNIMPLEMENTED: project import `core.support.api_retry` has unresolved symbol(s): run_with_retry (core/game/rta/reminder.py:15:0)

// UNIMPLEMENTED: project import `core.game.rta.common` has unresolved symbol(s): * (core/game/rta/reminder.py:17:0)

pub use crate::core::game::rta::common::DEFAULT_SEND_LEAD;
pub use crate::core::game::rta::common::MAX_SEND_ATTEMPTS;
pub use crate::core::game::rta::common::PREP_LEAD;
pub use crate::core::game::rta::common::SEND_MARGIN;
// UNIMPLEMENTED: project import `core.game.rta.common` has unresolved symbol(s): COOLDOWN, PERMANENT_HTTP_STATUS, STALE_SECONDS (core/game/rta/reminder.py:18:0)

// UNIMPLEMENTED: project import `core.game.rta.helpers` has unresolved symbol(s): _timing_summary (core/game/rta/reminder.py:19:0)

pub use crate::core::game::rta::types::_Reminder;
// UNIMPLEMENTED: project import `core.game.rta.types` has unresolved symbol(s): _GONE (core/game/rta/reminder.py:20:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.disboard_rta")))
}

pub struct ReminderMixin {}
impl ReminderMixin {
    // UNIMPLEMENTED: return type of `_send_lead` cannot be determined uniquely from its return statements (core/game/rta/reminder.py:26:4)
    // UNIMPLEMENTED: function `_observe_send` has unannotated parameter(s): source, started, message (core/game/rta/reminder.py:35:4)
    // UNIMPLEMENTED: function `_send_timed` has unannotated parameter(s): channel (core/game/rta/reminder.py:44:4)
    // UNIMPLEMENTED: function `_register` has unannotated parameter(s): rem (core/game/rta/reminder.py:51:4)
    // UNIMPLEMENTED: function `_cancel` has unannotated parameter(s): mid, mark_done (core/game/rta/reminder.py:61:4)
    // UNIMPLEMENTED: function `_cancel_guild` has unannotated parameter(s): guild_id (core/game/rta/reminder.py:70:4)
    // UNIMPLEMENTED: function `_register_reminder` has unannotated parameter(s): message, user_id, kind, event_at, due_at (core/game/rta/reminder.py:76:4)
    // UNIMPLEMENTED: function `_persist_reminder` has unannotated parameter(s): rem, superseded (core/game/rta/reminder.py:98:4)
    // UNIMPLEMENTED: function `_start_rta_timer` has unannotated parameter(s): rem (core/game/rta/reminder.py:113:4)
    // UNIMPLEMENTED: function `_mark_sent` has unannotated parameter(s): message_ids (core/game/rta/reminder.py:129:4)
    // UNIMPLEMENTED: function `_sleep_until` has unannotated parameter(s): target_fn (core/game/rta/reminder.py:143:4)
    // UNIMPLEMENTED: function `_fire_target` has unannotated parameter(s): rem (core/game/rta/reminder.py:157:4)
    // UNIMPLEMENTED: function `_run_reminder` has unannotated parameter(s): rem (core/game/rta/reminder.py:161:4)
    // UNIMPLEMENTED: function `_resolve_channel` has unannotated parameter(s): channel_id (core/game/rta/reminder.py:182:4)
    // UNIMPLEMENTED: function `_finish` has unannotated parameter(s): rem, reason, level (core/game/rta/reminder.py:194:4)
    // UNIMPLEMENTED: function `_prepare` has unannotated parameter(s): rem (core/game/rta/reminder.py:201:4)
    // UNIMPLEMENTED: function `_fire` has unannotated parameter(s): rem, channel, embed, reference, role_id (core/game/rta/reminder.py:241:4)
}

fn main() {}
