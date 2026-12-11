//! 生存確認（/fujo）機能。
//!
//! 自前DB APIの ``fujo_users``（登録者と設定）と ``fujo_activities``（検知ログ）を使う。
//! 必要な列は ``docs/sql/fujo.sql`` を参照。
//!
//! - DB API クライアントは同期なので、呼び出しはすべて ``asyncio.to_thread`` で行い、
//!   Bot 全体が止まらないようにする。
//! - 検知はユーザーごとに ``RECORD_INTERVAL`` に 1 回までに間引く（オンライン状態の変化は
//!   サーバーごとに何度も届くため）。
//! - 登録者は起動後にまとめて読み込み、メモリに持つ。未登録者の発言では DB を触らない。
//! - 「アクティブ頻度」の表示は回数ではなく「現在の高度」で表す。各検知が高度を
//!   押し上げ（ブースト）、その寄与は時間とともに指数減衰する（``compute_altitude``）。
//!   既存の検知ログから遅延計算するので DB スキーマ変更は不要。
//! - 見回りタスクはエラーが出ても止まらない。
//! - HTTP接続が瞬間的に切断される（``h2.ConnectionTerminated`` 等）ことがあるため、
//!   検知ログの INSERT は「一時エラー判定 + 指数バックオフ + ジッター + 直列化」で行う
//!   （``_is_transient_error`` / ``_insert_activity_with_retry``）。

use std::collections::HashSet;

fn __truediv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
    }
    a / b
}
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

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import io (mapped)

// import logging (mapped)

// import math (mapped)

// import random (mapped)

// import datetime (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/seizon/cog.py:28:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/seizon/cog.py:29:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/seizon/cog.py:30:0)

pub use crate::core::support::api_client::is_connection_error;
pub use crate::core::support::api_client::API_NOT_CONFIGURED_MESSAGE;

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): as_embed_v2, wrap_panel_view (core/game/seizon/cog.py:32:0)

// UNIMPLEMENTED: project import `core.support.api_retry` has unresolved symbol(s): run_with_retry (core/game/seizon/cog.py:33:0)

pub use crate::core::game::seizon::analysis::render_hourly_chart;
pub use crate::core::game::seizon::analysis::ANALYSIS_WINDOW_DAYS;
// UNIMPLEMENTED: project import `core.game.seizon.analysis` has unresolved symbol(s): average_hourly_profile (core/game/seizon/cog.py:34:0)

// UNIMPLEMENTED: project import `core.general.user_names` has unresolved symbol(s): cached_display_name (core/game/seizon/cog.py:39:0)

pub use crate::core::leaderboard_image::BoardRow;
// UNIMPLEMENTED: project import `core.leaderboard_image` has unresolved symbol(s): fetch_avatar_bytes, render_leaderboard_png (core/game/seizon/cog.py:40:0)

pub const FUJO_BOARD_FILENAME: &str = "fujo_leaderboard.png";

pub const ALTITUDE_ACCENT: (i64, i64, i64) = (22, 163, 74);

pub const FOSSIL_ACCENT: (i64, i64, i64) = (100, 116, 139);

// UNIMPLEMENTED: function `_fossil_age` has unannotated parameter(s): dt, now (core/game/seizon/cog.py:49:0)

pub const PAGE_SIZE: i64 = 1000;

pub const FOOTER: &str = "fujo status";

pub const USER_COLUMNS: &str = "user_id, streak_count, last_streak_date, is_frozen, last_pester_level, panic_days, panic_message, panic_channel_id, last_panic_at";

pub const _ACTIVITY_INSERT_MAX_ATTEMPTS: i64 = 3;

pub const _ACTIVITY_INSERT_BASE_DELAY: f64 = 0.5;

pub const _ACTIVITY_INSERT_MAX_DELAY: f64 = 4.0;

pub const _ACTIVITY_INSERT_JITTER: f64 = 0.3;

// UNIMPLEMENTED: function _get_insert_sem: return type annotation has no Rust equivalent in v1 (core/game/seizon/cog.py:105:0)

pub fn _is_gateway_html_error(exc: Exception) -> bool {
    let mut text = format!("{}", exc);
    let mut low = text.to_lowercase();
    if low.contains("<html") && (low.contains("cloudflare") || low.contains("400 bad request")) {
        return true;
    }
    let mut details = getattr(exc, "details", ());
    if todo!("UNIMPLEMENTED: isinstance target/class is not statically known")
        && details.lower().contains(&"<html")
    {
        return true;
    }
    false
}

