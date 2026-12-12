//! 気象庁 bosai 予報JSONの取得とパース。
//!
//! データ源: https://www.jma.go.jp/bosai/forecast/data/forecast/{office}.json
//! （無料・キー不要、発表官署ごとに 今日/明日/明後日 の詳細予報と
//! 向こう7日の週間予報が入った2レポート構成）。
//!
//! パースは純関数（parse_forecast）に寄せ、実APIに依存せずフィクスチャで
//! 検証できるようにする。取得失敗は WeatherFetchError として呼び出し側に
//! 返し、古いデータを最新と偽る経路は作らない（呼び出し側は取得時刻を
//! カードに明記する）。

use std::collections::HashMap;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
fn __get_or(v: &serde_json::Value, k: &str, default: serde_json::Value) -> serde_json::Value {
    v.get(k).cloned().unwrap_or(default)
}
fn __get_str(v: &serde_json::Value, k: &str, default: &str) -> String {
    v.get(k)
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| default.to_string())
}
fn __truthy(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        serde_json::Value::String(s) => !s.is_empty(),
        serde_json::Value::Array(a) => !a.is_empty(),
        serde_json::Value::Object(o) => !o.is_empty(),
    }
}
fn __str_of(v: &serde_json::Value) -> String {
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
}
fn __len(v: &serde_json::Value) -> i64 {
    match v {
        serde_json::Value::Array(a) => a.len() as i64,
        serde_json::Value::Object(o) => o.len() as i64,
        serde_json::Value::String(s) => s.chars().count() as i64,
        _ => 0,
    }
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
        std::panic::set_hook(std::boxed::Box::new(move |info| {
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
        "ArgumentError" | "ArgumentTypeError" => Some("Exception"),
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
        if target == "BaseException" || exc.kind.split('|').any(|k| k == target) {
            return true;
        }
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.split('|').next().unwrap_or(&exc.kind);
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
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
}
fn __xlate_str_index(__s: impl AsRef<str>, __idx: i64) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    let __len = __chars.len() as i64;
    let __i = if __idx < 0 { __len + __idx } else { __idx };
    if __i < 0 || __i >= __len {
        __xlate_raise("IndexError", "string index out of range".to_string());
    }
    __chars[__i as usize].to_string()
}
fn __xlate_slice_indices(
    __len: i64,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> Vec<usize> {
    let __step = __step.unwrap_or(1);
    if __step == 0 {
        __xlate_raise("ValueError", "slice step cannot be zero".to_string());
    }
    let (__lower, __upper) = if __step > 0 {
        (0i64, __len)
    } else {
        (-1i64, __len - 1)
    };
    let mut __start = match __lo {
        None => {
            if __step > 0 {
                __lower
            } else {
                __upper
            }
        }
        Some(mut __v) => {
            if __v < 0 {
                __v += __len;
                if __v < __lower {
                    __v = __lower;
                }
            } else if __v > __upper {
                __v = __upper;
            }
            __v
        }
    };
    let __stop = match __hi {
        None => {
            if __step > 0 {
                __upper
            } else {
                __lower
            }
        }
        Some(mut __v) => {
            if __v < 0 {
                __v += __len;
                if __v < __lower {
                    __v = __lower;
                }
            } else if __v > __upper {
                __v = __upper;
            }
            __v
        }
    };
    let mut __out = Vec::new();
    if __step > 0 {
        while __start < __stop {
            __out.push(__start as usize);
            __start += __step;
        }
    } else {
        while __start > __stop {
            __out.push(__start as usize);
            __start += __step;
        }
    }
    __out
}
fn __xlate_slice_vec<T: Clone>(
    __xs: &[T],
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> Vec<T> {
    __xlate_slice_indices(__xs.len() as i64, __lo, __hi, __step)
        .into_iter()
        .map(|__i| __xs[__i].clone())
        .collect()
}
fn __xlate_slice_str(
    __s: impl AsRef<str>,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    __xlate_slice_indices(__chars.len() as i64, __lo, __hi, __step)
        .into_iter()
        .map(|__i| __chars[__i])
        .collect()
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
    fn from_parts_f64(
        days: f64,
        seconds: f64,
        microseconds: f64,
        milliseconds: f64,
        minutes: f64,
        hours: f64,
        weeks: f64,
    ) -> Self {
        let total_us = weeks * 604_800_000_000.0
            + days * 86_400_000_000.0
            + hours * 3_600_000_000.0
            + minutes * 60_000_000.0
            + seconds * 1_000_000.0
            + milliseconds * 1_000.0
            + microseconds;
        if !total_us.is_finite() || total_us.abs() > 86_400_000_000_000_000.0 {
            __xlate_raise(
                "OverflowError",
                "days=999999999; seconds=0; microseconds=0".to_string(),
            );
        }
        Self {
            total_us: total_us.round_ties_even() as i128,
        }
    }
    fn total_seconds(&self) -> f64 {
        (self.total_us as f64) / 1_000_000.0
    }
    fn days(&self) -> i64 {
        self.total_us.div_euclid(86_400_000_000) as i64
    }
    fn seconds(&self) -> i64 {
        (self.total_us.rem_euclid(86_400_000_000) / 1_000_000) as i64
    }
    fn microseconds(&self) -> i64 {
        (self.total_us.rem_euclid(1_000_000)) as i64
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct __XlateTimezone {
    offset_min: i64,
}
impl __XlateTimezone {
    fn utc() -> Self {
        Self { offset_min: 0 }
    }
    fn from_timedelta(td: __XlateTimedelta) -> Self {
        let mins = (td.total_us / 60_000_000) as i64;
        if mins <= -1440 || mins >= 1440 {
            __xlate_raise("ValueError", "offset must be a timedelta strictly between -timedelta(hours=24) and timedelta(hours=24)".to_string());
        }
        Self { offset_min: mins }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct __XlateDatetime {
    date: __XlateDate,
    hour: i64,
    minute: i64,
    second: i64,
    microsecond: i64,
    offset_min: Option<i64>,
}
impl __XlateDatetime {
    fn new(
        year: i64,
        month: i64,
        day: i64,
        hour: i64,
        minute: i64,
        second: i64,
        microsecond: i64,
        tz: Option<__XlateTimezone>,
    ) -> Self {
        if !(0..24).contains(&hour)
            || !(0..60).contains(&minute)
            || !(0..60).contains(&second)
            || !(0..1_000_000).contains(&microsecond)
        {
            __xlate_raise("ValueError", "datetime component out of range".to_string());
        }
        Self {
            date: __XlateDate::new(year, month, day),
            hour,
            minute,
            second,
            microsecond,
            offset_min: tz.map(|t| t.offset_min),
        }
    }
    fn isoformat(&self) -> String {
        let base = format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
            self.date.year, self.date.month, self.date.day, self.hour, self.minute, self.second
        );
        let base = if self.microsecond != 0 {
            format!("{}.{:06}", base, self.microsecond)
        } else {
            base
        };
        match self.offset_min {
            Some(off) => {
                let sign = if off < 0 { '-' } else { '+' };
                let a = off.abs();
                format!("{}{}{:02}:{:02}", base, sign, a / 60, a % 60)
            }
            None => base,
        }
    }
    fn date(&self) -> __XlateDate {
        self.date
    }
    fn timestamp(&self) -> f64 {
        let days = self.date.to_ordinal() - 719163;
        let secs = days * 86400 + self.hour * 3600 + self.minute * 60 + self.second;
        let off = self.offset_min.unwrap_or(0) * 60;
        (secs - off) as f64 + (self.microsecond as f64) / 1_000_000.0
    }
    fn from_timestamp(ts: f64, tz: Option<__XlateTimezone>) -> Self {
        let off = tz.map(|t| t.offset_min).unwrap_or(0);
        let total = ts + (off * 60) as f64;
        let days = total.div_euclid(86400.0) as i64;
        let rem = total.rem_euclid(86400.0);
        let date = __XlateDate::from_ordinal(days + 719163);
        let hour = (rem / 3600.0) as i64;
        let minute = ((rem % 3600.0) / 60.0) as i64;
        let second = (rem % 60.0) as i64;
        let microsecond = ((rem.fract()) * 1_000_000.0).round() as i64 % 1_000_000;
        Self {
            date,
            hour,
            minute,
            second,
            microsecond,
            offset_min: tz.map(|t| t.offset_min),
        }
    }
    fn now(tz: Option<__XlateTimezone>) -> Self {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        Self::from_timestamp(ts, tz.or(Some(__XlateTimezone::utc())))
    }
    fn fromisoformat(s: &str) -> Self {
        let bad =
            || -> ! { __xlate_raise("ValueError", format!("Invalid isoformat string: '{}'", s)) };
        let t = s.trim();
        let (date_part, rest) = match t.split_once(|c| c == 'T' || c == ' ') {
            Some((d, r)) => (d, Some(r)),
            None => (t, None),
        };
        let dp: Vec<&str> = date_part.split('-').collect();
        if dp.len() != 3 {
            bad();
        }
        let year: i64 = dp[0].parse().unwrap_or_else(|_| bad());
        let month: i64 = dp[1].parse().unwrap_or_else(|_| bad());
        let day: i64 = dp[2].parse().unwrap_or_else(|_| bad());
        let (mut hour, mut minute, mut second, mut microsecond) = (0i64, 0i64, 0i64, 0i64);
        let mut offset_min: Option<i64> = None;
        if let Some(rest) = rest {
            let mut time_part = rest;
            if let Some(stripped) = time_part.strip_suffix('Z') {
                offset_min = Some(0);
                time_part = stripped;
            } else if let Some(pos) = time_part.rfind(|c| c == '+' || c == '-') {
                if pos > 0 {
                    let (tp, off) = time_part.split_at(pos);
                    let sign = if off.starts_with('-') { -1 } else { 1 };
                    let off = &off[1..];
                    let parts: Vec<&str> = off.split(':').collect();
                    let oh: i64 = parts[0].parse().unwrap_or_else(|_| bad());
                    let om: i64 = if parts.len() > 1 {
                        parts[1].parse().unwrap_or_else(|_| bad())
                    } else {
                        0
                    };
                    offset_min = Some(sign * (oh * 60 + om));
                    time_part = tp;
                }
            }
            let tp: Vec<&str> = time_part.split(':').collect();
            if tp.len() < 2 || tp.len() > 3 {
                bad();
            }
            hour = tp[0].parse().unwrap_or_else(|_| bad());
            minute = tp[1].parse().unwrap_or_else(|_| bad());
            if tp.len() == 3 {
                let (sec, frac) = match tp[2].split_once('.') {
                    Some((a, b)) => (a, Some(b)),
                    None => (tp[2], None),
                };
                second = sec.parse().unwrap_or_else(|_| bad());
                if let Some(frac) = frac {
                    let mut f = frac.to_string();
                    while f.len() < 6 {
                        f.push('0');
                    }
                    microsecond = f[..6].parse().unwrap_or_else(|_| bad());
                }
            }
        }
        Self {
            date: __XlateDate::new(year, month, day),
            hour,
            minute,
            second,
            microsecond,
            offset_min,
        }
    }
    fn replace_tzinfo(&self, tz: Option<__XlateTimezone>) -> Self {
        let mut out = *self;
        out.offset_min = tz.map(|t| t.offset_min);
        out
    }
    fn astimezone(&self, tz: __XlateTimezone) -> Self {
        let ts = self.timestamp();
        Self::from_timestamp(ts, Some(tz))
    }
    fn strftime(&self, fmt: &str) -> String {
        let mut out = String::new();
        let mut chars = fmt.chars();
        while let Some(c) = chars.next() {
            if c != '%' {
                out.push(c);
                continue;
            }
            match chars.next() {
                Some('Y') => out.push_str(&format!("{:04}", self.date.year)),
                Some('m') => out.push_str(&format!("{:02}", self.date.month)),
                Some('d') => out.push_str(&format!("{:02}", self.date.day)),
                Some('H') => out.push_str(&format!("{:02}", self.hour)),
                Some('M') => out.push_str(&format!("{:02}", self.minute)),
                Some('S') => out.push_str(&format!("{:02}", self.second)),
                Some('f') => out.push_str(&format!("{:06}", self.microsecond)),
                Some('z') => {
                    if let Some(off) = self.offset_min {
                        let sign = if off < 0 { '-' } else { '+' };
                        let a = off.abs();
                        out.push_str(&format!("{}{:02}{:02}", sign, a / 60, a % 60));
                    }
                }
                Some('%') => out.push('%'),
                Some(other) => {
                    out.push('%');
                    out.push(other);
                }
                None => out.push('%'),
            }
        }
        out
    }
}
impl std::ops::Add<__XlateTimedelta> for __XlateDatetime {
    type Output = Self;
    fn add(self, rhs: __XlateTimedelta) -> Self {
        let ts = self.timestamp() + rhs.total_seconds();
        Self::from_timestamp(
            ts,
            self.offset_min.map(|o| __XlateTimezone { offset_min: o }),
        )
    }
}
impl std::ops::Sub<__XlateTimedelta> for __XlateDatetime {
    type Output = Self;
    fn sub(self, rhs: __XlateTimedelta) -> Self {
        let ts = self.timestamp() - rhs.total_seconds();
        Self::from_timestamp(
            ts,
            self.offset_min.map(|o| __XlateTimezone { offset_min: o }),
        )
    }
}
impl std::ops::Sub<__XlateDatetime> for __XlateDatetime {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: __XlateDatetime) -> __XlateTimedelta {
        let diff_us = ((self.timestamp() - rhs.timestamp()) * 1_000_000.0).round() as i128;
        __XlateTimedelta { total_us: diff_us }
    }
}
impl std::fmt::Display for __XlateDatetime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.isoformat().replace('T', " "))
    }
}

// from __future__ import annotations (compile-time only)

// import logging (mapped)

// import dataclasses (mapped)

// import datetime (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `aiohttp` has no Rust mapping (core/general/weather/forecast.py:20:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.general.weather.forecast"))
}

pub fn __data_JST() -> &'static __XlateTimezone {
    static DATA: std::sync::OnceLock<__XlateTimezone> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        __XlateTimezone::from_timedelta(__XlateTimedelta::from_parts(0, 0, 0, 0, 0, 9, 0))
    })
}

