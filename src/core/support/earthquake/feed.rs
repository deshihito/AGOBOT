//! P2P地震情報 API（v2）の地震情報（code 551）のパースと整形。
//!
//! P2P地震情報は気象庁が発表した地震情報・津波予報を JSON に加工して
//! 無料・キーなしで再配信しているサービス。REST の /v2/history は
//! codes=551 で地震情報だけを新しい順に返し、各レコードが1報（震度速報
//! → 震源に関する情報 → 震度・震源に関する情報 → 各地の震度に関する
//! 情報、のいずれか）に対応する。同じ地震の続報は earthquake.time
//! （発生時刻）が共通するので、それを地震の同一性キーにする。
//!
//! このモジュールは純粋関数のみ（HTTP も Discord も触らない）。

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

// import dataclasses (mapped)

// import datetime (mapped)

pub const HISTORY_URL: &str = "https://api.p2pquake.net/v2/history?codes=551&limit=10";

pub const JMA_QUAKE_URL: &str = "https://www.jma.go.jp/bosai/map.html#contents=earthquake_map";

pub fn __data_SCALE_LABELS() -> &'static HashMap<i64, String> {
    static DATA: std::sync::OnceLock<HashMap<i64, String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        HashMap::from([
            (10, "1"),
            (20, "2"),
            (30, "3"),
            (40, "4"),
            (45, "5弱"),
            (50, "5強"),
            (55, "6弱"),
            (60, "6強"),
            (70, "7"),
        ])
    })
}

pub fn __data_SCALE_COLORS() -> &'static HashMap<i64, (i64, i64, i64)> {
    static DATA: std::sync::OnceLock<HashMap<i64, (i64, i64, i64)>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        HashMap::from([
            (70, (180, 0, 104)),
            (60, (165, 0, 33)),
            (55, (255, 40, 0)),
            (50, (255, 153, 0)),
            (45, (255, 230, 0)),
            (40, (250, 230, 150)),
            (30, (0, 65, 255)),
            (20, (0, 170, 255)),
            (10, (242, 242, 255)),
        ])
    })
}

pub fn __data_TSUNAMI_TEXTS() -> &'static HashMap<String, String> {
    static DATA: std::sync::OnceLock<HashMap<String, String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        HashMap::from([
            ("None".to_string(), "この地震による津波の心配はありません。"),
            ("Checking".to_string(), "津波の有無については調査中です。"),
            (
                "NonEffective".to_string(),
                "若干の海面変動が予想されますが、被害の心配はありません。",
            ),
            ("Watch".to_string(), "津波注意報が発表されています。"),
            ("Warning".to_string(), "津波警報が発表されています。"),
        ])
    })
}

pub fn __data_REPORT_LEVELS() -> &'static HashMap<String, i64> {
    static DATA: std::sync::OnceLock<HashMap<String, i64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        HashMap::from([
            ("ScalePrompt".to_string(), 1),
            ("Destination".to_string(), 1),
            ("ScaleAndDestination".to_string(), 2),
            ("DetailScale".to_string(), 3),
        ])
    })
}

pub const POST_LEVEL: i64 = 2;

pub fn scale_label(scale: i64) -> String {
    __data_SCALE_LABELS().get(&scale).cloned().unwrap_or("不明")
}

pub fn scale_color(scale: i64) -> (i64, i64, i64) {
    __data_SCALE_COLORS().get(&scale).cloned().unwrap_or(
        __data_SCALE_COLORS()
            .get(&10)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", 10)))
            .clone(),
    )
}

pub fn tsunami_text(value: Option<String>) -> String {
    if !((value).is_some()) {
        return "".to_string();
    }
    __data_TSUNAMI_TEXTS().get(&value).cloned().unwrap_or("")
}

// UNIMPLEMENTED: function `_parse_jst` has unannotated parameter(s): value (core/support/earthquake/feed.py:104:0)

pub struct QuakePoint {}
impl QuakePoint {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/earthquake/feed.py:120:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/earthquake/feed.py:121:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/earthquake/feed.py:122:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/earthquake/feed.py:123:4)
}

pub struct QuakeEvent {}
impl QuakeEvent {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/earthquake/feed.py:130:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/earthquake/feed.py:131:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/earthquake/feed.py:132:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/earthquake/feed.py:133:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/earthquake/feed.py:134:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/earthquake/feed.py:135:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/earthquake/feed.py:136:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/earthquake/feed.py:137:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/earthquake/feed.py:138:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/earthquake/feed.py:139:4)
    // UNIMPLEMENTED: decorator `@property` is unsupported by default (core/support/earthquake/feed.py:142:4)
    pub fn level(&self) -> i64 {
        __data_REPORT_LEVELS()
            .get(&self.issue_type)
            .cloned()
            .unwrap_or(0)
    }
}

// UNIMPLEMENTED: function `_as_number` has unannotated parameter(s): value (core/support/earthquake/feed.py:146:0)

// UNIMPLEMENTED: function `parse_report` has unannotated parameter(s): item (core/support/earthquake/feed.py:152:0)

// UNIMPLEMENTED: function `parse_history` has unannotated parameter(s): payload (core/support/earthquake/feed.py:202:0)

pub fn best_reports(events: Vec<QuakeEvent>) -> HashMap<String, QuakeEvent> {
    let mut best: HashMap<String, QuakeEvent> = HashMap::new();
    for event in events {
        let mut current = best.get(&event.key).cloned();
        if current.is_none() {
            best.insert(event.key, event);
            continue;
        }
        if event.level > current.level {
            best.insert(event.key, event);
        } else if event.level == current.level {
            if event.issue_time
                || datetime.min.replace() >= current.issue_time
                || datetime.min.replace()
            {
                best.insert(event.key, event);
            }
        }
    }
    best
}

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/support/earthquake/feed.py:231:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/support/earthquake/feed.py:281:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/support/earthquake/feed.py:301:0)

pub fn format_magnitude(magnitude: Option<f64>) -> String {
    if magnitude.is_none() {
        return "―".to_string();
    }
    todo!("UNIMPLEMENTED: f-string format specifiers are not supported in v1")
}

pub fn format_depth(depth_km: Option<i64>) -> String {
    if depth_km.is_none() {
        return "―".to_string();
    }
    if depth_km == 0 {
        return "ごく浅い".to_string();
    }
    format!("{}km", depth_km)
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut JST = timezone(__XlateTimedelta::from_parts(0, 0, 0, 0, 0, 9, 0));
        // UNIMPLEMENTED: annotated assignment `SCALE_CHOICES` has an unsupported type annotation (core/support/earthquake/feed.py:43:0)
        // UNIMPLEMENTED: annotated assignment `SCALE_DARK_TEXT` has an unsupported type annotation (core/support/earthquake/feed.py:61:0)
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
