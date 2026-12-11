//! Default-on Disboard bump / Dis速 up reminders and separate RTA leaderboards.
//!
//! Timing design
//! -------------
//! * Reminders are scheduled in memory (one asyncio task per reminder) instead of
//!   being discovered by polling the database every second.  The database is only
//!   the durable copy that is replayed after a restart (see ``_reconcile``).
//! * Everything needed for the send (enabled flag, channel, embed, reply
//!   reference) is resolved *before* the due time, so the time-critical part is a
//!   single ``channel.send`` with no database round trip in front of it.
//! * "Now" is Discord's clock, not the host clock.  Due times are Snowflake
//!   based, so ``DiscordClock`` derives the current Discord time from the
//!   Snowflake timestamps of live gateway messages plus ``time.monotonic()``.  A
//!   host clock that is seconds off (Raspberry Pi without RTC, late NTP step,
//!   VM resume) therefore cannot shift a reminder.  NTP is only a fallback.
//! * The measured delay between starting a request and Discord stamping the new
//!   message is fed back into the schedule, so the message is created at the due
//!   time instead of one request-latency after it.

use std::collections::HashMap;

#[derive(Debug, Clone)]
struct __XlateExc {
    kind: String,
    msg: String,
}
impl std::fmt::Display for __XlateExc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.msg)
    }
}
fn __xlate_install_exc_hook() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if info.payload().is::<__XlateExc>() {
                return;
            }
            prev(info);
        }));
    });
}
fn __xlate_raise(kind: &str, msg: String) -> ! {
    __xlate_install_exc_hook();
    std::panic::panic_any(__XlateExc {
        kind: kind.to_string(),
        msg,
    })
}
fn __xlate_exc_parent(kind: &str) -> Option<&'static str> {
    match kind {
        "ZeroDivisionError" | "OverflowError" | "FloatingPointError" => Some("ArithmeticError"),
        "IndexError" | "KeyError" => Some("LookupError"),
        "ModuleNotFoundError" => Some("ImportError"),
        "UnboundLocalError" => Some("NameError"),
        "NotImplementedError" | "RecursionError" => Some("RuntimeError"),
        "UnicodeDecodeError" | "UnicodeEncodeError" | "UnicodeTranslateError" => {
            Some("UnicodeError")
        }
        "UnicodeError" | "JSONDecodeError" => Some("ValueError"),
        "IndentationError" => Some("SyntaxError"),
        "TabError" => Some("IndentationError"),
        "BrokenPipeError"
        | "ConnectionAbortedError"
        | "ConnectionRefusedError"
        | "ConnectionResetError" => Some("ConnectionError"),
        "BlockingIOError" | "ChildProcessError" | "ConnectionError" | "FileExistsError"
        | "FileNotFoundError" | "InterruptedError" | "IsADirectoryError" | "NotADirectoryError"
        | "PermissionError" | "ProcessLookupError" | "TimeoutError" => Some("OSError"),
        "IOError" | "EnvironmentError" => Some("OSError"),
        "CalledProcessError" | "TimeoutExpired" => Some("SubprocessError"),
        "SubprocessError" => Some("Exception"),
        "ArithmeticError" | "AssertionError" | "AttributeError" | "BufferError" | "EOFError"
        | "ImportError" | "LookupError" | "MemoryError" | "NameError" | "OSError"
        | "ReferenceError" | "RuntimeError" | "StopIteration" | "StopAsyncIteration"
        | "SyntaxError" | "SystemError" | "TypeError" | "ValueError" | "Warning" | "Error" => {
            Some("Exception")
        }
        "EvalError" | "RangeError" | "URIError" => Some("Error"),
        "Exception" | "SystemExit" | "KeyboardInterrupt" | "GeneratorExit" => Some("BaseException"),
        _ => None,
    }
}
fn __xlate_exc_matches(exc: &__XlateExc, expected: &str) -> bool {
    if expected.is_empty() {
        return true;
    }
    expected.split('|').any(|target| {
        if target == "BaseException" {
            return true;
        }
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.as_str();
        loop {
            let cur_norm = if cur == "IOError" || cur == "EnvironmentError" {
                "OSError"
            } else {
                cur
            };
            if cur_norm == target_norm {
                return true;
            }
            match __xlate_exc_parent(cur) {
                Some(parent) => cur = parent,
                None => return false,
            }
        }
    })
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
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct __XlateTimedelta {
    total_us: i128,
}
impl __XlateTimedelta {
    fn new(days: i64, seconds: i64, microseconds: i64) -> Self {
        Self {
            total_us: (days as i128) * 86_400_000_000
                + (seconds as i128) * 1_000_000
                + (microseconds as i128),
        }
    }
    fn from_parts(
        days: i64,
        seconds: i64,
        microseconds: i64,
        milliseconds: i64,
        minutes: i64,
        hours: i64,
        weeks: i64,
    ) -> Self {
        Self {
            total_us: (weeks as i128) * 604_800_000_000
                + (days as i128) * 86_400_000_000
                + (hours as i128) * 3_600_000_000
                + (minutes as i128) * 60_000_000
                + (seconds as i128) * 1_000_000
                + (milliseconds as i128) * 1_000
                + (microseconds as i128),
        }
    }
    fn total_seconds(&self) -> f64 {
        (self.total_us as f64) / 1_000_000.0
    }
    fn days(&self) -> i64 {
        self.total_us.div_euclid(86_400_000_000) as i64
    }
}
impl std::ops::Add for __XlateTimedelta {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self {
            total_us: self.total_us + rhs.total_us,
        }
    }
}
impl std::ops::Sub for __XlateTimedelta {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self {
            total_us: self.total_us - rhs.total_us,
        }
    }
}
impl std::ops::Neg for __XlateTimedelta {
    type Output = Self;
    fn neg(self) -> Self {
        Self {
            total_us: -self.total_us,
        }
    }
}
impl std::fmt::Display for __XlateTimedelta {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let d = self.total_us.div_euclid(86_400_000_000);
        let rem = self.total_us.rem_euclid(86_400_000_000);
        let secs = rem / 1_000_000;
        let us = rem % 1_000_000;
        let hh = secs / 3600;
        let mm = (secs % 3600) / 60;
        let ss = secs % 60;
        if d != 0 {
            let unit = if d == 1 || d == -1 { "day" } else { "days" };
            if us != 0 {
                write!(f, "{} {}, {}:{:02}:{:02}.{:06}", d, unit, hh, mm, ss, us)
            } else {
                write!(f, "{} {}, {}:{:02}:{:02}", d, unit, hh, mm, ss)
            }
        } else if us != 0 {
            write!(f, "{}:{:02}:{:02}.{:06}", hh, mm, ss, us)
        } else {
            write!(f, "{}:{:02}:{:02}", hh, mm, ss)
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct __XlateDate {
    year: i64,
    month: i64,
    day: i64,
}
impl __XlateDate {
    fn new(year: i64, month: i64, day: i64) -> Self {
        if year < 1 || year > 9999 || month < 1 || month > 12 {
            __xlate_raise("ValueError", "date out of range".to_string());
        }
        let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
        let dim = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 => {
                if leap {
                    29
                } else {
                    28
                }
            }
            _ => 0,
        };
        if day < 1 || day > dim {
            __xlate_raise("ValueError", "day is out of range for month".to_string());
        }
        Self { year, month, day }
    }
    fn isoformat(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
    fn to_ordinal(&self) -> i64 {
        let y = self.year - if self.month <= 2 { 1 } else { 0 };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * (self.month + if self.month > 2 { -3 } else { 9 }) + 2) / 5 + self.day - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146097 + doe - 305
    }
    fn from_ordinal(ord: i64) -> Self {
        if ord < 1 || ord > 3652059 {
            __xlate_raise("OverflowError", "date value out of range".to_string());
        }
        let z = ord + 305;
        let era = z.div_euclid(146097);
        let doe = z - era * 146097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = mp + if mp < 10 { 3 } else { -9 };
        let y = y + if m <= 2 { 1 } else { 0 };
        Self {
            year: y,
            month: m,
            day: d,
        }
    }
}
impl std::ops::Sub<__XlateDate> for __XlateDate {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: __XlateDate) -> __XlateTimedelta {
        __XlateTimedelta::new(self.to_ordinal() - rhs.to_ordinal(), 0, 0)
    }
}
impl std::ops::Add<__XlateTimedelta> for __XlateDate {
    type Output = __XlateDate;
    fn add(self, rhs: __XlateTimedelta) -> __XlateDate {
        __XlateDate::from_ordinal(self.to_ordinal() + rhs.days())
    }
}
impl std::ops::Sub<__XlateTimedelta> for __XlateDate {
    type Output = __XlateDate;
    fn sub(self, rhs: __XlateTimedelta) -> __XlateDate {
        __XlateDate::from_ordinal(self.to_ordinal() - rhs.days())
    }
}
impl std::fmt::Display for __XlateDate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