pub const FORECAST_URL: &str = "https://www.jma.go.jp/bosai/forecast/data/forecast/{code}.json";

pub const USER_AGENT: &str = "AGOBOT/1.0 (+https://agobot.app; weather)";

#[derive(Clone, Debug, serde::Serialize)]
pub struct WeatherFetchError {
    pub message: String,
}
impl WeatherFetchError {
    pub fn new(message: String) -> Self {
        Self { message }
    }
    pub fn __xlate_placeholder() -> Self {
        Self {
            message: String::new(),
        }
    }
}
impl std::fmt::Display for WeatherFetchError {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct DayForecast {
    pub date: String,
    pub weather_code: String,
    pub weather_text: String,
    pub pop: Option<i64>,
    pub temp_min: Option<i64>,
    pub temp_max: Option<i64>,
}
impl std::fmt::Display for DayForecast {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "DayForecast(")?;
        write!(
            __f,
            "date='{}'",
            self.date.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "weather_code='{}'",
            self.weather_code.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "weather_text='{}'",
            self.weather_text.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "pop={:?}", self.pop)?;
        write!(__f, ", ")?;
        write!(__f, "temp_min={:?}", self.temp_min)?;
        write!(__f, ", ")?;
        write!(__f, "temp_max={:?}", self.temp_max)?;
        write!(__f, ")")
    }
}
impl DayForecast {
    pub fn __xlate_placeholder() -> Self {
        Self {
            date: String::new(),
            weather_code: String::new(),
            weather_text: String::new(),
            pop: None,
            temp_min: None,
            temp_max: None,
        }
    }
    pub fn new(
        date: String,
        weather_code: String,
        weather_text: String,
        pop: Option<i64>,
        temp_min: Option<i64>,
        temp_max: Option<i64>,
    ) -> Self {
        Self {
            date,
            weather_code,
            weather_text,
            pop,
            temp_min,
            temp_max,
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct WeeklyDay {
    pub date: String,
    pub weather_code: String,
    pub pop: Option<i64>,
    pub temp_min: Option<i64>,
    pub temp_max: Option<i64>,
    pub reliability: String,
}
impl std::fmt::Display for WeeklyDay {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "WeeklyDay(")?;
        write!(
            __f,
            "date='{}'",
            self.date.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "weather_code='{}'",
            self.weather_code.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "pop={:?}", self.pop)?;
        write!(__f, ", ")?;
        write!(__f, "temp_min={:?}", self.temp_min)?;
        write!(__f, ", ")?;
        write!(__f, "temp_max={:?}", self.temp_max)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "reliability='{}'",
            self.reliability.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ")")
    }
}
impl WeeklyDay {
    pub fn __xlate_placeholder() -> Self {
        Self {
            date: String::new(),
            weather_code: String::new(),
            pop: None,
            temp_min: None,
            temp_max: None,
            reliability: String::new(),
        }
    }
    pub fn new(
        date: String,
        weather_code: String,
        pop: Option<i64>,
        temp_min: Option<i64>,
        temp_max: Option<i64>,
        reliability: String,
    ) -> Self {
        Self {
            date,
            weather_code,
            pop,
            temp_min,
            temp_max,
            reliability,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AreaForecast {
    pub office_code: String,
    pub area_name: String,
    pub point_name: String,
    pub publishing_office: String,
    pub report_datetime: Option<__XlateDatetime>,
    pub fetched_at: __XlateDatetime,
    pub days: Vec<DayForecast>,
    pub weekly: Vec<WeeklyDay>,
}
impl std::fmt::Display for AreaForecast {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "AreaForecast(")?;
        write!(
            __f,
            "office_code='{}'",
            self.office_code.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "area_name='{}'",
            self.area_name.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "point_name='{}'",
            self.point_name.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "publishing_office='{}'",
            self.publishing_office
                .replace('\\', "\\\\")
                .replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "report_datetime={:?}", self.report_datetime)?;
        write!(__f, ", ")?;
        write!(__f, "fetched_at={:?}", self.fetched_at)?;
        write!(__f, ", ")?;
        write!(__f, "days={:?}", self.days)?;
        write!(__f, ", ")?;
        write!(__f, "weekly={:?}", self.weekly)?;
        write!(__f, ")")
    }
}
impl AreaForecast {
    pub fn __xlate_placeholder() -> Self {
        Self {
            office_code: String::new(),
            area_name: String::new(),
            point_name: String::new(),
            publishing_office: String::new(),
            report_datetime: None,
            fetched_at: __XlateDatetime::from_timestamp(0.0, None),
            days: Vec::new(),
            weekly: Vec::new(),
        }
    }
    pub fn new(
        office_code: String,
        area_name: String,
        point_name: String,
        publishing_office: String,
        report_datetime: Option<__XlateDatetime>,
        fetched_at: __XlateDatetime,
        days: Vec<DayForecast>,
        weekly: Vec<WeeklyDay>,
    ) -> Self {
        Self {
            office_code,
            area_name,
            point_name,
            publishing_office,
            report_datetime,
            fetched_at,
            days,
            weekly,
        }
    }
}

pub fn weather_kind(weather_code: Option<String>) -> String {
    let mut code = format!("{}", {
        let __v = (weather_code).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            __v.unwrap()
        } else {
            "".to_string()
        }
    })
    .trim()
    .to_string();
    if !(!(code).is_empty()) {
        return "unknown".to_string();
    }
    __get_str(
        &serde_json::Value::Object(
            vec![
                (("1").to_string(), serde_json::to_value(&("sunny")).unwrap()),
                (
                    ("2").to_string(),
                    serde_json::to_value(&("cloudy")).unwrap(),
                ),
                (("3").to_string(), serde_json::to_value(&("rain")).unwrap()),
                (("4").to_string(), serde_json::to_value(&("snow")).unwrap()),
            ]
            .into_iter()
            .collect(),
        ),
        &__xlate_str_index(&code, 0 as i64),
        "unknown",
    )
}

