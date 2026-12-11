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
}

// import asyncio (mapped)

// import logging (mapped)

// import re (mapped)

// UNIMPLEMENTED: import `socket` has no Rust mapping (core/game/rta/types.py:4:0)

// UNIMPLEMENTED: import `struct` has no Rust mapping (core/game/rta/types.py:5:0)

// import time (mapped)

// import collections (mapped)

// UNIMPLEMENTED: import `concurrent.futures` has no Rust mapping (core/game/rta/types.py:8:0)

// import dataclasses (mapped)

// import datetime (mapped)

// UNIMPLEMENTED: import `statistics` has no Rust mapping (core/game/rta/types.py:11:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/rta/types.py:12:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/rta/types.py:13:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/rta/types.py:14:0)

// UNIMPLEMENTED: project import `core.support.api_retry` has unresolved symbol(s): run_with_retry (core/game/rta/types.py:15:0)

// UNIMPLEMENTED: project import `core.game.rta.common` has unresolved symbol(s): * (core/game/rta/types.py:17:0)

pub struct _Reminder {
    pub message_id: String,
    pub guild_id: i64,
    pub channel_id: i64,
    pub kind: String,
    pub due_ts: f64,
    pub overdue: bool,
}
impl _Reminder {
    pub fn new(
        message_id: String,
        guild_id: i64,
        channel_id: i64,
        kind: String,
        due_ts: f64,
        overdue: bool,
    ) -> Self {
        Self {
            message_id,
            guild_id,
            channel_id,
            kind,
            due_ts,
            overdue,
        }
    }
    // UNIMPLEMENTED: dataclass field with non-literal default or unsupported annotation (core/game/rta/types.py:27:4)
}

pub fn main() {
    let mut logger = __XlateLogger::new(&format!("{}", "cogs.disboard_rta"));
    let mut _GONE = object();
}
