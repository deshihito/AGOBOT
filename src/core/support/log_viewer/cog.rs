use std::collections::HashSet;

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

// import io (mapped)

// import logging (mapped)

// import datetime (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/log_viewer/cog.py:4:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/support/log_viewer/cog.py:5:0)

pub use crate::core::support::emojis::FAILED;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.log_viewer")))
}

// UNIMPLEMENTED: project import `core.support.terminal.cog` has unresolved symbol(s): ALLOWED_USER_IDS (core/support/log_viewer/cog.py:10:0)

pub fn __data_VALID_LEVELS() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "DEBUG".to_string(),
            "INFO".to_string(),
            "WARNING".to_string(),
            "ERROR".to_string(),
            "CRITICAL".to_string(),
        ])
    })
}

// UNIMPLEMENTED: function `is_log_allowed` has unannotated parameter(s): ctx (core/support/log_viewer/cog.py:15:0)

// UNIMPLEMENTED: class LogViewer: inheritance from commands.Cog is not supported in v1 (core/support/log_viewer/cog.py:22:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/support/log_viewer/cog.py:156:0)

fn main() {}