pub fn _to_int(value: &Value) -> Option<i64> {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<Option<i64>> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Option<i64>> {
                if value.is_none() || value.as_str() == Some("") {
                    return Some({ None });
                }
                return Some(Some(((value as f64) as i64)));
                None
            }));
        match __try_res_0 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_1 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                        let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Option<i64>> {
                                return Some({ None });
                                None
                            },
                        ));
                        match __h_res_3 {
                            Ok(__hr) => {
                                __try_ret_1 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_2 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_2 = Some(__payload);
                    }
                } else {
                    __try_pend_2 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_2 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_1 {
            return __v;
        }
    }
    unreachable!();
}

pub fn _date_of(iso: String) -> String {
    __xlate_slice_str(&format!("{}", iso), None, Some(10 as i64), None)
}

pub fn _parse_dt(iso: &Value) -> Option<__XlateDatetime> {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_5: Option<Option<__XlateDatetime>> = None;
        let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_4 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            || -> Option<Option<__XlateDatetime>> {
                return Some(Some(__XlateDatetime::fromisoformat(&__str_of(&iso))));
                None
            },
        ));
        match __try_res_4 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_5 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                        let __h_res_7 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Option<__XlateDatetime>> {
                                return Some({ None });
                                None
                            },
                        ));
                        match __h_res_7 {
                            Ok(__hr) => {
                                __try_ret_5 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_6 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_6 = Some(__payload);
                    }
                } else {
                    __try_pend_6 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_6 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_5 {
            return __v;
        }
    }
    unreachable!();
}