pub fn _is_transient_error(exc: Exception) -> bool {
    if getattr(exc, "code", ()) == "API_UNAVAILABLE" {
        return true;
    }
    if _is_gateway_html_error(exc) {
        return true;
    }
    for cls in r#type(exc).__mro__ {
        if _TRANSIENT_EXCEPTION_NAMES.contains(&cls.__name__) {
            return true;
        }
    }
    let mut text = format!("{}", exc);
    let mut low = text.to_lowercase();
    if low.contains("connectionterminated") || low.contains("connection terminated") {
        return true;
    }
    if low.contains("connection reset") || low.contains("connection aborted") {
        return true;
    }
    if low.contains("remoteprotocolerror") || low.contains("protocol error") {
        return true;
    }
    false
}

// UNIMPLEMENTED: function _parse_ts: return type annotation has no Rust equivalent in v1 (core/game/seizon/cog.py:159:0)

// UNIMPLEMENTED: function _today: return type annotation has no Rust equivalent in v1 (core/game/seizon/cog.py:164:0)

pub const ALTITUDE_HALF_LIFE_HOURS: f64 = 30.0;

pub const ALTITUDE_WINDOW_DAYS: i64 = 14;

pub const ALTITUDE_BOOSTS: &[(&str, f64)] =
    &[("VOICE", 120.0), ("MESSAGE", 90.0), ("PRESENCE", 30.0)];

pub const ALTITUDE_DEFAULT_BOOST: f64 = 60.0;

pub const ALTITUDE_CRASH_FLOOR: f64 = 1.0;

// UNIMPLEMENTED: function `altitude_boost` has unannotated parameter(s): signal_type (core/game/seizon/cog.py:200:0)

// UNIMPLEMENTED: function `_record_dt` has unannotated parameter(s): record (core/game/seizon/cog.py:209:0)

// UNIMPLEMENTED: function `compute_altitude` has unannotated parameter(s): records, now (core/game/seizon/cog.py:218:0)

pub fn altitude_band(altitude: f64) -> (String, i64) {
    for (floor, label, color) in ALTITUDE_BANDS {
        if altitude >= floor {
            return (label, color);
        }
    }
    (
        ALTITUDE_BANDS[-1 as usize][1 as usize],
        ALTITUDE_BANDS[-1 as usize][2 as usize],
    )
}

pub fn hours_until_crash(altitude: f64) -> Option<f64> {
    if altitude < ALTITUDE_CRASH_FLOOR {
        return None;
    }
    Some(ALTITUDE_HALF_LIFE_HOURS * math.log2(__truediv(altitude, ALTITUDE_CRASH_FLOOR)))
}

// UNIMPLEMENTED: class FujoAnalysisView: inheritance from discord.ui.View is not supported in v1 (core/game/seizon/cog.py:254:0)

// UNIMPLEMENTED: class FujoSurvival: inheritance from commands.Cog is not supported in v1 (core/game/seizon/cog.py:275:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/seizon/cog.py:1025:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut log = __XlateLogger::new("core.game.seizon.cog");
        let mut JST = timezone(__XlateTimedelta::from_parts(0, 0, 0, 0, 0, 9, 0));
        let mut RECORD_INTERVAL = __XlateTimedelta::from_parts(0, 0, 0, 0, 5, 0, 0);
        // UNIMPLEMENTED: annotated assignment `_ACTIVITY_INSERT_SEM` has an unsupported type annotation (core/game/seizon/cog.py:74:0)
        let mut _TRANSIENT_EXCEPTION_NAMES: HashSet<String> = std::collections::HashSet::from([
            "ConnectionTerminated".to_string(),
            "ProtocolError".to_string(),
            "ConnectError".to_string(),
            "ConnectTimeout".to_string(),
            "ReadError".to_string(),
            "ReadTimeout".to_string(),
            "WriteError".to_string(),
            "WriteTimeout".to_string(),
            "PoolTimeout".to_string(),
            "RemoteProtocolError".to_string(),
            "LocalProtocolError".to_string(),
            "ConnectionResetError".to_string(),
            "ConnectionAbortedError".to_string(),
            "BrokenPipeError".to_string(),
            "ConnectionError".to_string(),
            "TimeoutError".to_string(),
        ])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>();
        let mut ALTITUDE_BANDS = (
            (3000.0, "成層圏", 3447003),
            (1000.0, "巡航高度", 3066993),
            (300.0, "低空飛行", 15844367),
            (50.0, "降下中", 15105570),
            (ALTITUDE_CRASH_FLOOR, "墜落寸前", 15158332),
            (0.0, "墜落", 3426654),
        );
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
