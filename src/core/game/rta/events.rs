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

// UNIMPLEMENTED: project import `core.game.rta.common` has unresolved symbol(s): * (core/game/rta/events.py:18:0)

pub use crate::core::game::rta::common::DISBOARD_BOT_ID;
pub use crate::core::game::rta::common::DISOKU_BOT_ID;

// UNIMPLEMENTED: project import `core.game.rta.detect` has unresolved symbol(s): detect_event (core/game/rta/events.py:20:0)

// UNIMPLEMENTED: project import `core.game.rta.helpers` has unresolved symbol(s): _has_rich_content, _parse_dt, _rank_line, _snowflake_ts (core/game/rta/events.py:21:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.disboard_rta")))
}

pub struct EventsMixin {}
impl EventsMixin {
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