pub fn _series_with(report: &Value, key: String) -> Option<Value> {
    for series in {
        let __v = (__get_or(
            &report,
            "timeSeries",
            serde_json::to_value(&(vec![])).unwrap(),
        ));
        let mut __items: Vec<Value> = Vec::new();
        if let Some(__o) = __v.as_object() {
            __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
        } else if let Some(__a) = __v.as_array() {
            __items = __a.clone();
        } else if let Some(__s) = __v.as_str() {
            __items = __s
                .chars()
                .map(|__c| Value::String(__c.to_string()))
                .collect();
        }
        __items.into_iter()
    } {
        let mut areas = {
            let __v = (__get(&series, "areas")).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::to_value(&(vec![])).unwrap()
            }
        };
        if __truthy(
            &({
                let __v = (areas).clone();
                if __truthy(&(__v)) {
                    serde_json::to_value(
                        &((areas)
                            .get((0) as usize)
                            .unwrap_or_else(|| {
                                __xlate_raise("IndexError", "list index out of range".to_string())
                            })
                            .clone()
                            .get(&key)
                            .is_some()),
                    )
                    .unwrap()
                } else {
                    __v
                }
            }),
        ) {
            return Some(series);
        }
    }
    {
        None
    }
}

pub fn _area_by_code(series: Option<Value>, code: String) -> Option<Value> {
    if !((series).as_ref().is_some_and(|__x| __truthy(__x))) {
        return { None };
    }
    for area in {
        let __v = (__get_or(
            &series.clone().unwrap(),
            "areas",
            serde_json::to_value(&(vec![])).unwrap(),
        ));
        let mut __items: Vec<Value> = Vec::new();
        if let Some(__o) = __v.as_object() {
            __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
        } else if let Some(__a) = __v.as_array() {
            __items = __a.clone();
        } else if let Some(__s) = __v.as_str() {
            __items = __s
                .chars()
                .map(|__c| Value::String(__c.to_string()))
                .collect();
        }
        __items.into_iter()
    } {
        if __get(
            &{
                let __v = (__get(&area, "area")).clone();
                if __truthy(&(__v)) {
                    (__v).clone()
                } else {
                    serde_json::Value::Object(vec![].into_iter().collect())
                }
            },
            "code",
        )
        .as_str()
            == Some(code.as_str())
        {
            return Some(area);
        }
    }
    {
        None
    }
}

