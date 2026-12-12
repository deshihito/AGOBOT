//! GDELT DOC 2.0 API からのニュース取得と解析。
//!
//! 取得元は GDELT Project（世界のニュースメディアを収集したオープンデータ）。
//! 利用条件（https://www.gdeltproject.org/about.html#termsofuse）:
//! データは無償・無制限に利用でき、再配布・再公開も認められる。条件は
//! 出典（GDELT Project）の明記とサイトへのリンクのみで、API キーは不要。
//! 投稿メッセージには毎回この出典表記を入れる（cog.format_post）。
//!
//! NHK をはじめ国内メディア各社の RSS は「プログラムによる再配信」を
//! 認めていないため使わない（2026-11-13 に公式の利用条件で確認）。

use std::collections::HashMap;

use std::collections::HashSet;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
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

// import json (mapped)

// import logging (mapped)

// UNIMPLEMENTED: import `xml.etree.ElementTree` has no Rust mapping (core/general/news/feeds.py:17:0)

// import dataclasses (mapped)

// import datetime (mapped)

// UNIMPLEMENTED: import `email.utils` has no Rust mapping (core/general/news/feeds.py:20:0)

// UNIMPLEMENTED: import `urllib.parse` has no Rust mapping (core/general/news/feeds.py:21:0)

// UNIMPLEMENTED: import `aiohttp` has no Rust mapping (core/general/news/feeds.py:23:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.news")))
}

pub const API_URL: &str = "https://api.gdeltproject.org/api/v2/doc/doc";

pub const SITE_URL: &str = "https://www.gdeltproject.org/";

pub fn __data_TOPICS() -> &'static HashMap<String, (String, String)> {
    static DATA: std::sync::OnceLock<HashMap<String, (String, String)>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::from([("top".to_string(), ("日本のニュース".to_string(), ("sourcecountry:JA sourcelang:japanese").to_string())), ("politics".to_string(), ("政治".to_string(), ("(politics OR government OR election OR parliament OR diplomacy) sourcelang:japanese").to_string())), ("business".to_string(), ("経済".to_string(), ("(economy OR market OR stocks OR trade OR inflation) sourcelang:japanese").to_string())), ("world".to_string(), ("国際".to_string(), ("(summit OR \"foreign minister\" OR ukraine OR \"middle east\" OR nato OR \"un security council\") sourcelang:japanese").to_string())), ("sports".to_string(), ("スポーツ".to_string(), ("(baseball OR soccer OR olympics OR \"world cup\" OR tennis) sourcelang:japanese").to_string())), ("disaster".to_string(), ("防災".to_string(), ("(earthquake OR typhoon OR tsunami OR flood OR evacuation) sourcecountry:JA sourcelang:japanese").to_string()))]))
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct RateLimited {
    pub message: String,
}
impl RateLimited {
    pub fn new(message: String) -> Self {
        Self { message }
    }
    pub fn __xlate_placeholder() -> Self {
        Self {
            message: String::new(),
        }
    }
}
impl std::fmt::Display for RateLimited {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

pub const USER_AGENT: &str = "AGOBOT news notifier (+https://agobot.app)";

pub const MAX_RECORDS: i64 = 25;

pub const TIMESPAN: &str = "24h";

#[derive(Clone, Debug, PartialEq)]
pub struct NewsItem {
    pub feed_key: String,
    pub title: String,
    pub link: String,
    pub published: Option<__XlateDatetime>,
}
impl std::fmt::Display for NewsItem {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "NewsItem(")?;
        write!(
            __f,
            "feed_key='{}'",
            self.feed_key.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "title='{}'",
            self.title.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "link='{}'",
            self.link.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "published={:?}", self.published)?;
        write!(__f, ")")
    }
}
impl NewsItem {
    pub fn __xlate_placeholder() -> Self {
        Self {
            feed_key: String::new(),
            title: String::new(),
            link: String::new(),
            published: None,
        }
    }
    pub fn new(
        feed_key: String,
        title: String,
        link: String,
        published: Option<__XlateDatetime>,
    ) -> Self {
        Self {
            feed_key,
            title,
            link,
            published,
        }
    }
}