// import asyncio (mapped)

// import logging (mapped)

// import re (mapped)

// UNIMPLEMENTED: import `socket` has no Rust mapping (core/game/rta/common.py:23:0)

// UNIMPLEMENTED: import `struct` has no Rust mapping (core/game/rta/common.py:24:0)

// import time (mapped)

// import collections (mapped)

// UNIMPLEMENTED: import `concurrent.futures` has no Rust mapping (core/game/rta/common.py:27:0)

// import dataclasses (mapped)

// import datetime (mapped)

// UNIMPLEMENTED: import `statistics` has no Rust mapping (core/game/rta/common.py:30:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/rta/common.py:32:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/rta/common.py:33:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/rta/common.py:34:0)

// UNIMPLEMENTED: project import `core.support.api_retry` has unresolved symbol(s): run_with_retry (core/game/rta/common.py:35:0)

pub const DISBOARD_BOT_ID: i64 = 302050872383242240;

pub const DISOKU_BOT_ID: i64 = 761562078095867916;

pub const SABACHA_BOT_ID: i64 = 1233072112139501608;

pub const TAKASUMI_BOT_ID: i64 = 981314695543783484;

pub const DICOALL_BOT_ID: i64 = 903541413298450462;

pub const DCAFE_BOT_ID: i64 = 850493201064132659;