pub fn _daily_temps(
    series: Option<Value>,
    today: Option<String>,
) -> HashMap<String, HashMap<String, Option<i64>>> {
    let mut result: HashMap<String, HashMap<String, Option<i64>>> = HashMap::new();
    if !((series).as_ref().is_some_and(|__x| __truthy(__x))) {
        return result;
    }
    let mut areas = {
        let __v = (__get(&series.clone().unwrap(), "areas")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::to_value(&(vec![])).unwrap()
        }
    };
    if !(__truthy(&(areas))) {
        return result;
    }
    let mut temps = {
        let __v = (__get(
            &(areas)
                .get((0) as usize)
                .unwrap_or_else(|| {
                    __xlate_raise("IndexError", "list index out of range".to_string())
                })
                .clone(),
            "temps",
        ))
        .clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::to_value(&(vec![])).unwrap()
        }
    };
    for (iso, value) in {
        let __v = (__get_or(
            &series.clone().unwrap(),
            "timeDefines",
            serde_json::to_value(&(vec![])).unwrap(),
        ));
        let mut __items: Vec<Value> = Vec::new();
        if let Some(__o) = __v.as_object() {
            __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
        } else if let Some(__a) = __v.as_array() {
            __items = __a.clone();
        } else if let Some(__s) = __v.as_str() {
            __items = __s
                .chars()
                .map(|__c| Value::String(__c.to_string()))
                .collect();
        }
        __items.into_iter()
    }
    .zip({
        let __v = (temps);
        let mut __items: Vec<Value> = Vec::new();
        if let Some(__o) = __v.as_object() {
            __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
        } else if let Some(__a) = __v.as_array() {
            __items = __a.clone();
        } else if let Some(__s) = __v.as_str() {
            __items = __s
                .chars()
                .map(|__c| Value::String(__c.to_string()))
                .collect();
        }
        __items.into_iter()
    })
    .map(|(__a, __b)| (__a.clone(), __b.clone()))
    .collect::<Vec<_>>()
    {
        let mut moment = _parse_dt(&(iso));
        let mut temp = _to_int(&(value));
        if moment.is_none() || temp.is_none() {
            continue;
        }
        let mut date = _date_of(__str_of(&(iso)));
        let mut slot = result
            .entry(date)
            .or_insert(serde_json::Value::Object(
                vec![
                    (("min").to_string(), serde_json::to_value(&(())).unwrap()),
                    (("max").to_string(), serde_json::to_value(&(())).unwrap()),
                ]
                .into_iter()
                .collect(),
            ))
            .clone();
        if date == today {
            slot.insert(
                "max".to_string(),
                if slot
                    .get("max")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "max")))
                    .clone()
                    .is_none()
                {
                    temp.unwrap()
                } else {
                    std::cmp::max(
                        slot.get("max")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "max")))
                            .clone(),
                        temp.unwrap(),
                    )
                },
            );
            slot.insert("min".to_string(), {
                let _ = (());
                None
            });
        } else if moment.clone().unwrap().hour == 0 {
            slot.insert("min".to_string(), Some(temp.unwrap()));
        } else if moment.clone().unwrap().hour == 9 {
            slot.insert("max".to_string(), Some(temp.unwrap()));
        }
    }
    result
}