pub fn build_url(topic_key: String) -> String {
    let (mut _label, mut query) = __data_TOPICS()
        .get(&topic_key)
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", topic_key)))
        .clone();
    let mut params = serde_json::Value::Object(
        vec![
            (
                ("query").to_string(),
                serde_json::to_value(&(query)).unwrap(),
            ),
            (
                ("mode").to_string(),
                serde_json::to_value(&("ArtList")).unwrap(),
            ),
            (
                ("format").to_string(),
                serde_json::to_value(&("json")).unwrap(),
            ),
            (
                ("maxrecords").to_string(),
                serde_json::to_value(&(format!("{}", MAX_RECORDS))).unwrap(),
            ),
            (
                ("sort").to_string(),
                serde_json::to_value(&("datedesc")).unwrap(),
            ),
            (
                ("timespan").to_string(),
                serde_json::to_value(&(TIMESPAN)).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    );
    format!("{}?{}", API_URL, urlencode(params))
}

pub fn _parse_seendate(raw: String) -> Option<__XlateDatetime> {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<Option<__XlateDatetime>> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            || -> Option<Option<__XlateDatetime>> {
                return Some(datetime.strptime(raw, "%Y%m%dT%H%M%SZ").replace());
                None
            },
        ));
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
                            || -> Option<Option<__XlateDatetime>> {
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

pub fn parse_doc(text: String, topic_key: String, limit: i64) -> Vec<NewsItem> {
    let mut data: Value = serde_json::Value::Null;
    {
        __xlate_install_exc_hook();
        let mut __try_ret_5: Option<Vec<NewsItem>> = None;
        let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_4 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Vec<NewsItem>> {
                data = serde_json::from_str::<serde_json::Value>(&text).unwrap();
                None
            }));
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
                            || -> Option<Vec<NewsItem>> {
                                __data_logger().warning(&format!(
                                    "news: GDELT の応答が JSON ではありません topic={}",
                                    topic_key
                                ));
                                return Some(Vec::<NewsItem>::new());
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
    let mut articles = if (data.is_object()) {
        Some((__get(&data, "articles")).clone())
    } else {
        {
            let _ = (());
            None
        }
    };
    if !((articles).as_ref().map_or(false, |__v| (__v.is_array()))) {
        return Vec::<NewsItem>::new();
    }
    let mut items: Vec<NewsItem> = Vec::<NewsItem>::new();
    let mut seen_links: HashSet<String> = {
        let __src: HashSet<Value> = (std::collections::HashSet::new());
        __src
            .into_iter()
            .map(|__x| __str_of(&(__x)))
            .collect::<HashSet<String>>()
    };
    for entry in articles.as_ref().unwrap().as_array().unwrap().clone() {
        if !(entry.is_object()) {
            continue;
        }
        let mut title = __str_of(&{
            let __v = (__get(&entry, "title")).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::Value::String(("").to_string())
            }
        })
        .trim()
        .to_string();
        let mut link = __str_of(&{
            let __v = (__get(&entry, "url")).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::Value::String(("").to_string())
            }
        })
        .trim()
        .to_string();
        if !(!(title).is_empty()) || !(!(link).is_empty()) || seen_links.contains(&link) {
            continue;
        }
        {
            seen_links.insert(link);
        };
        items.push(NewsItem::new(
            topic_key,
            title,
            link,
            _parse_seendate(__str_of(&{
                let __v = (__get(&entry, "seendate")).clone();
                if __truthy(&(__v)) {
                    (__v).clone()
                } else {
                    serde_json::Value::String(("").to_string())
                }
            })),
        ));
        if ((items).len() as i64) >= limit {
            break;
        }
    }
    items
}

pub async fn fetch_feed(session: ClientSession, topic_key: String) -> Vec<NewsItem> {
    // UNIMPLEMENTED: statement AsyncWith is not supported in v1 (core/general/news/feeds.py:135:4)
    parse_doc(text, topic_key, 20)
}

pub fn select_new(
    items: Vec<NewsItem>,
    seen_links: Vec<String>,
    cap: i64,
) -> (Vec<NewsItem>, bool) {
    if !(!(seen_links).is_empty()) {
        return (Vec::<NewsItem>::new(), true);
    }
    let mut seen = seen_links
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>();
    let mut fresh = items
        .iter()
        .filter(|item| !seen.contains(&(**item).link))
        .map(|item| (*item).clone())
        .collect::<Vec<_>>();
    fresh.reverse();
    if ((fresh).len() as i64) > cap {
        fresh = __xlate_slice_vec(&fresh, Some(-cap as i64), None, None);
    }
    (fresh, false)
}

pub const ATOM_NS: &str = "{http://www.w3.org/2005/Atom}";

pub const CUSTOM_FETCH_LIMIT: i64 = 25;