pub const SHARKBOT_BOT_ID: i64 = 1322100616369147924;

pub const DSIO_BOT_ID: i64 = 341738423134060544;

pub const DISCOM_BOT_ID: i64 = 1454830591504814100;

pub const REMINDER_ANCHOR: &str = "latest";

pub const PREP_LEAD: f64 = 15.0;

pub const SEND_MARGIN: f64 = 0.03;

pub const DEFAULT_SEND_LEAD: f64 = 0.15;

pub const MAX_SEND_ATTEMPTS: i64 = 3;

pub const RECONCILE_SECONDS: i64 = 30;

pub const CLOCK_WINDOW: f64 = 600.0;

pub const CLOCK_MIN_SAMPLES: i64 = 5;

pub const CLOCK_STALE_AFTER: f64 = 1800.0;

pub const NTP_REFRESH_SECONDS: f64 = 300.0;

pub const NTP_FRESH_SECONDS: f64 = 900.0;

pub const DISCORD_EPOCH_MS: i64 = 1420070400000;

pub const RTA_BOARD_FILENAME: &str = "rta_leaderboard.png";

pub const SERVICE_LABELS: &[(&str, &str)] = &[
    ("bump", "bump"),
    ("up", "up"),
    ("vote", "鯖ちゃんねる"),
    ("takasumi", "TakasumiBOT"),
    ("dicoall", "Dicoall"),
    ("dcafe", "Discord Cafe"),
    ("sharkbot", "SharkBot"),
    ("dsio", "DiscordServers.io"),
    ("discom", "DISCOM"),
];

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut logger = __XlateLogger::new(&format!("{}", "cogs.disboard_rta"));
        let mut COOLDOWN = HashMap::from([
            (
                "bump".to_string(),
                __XlateTimedelta::from_parts(0, 0, 0, 0, 0, 2, 0),
            ),
            (
                "up".to_string(),
                __XlateTimedelta::from_parts(0, 0, 0, 0, 0, 2, 0),
            ),
            (
                "vote".to_string(),
                __XlateTimedelta::from_parts(0, 0, 0, 0, 0, 2, 0),
            ),
            (
                "takasumi".to_string(),
                __XlateTimedelta::from_parts(0, 0, 0, 0, 0, 1, 0),
            ),
            (
                "dicoall".to_string(),
                __XlateTimedelta::from_parts(0, 0, 0, 0, 0, 1, 0),
            ),
            (
                "dcafe".to_string(),
                __XlateTimedelta::from_parts(0, 0, 0, 0, 0, 2, 0),
            ),
            (
                "sharkbot".to_string(),
                __XlateTimedelta::from_parts(0, 0, 0, 0, 0, 2, 0),
            ),
            (
                "dsio".to_string(),
                __XlateTimedelta::from_parts(0, 0, 0, 0, 0, 2, 0),
            ),
            (
                "discom".to_string(),
                __XlateTimedelta::from_parts(0, 0, 0, 0, 45, 0, 0),
            ),
        ]);
        let mut STALE_SECONDS = 6 * 3600;
        let mut PERMANENT_HTTP_STATUS = std::collections::HashSet::from([400, 401, 403, 404]);
        let mut ACTION_CHOICES = vec![
            app_commands.Choice(),
            app_commands.Choice(),
            app_commands.Choice(),
            app_commands.Choice(),
        ];
        let mut EVENT_TYPE_CHOICES = vec![
            app_commands.Choice(),
            app_commands.Choice(),
            app_commands.Choice(),
            app_commands.Choice(),
            app_commands.Choice(),
            app_commands.Choice(),
            app_commands.Choice(),
            app_commands.Choice(),
            app_commands.Choice(),
        ];
        let mut RTA_SERVICE_TYPES = SERVICE_LABELS.into_iter().collect::<Vec<_>>();
        let mut LEADERBOARD_SCOPE_CHOICES = vec![
            app_commands.Choice(),
            app_commands.Choice(),
            app_commands.Choice(),
        ];
        let mut ALLOWED_CHANNEL_TYPES = std::collections::HashSet::from([
            discord.ChannelType.text,
            discord.ChannelType.news,
            discord.ChannelType.public_thread,
            discord.ChannelType.private_thread,
            discord.ChannelType.news_thread,
        ]);
    })) {
        if let Some(__e) = __payload.downcast_ref::<__XlateExc>() {
            if __e.msg.is_empty() {
                eprintln!("{}", __e.kind);
            } else {
                eprintln!("{}: {}", __e.kind, __e.msg);
            }
            std::process::exit(1);
        }
        std::panic::resume_unwind(__payload);
    }
}
