fn __xlate_fmt_f64(__v: f64) -> String {
    if __v.is_nan() {
        return "nan".to_string();
    }
    if __v.is_infinite() {
        return if __v.is_sign_negative() {
            "-inf".to_string()
        } else {
            "inf".to_string()
        };
    }
    if __v == 0.0 {
        return if __v.is_sign_negative() {
            "-0.0".to_string()
        } else {
            "0.0".to_string()
        };
    }
    let __abs = __v.abs();
    if __abs >= 1e16 || __abs < 1e-4 {
        let __raw = format!("{:e}", __v);
        if let Some((__mant, __exp_str)) = __raw.split_once('e') {
            let __exp: i32 = __exp_str.parse().unwrap_or(0);
            let __sign = if __exp < 0 { '-' } else { '+' };
            let __exp_abs = __exp.abs();
            return if __exp_abs < 10 {
                format!("{}e{}0{}", __mant, __sign, __exp_abs)
            } else {
                format!("{}e{}{}", __mant, __sign, __exp_abs)
            };
        }
        return __raw;
    }
    let __s = format!("{}", __v);
    if !__s.contains('.') && !__s.contains('e') {
        format!("{}.0", __s)
    } else {
        __s
    }
}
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

#[derive(Clone, Debug, PartialEq)]
pub struct _Reminder {
    pub message_id: String,
    pub guild_id: i64,
    pub channel_id: i64,
    pub kind: String,
    pub due_ts: f64,
    pub overdue: bool,
}
impl std::fmt::Display for _Reminder {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "_Reminder(")?;
        write!(
            __f,
            "message_id='{}'",
            self.message_id.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "guild_id={}", self.guild_id)?;
        write!(__f, ", ")?;
        write!(__f, "channel_id={}", self.channel_id)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "kind='{}'",
            self.kind.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "due_ts={}", __xlate_fmt_f64(self.due_ts))?;
        write!(__f, ", ")?;
        write!(
            __f,
            "overdue={}",
            if self.overdue { "True" } else { "False" }
        )?;
        write!(__f, ")")
    }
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