pub fn _child_text(elem: Element, tag: String) -> String {
    let mut child = elem.find(tag);
    if child.is_none() || child.text.is_none() {
        return "".to_string();
    }
    child.text.strip()
}

pub fn _parse_rfc822_date(raw: String) -> Option<__XlateDatetime> {
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (parsed) escape into enclosing scope (core/general/news/feeds.py:187:4)
    if parsed.is_none() {
        return { None };
    }
    if parsed.tzinfo.is_none() {
        let mut parsed = parsed.replace();
    }
    parsed
}

pub fn _parse_iso_date(raw: String) -> Option<__XlateDatetime> {
    let mut text = raw.trim().to_string();
    if !(!(text).is_empty()) {
        return { None };
    }
    if text.ends_with(&"Z") {
        text = format!(
            "{}{}",
            __xlate_slice_str(&text, None, Some(-1 as i64), None),
            "+00:00"
        );
    }
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (parsed) escape into enclosing scope (core/general/news/feeds.py:204:4)
    if parsed.tzinfo.is_none() {
        let mut parsed = parsed.replace();
    }
    parsed
}

pub fn parse_feed_xml(text: String, limit: i64) -> Vec<NewsItem> {
    // UNIMPLEMENTED: except handler for unmodeled exception `ET.ParseError` is unsupported (inheritance hierarchy cannot be verified statically) (core/general/news/feeds.py:219:4)
    let mut items: Vec<NewsItem> = Vec::<NewsItem>::new();
    if root.tag.endswith("}feed") || root.tag == "feed" {
        for entry in root.findall(format!("{}entry", ATOM_NS)) {
            let mut title = _child_text(entry, format!("{}title", ATOM_NS));
            let mut link = "";
            for link_elem in entry.findall(format!("{}link", ATOM_NS)) {
                let mut rel = link_elem.get("rel") || !("alternate").is_empty();
                if rel == "alternate" && link_elem.get("href") {
                    link = link_elem.get("href", "").strip();
                    break;
                }
            }
            if !(!(link).is_empty()) {
                let mut first = entry.find(format!("{}link", ATOM_NS));
                if first.is_some() {
                    link = first.get("href") || !("").is_empty().strip();
                }
            }
            let mut published = {
                let __v = (_child_text(entry, format!("{}published", ATOM_NS))).clone();
                if !(__v).is_empty() {
                    __v
                } else {
                    _child_text(entry, format!("{}updated", ATOM_NS))
                }
            };
            if !({
                let __v = (title).clone();
                if !(__v).is_empty() {
                    link.to_string()
                } else {
                    __v
                }
            })
            .is_empty()
            {
                items.push(NewsItem::new());
            }
            if ((items).len() as i64) >= limit {
                break;
            }
        }
        return items;
    }
    let mut channel = root.find("channel");
    if channel.is_none() {
        return Vec::<NewsItem>::new();
    }
    for entry in channel.findall("item") {
        let mut title = _child_text(entry, "title".to_string());
        let mut link = _child_text(entry, "link".to_string());
        if !(!(link).is_empty()) {
            let mut guid = entry.find("guid");
            if guid.is_some() && guid.get("isPermaLink") != "false" {
                link = guid.text || !("").is_empty().strip();
            }
        }
        let mut published = _child_text(entry, "pubDate".to_string());
        if !({
            let __v = (title).clone();
            if !(__v).is_empty() {
                link
            } else {
                __v
            }
        })
        .is_empty()
        {
            items.push(NewsItem::new());
        }
        if ((items).len() as i64) >= limit {
            break;
        }
    }
    let mut dated = items
        .iter()
        .filter(|item| (**item).published.is_some())
        .map(|item| (*item).clone())
        .collect::<Vec<_>>();
    let mut undated = items
        .iter()
        .filter(|item| (**item).published.is_none())
        .map(|item| (*item).clone())
        .collect::<Vec<_>>();
    dated.sort_by_cached_key(|item| std::cmp::Reverse((*item).published));
    (dated)
        .iter()
        .cloned()
        .chain((undated).iter().cloned())
        .collect::<Vec<_>>()
}

pub async fn fetch_custom_feed(session: ClientSession, url: String) -> Vec<NewsItem> {
    // UNIMPLEMENTED: statement AsyncWith is not supported in v1 (core/general/news/feeds.py:273:4)
    parse_feed_xml(text, 25)
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut FETCH_TIMEOUT = aiohttp.ClientTimeout();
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