pub fn _daily_pops(series: Option<Value>, area_code: String) -> HashMap<String, i64> {
    let mut result: HashMap<String, i64> = HashMap::new();
    let mut area = _area_by_code(series, area_code);
    if area.is_none() {
        return result;
    }
    for (iso, value) in {
        let __v = (match &(series) {
            Some(__xlate_dict) => __get_or(
                &__xlate_dict,
                "timeDefines",
                serde_json::to_value(&(vec![])).unwrap(),
            ),
            None => __xlate_raise(
                "AttributeError",
                "'NoneType' object has no attribute 'get'".to_string(),
            ),
        });
        let mut __items: Vec<Value> = Vec::new();
        if let Some(__o) = __v.as_object() {
            __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
        } else if let Some(__a) = __v.as_array() {
            __items = __a.clone();
        } else if let Some(__s) = __v.as_str() {
            __items = __s
                .chars()
                .map(|__c| Value::String(__c.to_string()))
                .collect();
        }
        __items.into_iter()
    }
    .zip({
        let __v = ({
            let __v = (__get(&area.clone().unwrap(), "pops")).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::to_value(&(vec![])).unwrap()
            }
        });
        let mut __items: Vec<Value> = Vec::new();
        if let Some(__o) = __v.as_object() {
            __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
        } else if let Some(__a) = __v.as_array() {
            __items = __a.clone();
        } else if let Some(__s) = __v.as_str() {
            __items = __s
                .chars()
                .map(|__c| Value::String(__c.to_string()))
                .collect();
        }
        __items.into_iter()
    })
    .map(|(__a, __b)| (__a.clone(), __b.clone()))
    .collect::<Vec<_>>()
    {
        let mut pop = _to_int(&(value));
        if pop.is_none() {
            continue;
        }
        let mut date = _date_of(__str_of(&(iso)));
        result.insert(
            date,
            std::cmp::max(pop.unwrap(), result.get(&date).cloned().unwrap_or(-1)),
        );
    }
    result
}

pub fn parse_forecast(
    payload: &Value,
    office_code: String,
    fetched_at: __XlateDatetime,
) -> AreaForecast {
    if !(payload.is_array()) || !(!(payload.as_array().unwrap().clone()).is_empty()) {
        __xlate_raise(
            "WeatherFetchError|RuntimeError|Exception",
            format!("{}", "予報データの形式が想定と異なります"),
        );
    }
    let mut short = if ({
        let __v = &(__xlate_index(&payload.as_array().unwrap().clone(), 0 as i64));
        (__v.is_object())
    }) {
        __xlate_index(&payload.as_array().unwrap().clone(), 0 as i64)
    } else {
        serde_json::Value::Object(vec![].into_iter().collect())
    };
    let mut weather_series = _series_with(&(short), "weatherCodes".to_string());
    if weather_series.is_none() || !(__truthy(&(__get(&weather_series.clone().unwrap(), "areas"))))
    {
        __xlate_raise(
            "WeatherFetchError|RuntimeError|Exception",
            format!("{}", "予報データに天気系列がありません"),
        );
    }
    let mut head = ((weather_series.clone().unwrap())
        .get("areas")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "areas")))
        .clone())
    .get((0) as usize)
    .unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string()))
    .clone();
    let mut area_info = {
        let __v = (__get(&head, "area")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::Value::Object(vec![].into_iter().collect())
        }
    };
    let mut area_code = __str_of(&{
        let __v = (__get(&area_info, "code")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::Value::String(("").to_string())
        }
    });
    let mut area_name = __str_of(&{
        let __v = (__get(&area_info, "name")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::Value::String(("").to_string())
        }
    });
    let mut pops = _daily_pops(_series_with(&(short), "pops".to_string()), area_code);
    let mut temps_series = _series_with(&(short), "temps".to_string());
    let mut _defines = {
        let __v = (__get(&weather_series.clone().unwrap(), "timeDefines")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::to_value(&(vec![])).unwrap()
        }
    };
    let mut _today = if __truthy(&(_defines)) {
        Some(_date_of(__str_of(
            &((_defines)
                .get((0) as usize)
                .unwrap_or_else(|| {
                    __xlate_raise("IndexError", "list index out of range".to_string())
                })
                .clone()),
        )))
    } else {
        {
            let _ = (());
            None
        }
    };
    let mut temps = _daily_temps(temps_series, _today);
    let mut point_name = "";
    if ({
        let __v = (temps_series).clone();
        if (__v).as_ref().is_some_and(|__x| __truthy(__x)) {
            Some((__get(&temps_series.clone().unwrap(), "areas")).clone())
        } else {
            __v
        }
    })
    .as_ref()
    .is_some_and(|__x| __truthy(__x))
    {
        point_name = __str_of(&{
            let __v = (__get(
                &{
                    let __v = (__get(
                        &((temps_series.clone().unwrap())
                            .get("areas")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "areas")))
                            .clone())
                        .get((0) as usize)
                        .unwrap_or_else(|| {
                            __xlate_raise("IndexError", "list index out of range".to_string())
                        })
                        .clone(),
                        "area",
                    ))
                    .clone();
                    if __truthy(&(__v)) {
                        (__v).clone()
                    } else {
                        serde_json::Value::Object(vec![].into_iter().collect())
                    }
                },
                "name",
            ))
            .clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::Value::String(("").to_string())
            }
        });
    }
    let mut weekly: Vec<WeeklyDay> = Vec::<WeeklyDay>::new();
    if ((payload.as_array().unwrap().clone()).len() as i64) > 1
        && ({
            let __v = &(__xlate_index(&payload.as_array().unwrap().clone(), 1 as i64));
            (__v.is_object())
        })
    {
        weekly = _parse_weekly(
            __xlate_index(&payload.as_array().unwrap().clone(), 1 as i64),
            area_code,
        );
    }
    let mut weekly_by_date = weekly
        .iter()
        .map(|day| (((*day).date).clone(), (*day)))
        .collect::<std::collections::HashMap<_, _>>();
    let mut days: Vec<DayForecast> = Vec::<DayForecast>::new();
    let mut codes = {
        let __v = (__get(&head, "weatherCodes")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::to_value(&(vec![])).unwrap()
        }
    };
    let mut texts = {
        let __v = (__get(&head, "weathers")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::to_value(&(vec![])).unwrap()
        }
    };
    for (index, iso) in {
        let __v = (__get_or(
            &weather_series.clone().unwrap(),
            "timeDefines",
            serde_json::to_value(&(vec![])).unwrap(),
        ));
        let mut __items: Vec<Value> = Vec::new();
        if let Some(__o) = __v.as_object() {
            __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
        } else if let Some(__a) = __v.as_array() {
            __items = __a.clone();
        } else if let Some(__s) = __v.as_str() {
            __items = __s
                .chars()
                .map(|__c| Value::String(__c.to_string()))
                .collect();
        }
        __items.into_iter()
    }
    .enumerate()
    .map(|(__i, __x)| (__i as i64 + 0, __x))
    {
        let mut date = _date_of(__str_of(&(iso)));
        let mut slot = temps
            .get(&date)
            .cloned()
            .map(|__v| serde_json::to_value(&(__v)).unwrap())
            .unwrap_or(serde_json::Value::Object(vec![].into_iter().collect()));
        let mut fill = weekly_by_date.get(&date).cloned();
        let mut _tmin = if __get(&slot, "min").is_some() {
            __get(&slot, "min")
        } else {
            if {
                let __v = (fill).clone();
                if (__v).as_ref().is_some_and(|__x| true) {
                    date != _today
                } else {
                    __v
                }
            } {
                fill.clone().unwrap().temp_min
            } else {
                {
                    let _ = (());
                    None
                }
            }
        };
        let mut _tmax = if __get(&slot, "max").is_some() {
            __get(&slot, "max")
        } else {
            if (fill).as_ref().is_some_and(|__x| true) {
                fill.clone().unwrap().temp_max
            } else {
                {
                    let _ = (());
                    None
                }
            }
        };
        if _tmin.is_some() && _tmax.is_some() && _tmin > _tmax {
            _tmin = ();
        }
        days.push(DayForecast::new(
            date,
            if index < __len(&codes) {
                __str_of(
                    &(codes)
                        .get((index) as usize)
                        .unwrap_or_else(|| {
                            __xlate_raise("IndexError", "list index out of range".to_string())
                        })
                        .clone(),
                )
            } else {
                "".to_string()
            },
            if index < __len(&texts) {
                __str_of(
                    &(texts)
                        .get((index) as usize)
                        .unwrap_or_else(|| {
                            __xlate_raise("IndexError", "list index out of range".to_string())
                        })
                        .clone(),
                )
            } else {
                "".to_string()
            },
            if pops.get(&date).cloned().is_some() {
                pops.get(&date).cloned()
            } else {
                if (fill).as_ref().is_some_and(|__x| true) {
                    fill.clone().unwrap().pop
                } else {
                    {
                        let _ = (());
                        None
                    }
                }
            },
            _tmin,
            _tmax,
        ));
    }
    AreaForecast::new(
        format!("{}", office_code),
        area_name,
        point_name.to_string(),
        __str_of(&{
            let __v = (__get(&short, "publishingOffice")).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::Value::String(("").to_string())
            }
        }),
        _parse_dt(__get(&short, "reportDatetime")),
        fetched_at,
        days.iter().cloned().collect::<Vec<_>>(),
        weekly.iter().cloned().collect::<Vec<_>>(),
    )
}

pub fn _parse_weekly(report: &Value, area_code: String) -> Vec<WeeklyDay> {
    let mut weather_series = _series_with(report, "weatherCodes".to_string());
    let mut temps_series = _series_with(report, "tempsMin".to_string());
    let mut weather_area = _area_by_code(weather_series, area_code);
    if weather_series.is_none() || weather_area.is_none() {
        return Vec::<WeeklyDay>::new();
    }
    let mut temps_area = ();
    if ({
        let __v = (temps_series).clone();
        if (__v).as_ref().is_some_and(|__x| __truthy(__x)) {
            Some((__get(&temps_series.clone().unwrap(), "areas")).clone())
        } else {
            __v
        }
    })
    .as_ref()
    .is_some_and(|__x| __truthy(__x))
    {
        temps_area = ((temps_series.clone().unwrap())
            .get("areas")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "areas")))
            .clone())
        .get((0) as usize)
        .unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string()))
        .clone();
    }
    let mut codes = {
        let __v = (__get(&weather_area.clone().unwrap(), "weatherCodes")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::to_value(&(vec![])).unwrap()
        }
    };
    let mut pops = {
        let __v = (__get(&weather_area.clone().unwrap(), "pops")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::to_value(&(vec![])).unwrap()
        }
    };
    let mut reliabilities = {
        let __v = (__get(&weather_area.clone().unwrap(), "reliabilities")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::to_value(&(vec![])).unwrap()
        }
    };
    let mut temps_min = {
        let __v = (__get(
            &{
                let __v = (temps_area).clone();
                if {
                    let _ = (__v);
                    false
                } {
                    {
                        let _ = (__v);
                        serde_json::Value::Null
                    }
                } else {
                    serde_json::Value::Object(vec![].into_iter().collect())
                }
            },
            "tempsMin",
        ))
        .clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::to_value(&(vec![])).unwrap()
        }
    };
    let mut temps_max = {
        let __v = (__get(
            &{
                let __v = (temps_area).clone();
                if {
                    let _ = (__v);
                    false
                } {
                    {
                        let _ = (__v);
                        serde_json::Value::Null
                    }
                } else {
                    serde_json::Value::Object(vec![].into_iter().collect())
                }
            },
            "tempsMax",
        ))
        .clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::to_value(&(vec![])).unwrap()
        }
    };
    // UNIMPLEMENTED: function `_at` has unannotated parameter(s): values (core/general/weather/forecast.py:269:4)
    let mut result: Vec<WeeklyDay> = Vec::<WeeklyDay>::new();
    for (index, iso) in {
        let __v = (__get_or(
            &weather_series.clone().unwrap(),
            "timeDefines",
            serde_json::to_value(&(vec![])).unwrap(),
        ));
        let mut __items: Vec<Value> = Vec::new();
        if let Some(__o) = __v.as_object() {
            __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
        } else if let Some(__a) = __v.as_array() {
            __items = __a.clone();
        } else if let Some(__s) = __v.as_str() {
            __items = __s
                .chars()
                .map(|__c| Value::String(__c.to_string()))
                .collect();
        }
        __items.into_iter()
    }
    .enumerate()
    .map(|(__i, __x)| (__i as i64 + 0, __x))
    {
        result.push(WeeklyDay::new(
            _date_of(__str_of(&(iso))),
            if index < __len(&codes) {
                __str_of(
                    &(codes)
                        .get((index) as usize)
                        .unwrap_or_else(|| {
                            __xlate_raise("IndexError", "list index out of range".to_string())
                        })
                        .clone(),
                )
            } else {
                "".to_string()
            },
            _at(pops, index),
            _at(temps_min, index),
            _at(temps_max, index),
            if index < __len(&reliabilities) {
                __str_of(
                    &(reliabilities)
                        .get((index) as usize)
                        .unwrap_or_else(|| {
                            __xlate_raise("IndexError", "list index out of range".to_string())
                        })
                        .clone(),
                )
            } else {
                "".to_string()
            },
        ));
    }
    result
}

pub async fn fetch_forecast(
    office_code: String,
    mut session: Option<ClientSession>,
    now: Option<__XlateDatetime>,
) -> AreaForecast {
    let mut fetched_at = {
        let __v = (now).clone();
        if (__v).as_ref().is_some_and(|__x| true) {
            __v.unwrap()
        } else {
            __XlateDatetime::now(Some(__data_JST()))
        }
    };
    let mut url = FORECAST_URL.format();
    let mut owns_session = session.is_none();
    if owns_session {
        session = aiohttp.ClientSession();
    }
    {
        __xlate_install_exc_hook();
        let mut __try_ret_9: Option<AreaForecast> = None;
        let mut __try_pend_10: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_8 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<AreaForecast> {
                // UNIMPLEMENTED: statement AsyncWith is not supported in v1 (core/general/weather/forecast.py:295:8)
                None
            }));
        match __try_res_8 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_9 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "WeatherFetchError") {
                        let __h_res_11 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<AreaForecast> {
                                __xlate_raise(&__exc.kind, __exc.msg.clone());
                                None
                            },
                        ));
                        match __h_res_11 {
                            Ok(__hr) => {
                                __try_ret_9 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_10 = Some(__hp);
                            }
                        }
                    } else if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_12 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<AreaForecast> {
                                let exc: String = __exc.msg.clone();
                                __xlate_raise(
                                    "WeatherFetchError|RuntimeError|Exception",
                                    format!(
                                        "{}",
                                        format!(
                                            "気象庁への接続に失敗しました（{}）",
                                            "str".to_string()
                                        )
                                    ),
                                );
                                None
                            },
                        ));
                        match __h_res_12 {
                            Ok(__hr) => {
                                __try_ret_9 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_10 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_10 = Some(__payload);
                    }
                } else {
                    __try_pend_10 = Some(__payload);
                }
            }
        }
        if owns_session && session.is_some() {
            (session.close()).await;
        }
        if let Some(__p) = __try_pend_10 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_9 {
            return __v;
        }
    }
    parse_forecast(payload, office_code, fetched_at)
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut TIMEOUT = aiohttp.ClientTimeout();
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
