use std::collections::HashMap;

use std::collections::HashSet;

use serde_json::Value;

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
        "Forbidden" | "NotFound" => Some("HTTPException"),
        "HTTPException" | "RateLimited" | "GatewayNotFound" => Some("DiscordException"),
        "ClientException" | "CommandError" | "ExtensionError" => Some("DiscordException"),
        "InteractionResponded"
        | "LoginFailure"
        | "ConnectionClosed"
        | "PrivilegedIntentsRequired"
        | "InvalidData" => Some("ClientException"),
        "ExtensionFailed"
        | "ExtensionNotFound"
        | "NoEntryPointError"
        | "ExtensionAlreadyLoaded"
        | "ExtensionNotLoaded" => Some("ExtensionError"),
        "DiscordException" => Some("Exception"),
        "ClientError" => Some("Exception"),
        "ClientResponseError" | "ClientConnectionError" | "ClientPayloadError" => {
            Some("ClientError")
        }
        "CancelledError" => Some("BaseException"),
        "ParseError" => Some("SyntaxError"),
        "gaierror" => Some("OSError"),
        "HTTPError" => Some("URLError"),
        "URLError" => Some("OSError"),
        "ZoneInfoNotFoundError" => Some("KeyError"),
        "PackageNotFoundError" => Some("ModuleNotFoundError"),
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
        let target = target.rsplit('.').next().unwrap_or(target);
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
async fn __xlate_catch_future<T, F: std::future::Future<Output = T>>(
    __f: F,
) -> Result<T, Box<dyn std::any::Any + Send>> {
    __xlate_install_exc_hook();
    let mut __f = std::pin::pin!(__f);
    std::future::poll_fn(|__cx| {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| __f.as_mut().poll(__cx))) {
            Ok(std::task::Poll::Ready(__v)) => std::task::Poll::Ready(Ok(__v)),
            Ok(std::task::Poll::Pending) => std::task::Poll::Pending,
            Err(__payload) => std::task::Poll::Ready(Err(__payload)),
        }
    })
    .await
}
fn __xlate_parse_int(s: &str) -> i64 {
    match s.trim().parse::<i64>() {
        Ok(v) => v,
        Err(_) => __xlate_raise("ValueError", format!("invalid literal for int(): '{}'", s)),
    }
}
fn __xlate_parse_float(s: &str) -> f64 {
    match s.trim().parse::<f64>() {
        Ok(v) => v,
        Err(_) => __xlate_raise(
            "ValueError",
            format!("could not convert string to float: '{}'", s),
        ),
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
pub struct __XlateTimedelta {
    pub total_us: i128,
}
impl __XlateTimedelta {
    pub fn new(days: i64, seconds: i64, microseconds: i64) -> Self {
        Self {
            total_us: (days as i128) * 86_400_000_000
                + (seconds as i128) * 1_000_000
                + (microseconds as i128),
        }
    }
    pub fn from_parts(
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
    pub fn from_parts_f64(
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
    pub fn total_seconds(&self) -> f64 {
        (self.total_us as f64) / 1_000_000.0
    }
    pub fn days(&self) -> i64 {
        self.total_us.div_euclid(86_400_000_000) as i64
    }
    pub fn seconds(&self) -> i64 {
        (self.total_us.rem_euclid(86_400_000_000) / 1_000_000) as i64
    }
    pub fn microseconds(&self) -> i64 {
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
pub struct __XlateDate {
    pub year: i64,
    pub month: i64,
    pub day: i64,
}
impl __XlateDate {
    pub fn new(year: i64, month: i64, day: i64) -> Self {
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
    pub fn isoformat(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
    pub fn strftime(&self, fmt: &str) -> String {
        __XlateDatetime::new(self.year, self.month, self.day, 0, 0, 0, 0, None).strftime(fmt)
    }
    pub fn to_ordinal(&self) -> i64 {
        let y = self.year - if self.month <= 2 { 1 } else { 0 };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * (self.month + if self.month > 2 { -3 } else { 9 }) + 2) / 5 + self.day - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146097 + doe - 305
    }
    pub fn from_ordinal(ord: i64) -> Self {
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
pub struct __XlateTimezone {
    pub offset_min: i64,
}
impl __XlateTimezone {
    pub fn utc() -> Self {
        Self { offset_min: 0 }
    }
    pub fn from_timedelta(td: __XlateTimedelta) -> Self {
        let mins = (td.total_us / 60_000_000) as i64;
        if mins <= -1440 || mins >= 1440 {
            __xlate_raise("ValueError", "offset must be a timedelta strictly between -timedelta(hours=24) and timedelta(hours=24)".to_string());
        }
        Self { offset_min: mins }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct __XlateDatetime {
    pub date: __XlateDate,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
    pub microsecond: i64,
    pub offset_min: Option<i64>,
}
impl __XlateDatetime {
    pub fn new(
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
    pub fn isoformat(&self) -> String {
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
    pub fn isoformat_sep_timespec(&self, sep: &str, timespec: &str) -> String {
        let time = match timespec {
            "hours" => format!("{:02}", self.hour),

            "minutes" => format!("{:02}:{:02}", self.hour, self.minute),

            "seconds" => format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second),

            "milliseconds" => format!(
                "{:02}:{:02}:{:02}.{:03}",
                self.hour,
                self.minute,
                self.second,
                self.microsecond / 1000
            ),

            "microseconds" => format!(
                "{:02}:{:02}:{:02}.{:06}",
                self.hour, self.minute, self.second, self.microsecond
            ),

            "auto" => {
                if self.microsecond != 0 {
                    format!(
                        "{:02}:{:02}:{:02}.{:06}",
                        self.hour, self.minute, self.second, self.microsecond
                    )
                } else {
                    format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
                }
            }

            _ => __xlate_raise(
                "ValueError",
                format!("Unknown timespec value: {}", timespec),
            ),
        };

        let base = format!(
            "{:04}-{:02}-{:02}{}{}",
            self.date.year, self.date.month, self.date.day, sep, time
        );

        match self.offset_min {
            Some(off) => {
                let sign = if off < 0 { '-' } else { '+' };

                let a = off.abs();

                format!("{}{}{:02}:{:02}", base, sign, a / 60, a % 60)
            }

            None => base,
        }
    }

    pub fn date(&self) -> __XlateDate {
        self.date
    }
    pub fn timestamp(&self) -> f64 {
        let days = self.date.to_ordinal() - 719163;
        let secs = days * 86400 + self.hour * 3600 + self.minute * 60 + self.second;
        let off = self.offset_min.unwrap_or(0) * 60;
        (secs - off) as f64 + (self.microsecond as f64) / 1_000_000.0
    }
    pub fn from_timestamp(ts: f64, tz: Option<__XlateTimezone>) -> Self {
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
    pub fn now(tz: Option<__XlateTimezone>) -> Self {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        Self::from_timestamp(ts, tz.or(Some(__XlateTimezone::utc())))
    }
    pub fn fromisoformat(s: &str) -> Self {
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
    pub fn replace_tzinfo(&self, tz: Option<__XlateTimezone>) -> Self {
        let mut out = *self;
        out.offset_min = tz.map(|t| t.offset_min);
        out
    }
    pub fn astimezone(&self, tz: __XlateTimezone) -> Self {
        let ts = self.timestamp();
        Self::from_timestamp(ts, Some(tz))
    }
    pub fn strftime(&self, fmt: &str) -> String {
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
impl std::ops::Add<__XlateTimedelta> for &__XlateDatetime {
    type Output = __XlateDatetime;
    fn add(self, rhs: __XlateTimedelta) -> __XlateDatetime {
        *self + rhs
    }
}
impl std::ops::Sub<__XlateTimedelta> for &__XlateDatetime {
    type Output = __XlateDatetime;
    fn sub(self, rhs: __XlateTimedelta) -> __XlateDatetime {
        *self - rhs
    }
}
impl std::ops::Sub<__XlateDatetime> for &__XlateDatetime {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: __XlateDatetime) -> __XlateTimedelta {
        *self - rhs
    }
}
impl std::ops::Sub<&__XlateDatetime> for __XlateDatetime {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: &__XlateDatetime) -> __XlateTimedelta {
        self - *rhs
    }
}
impl std::ops::Sub<&__XlateDatetime> for &__XlateDatetime {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: &__XlateDatetime) -> __XlateTimedelta {
        *self - *rhs
    }
}
impl std::fmt::Display for __XlateDatetime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.isoformat().replace('T', " "))
    }
}
fn __xlate_val_to_i64(__v: &serde_json::Value) -> i64 {
    match __v {
        serde_json::Value::Number(__n) => {
            if let Some(__i) = __n.as_i64() {
                __i
            } else if let Some(__f) = __n.as_f64() {
                __f as i64
            } else {
                __xlate_raise(
                    "ValueError",
                    "cannot convert JSON number to int".to_string(),
                )
            }
        }
        serde_json::Value::Bool(__b) => {
            if *__b {
                1
            } else {
                0
            }
        }
        serde_json::Value::String(__s) => __xlate_parse_int(__s),
        _ => __xlate_raise(
            "TypeError",
            "int() argument must be a string, a bytes-like object or a real number".to_string(),
        ),
    }
}
fn __xlate_val_to_f64(__v: &serde_json::Value) -> f64 {
    match __v {
        serde_json::Value::Number(__n) => __n.as_f64().unwrap_or_else(|| {
            __xlate_raise(
                "ValueError",
                "cannot convert JSON number to float".to_string(),
            )
        }),
        serde_json::Value::Bool(__b) => {
            if *__b {
                1.0
            } else {
                0.0
            }
        }
        serde_json::Value::String(__s) => __xlate_parse_float(__s),
        _ => __xlate_raise(
            "TypeError",
            "float() argument must be a string or a real number".to_string(),
        ),
    }
}

// ===== discord.py Cog/Bot registration runtime (2.7.1 metadata) =====
#[derive(Clone, Debug)]
#[allow(dead_code)]
struct __XlateCog {
    meta: serde_json::Value,
}
#[allow(dead_code)]
impl __XlateCog {
    fn new(meta: serde_json::Value) -> Self {
        Self { meta }
    }
    fn placeholder() -> Self {
        Self {
            meta: serde_json::Value::Null,
        }
    }
    fn get_qualified_name(&self) -> String {
        self.meta
            .get("qualified_name")
            .and_then(|__v| __v.as_str())
            .unwrap_or_default()
            .to_string()
    }
    fn get_description(&self) -> String {
        self.meta
            .get("description")
            .and_then(|__v| __v.as_str())
            .unwrap_or_default()
            .to_string()
    }
}
impl PartialEq for __XlateCog {
    fn eq(&self, __other: &Self) -> bool {
        self.meta == __other.meta
    }
}
impl std::fmt::Display for __XlateCog {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Cog {}>", self.get_qualified_name())
    }
}
// Merge a base Cog's registration metadata with a subclass's own:
// qualified_name/description come from the subclass; prefix and
// app commands are inherited and overridden by name (keeping the
// base position, as discord.py collects them through the MRO);
// listeners accumulate base-first.
#[allow(dead_code)]
fn __xlate_cog_meta_merge(
    __base: serde_json::Value,
    __own: serde_json::Value,
) -> serde_json::Value {
    if __base.is_null() {
        return __own;
    }
    let __merge_named = |__key: &str| -> serde_json::Value {
        let mut __out: Vec<serde_json::Value> = Vec::new();
        if let Some(__arr) = __base.get(__key).and_then(|__v| __v.as_array()) {
            __out.extend(__arr.iter().cloned());
        }
        if let Some(__arr) = __own.get(__key).and_then(|__v| __v.as_array()) {
            for __item in __arr {
                let __name = __item
                    .get("name")
                    .and_then(|__v| __v.as_str())
                    .unwrap_or_default();
                if let Some(__pos) = __out.iter().position(|__e| {
                    __e.get("name")
                        .and_then(|__v| __v.as_str())
                        .unwrap_or_default()
                        == __name
                }) {
                    __out[__pos] = __item.clone();
                } else {
                    __out.push(__item.clone());
                }
            }
        }
        serde_json::Value::Array(__out)
    };
    let mut __listeners: Vec<serde_json::Value> = Vec::new();
    if let Some(__arr) = __base.get("listeners").and_then(|__v| __v.as_array()) {
        __listeners.extend(__arr.iter().cloned());
    }
    if let Some(__arr) = __own.get("listeners").and_then(|__v| __v.as_array()) {
        __listeners.extend(__arr.iter().cloned());
    }
    let mut __m = serde_json::Map::new();
    __m.insert(
        "qualified_name".to_string(),
        __own
            .get("qualified_name")
            .cloned()
            .unwrap_or(serde_json::Value::Null),
    );
    __m.insert(
        "description".to_string(),
        __own
            .get("description")
            .cloned()
            .unwrap_or(serde_json::Value::Null),
    );
    __m.insert("commands".to_string(), __merge_named("commands"));
    __m.insert("app_commands".to_string(), __merge_named("app_commands"));
    __m.insert(
        "listeners".to_string(),
        serde_json::Value::Array(__listeners),
    );
    serde_json::Value::Object(__m)
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateCommandTree(std::rc::Rc<std::cell::RefCell<Vec<serde_json::Value>>>);
#[allow(dead_code)]
impl __XlateCommandTree {
    fn add_command(&self, __meta: serde_json::Value) {
        let __name = __meta
            .get("name")
            .and_then(|__v| __v.as_str())
            .unwrap_or_default()
            .to_string();
        let mut __cmds = self.0.borrow_mut();
        if __cmds.iter().any(|__c| {
            __c.get("name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                == __name
        }) {
            drop(__cmds);
            __xlate_raise(
                "CommandAlreadyRegistered",
                format!("Command '{}' already registered.", __name),
            );
        }
        __cmds.push(__meta);
    }
    fn remove_command(&self, __name: &str) -> Option<serde_json::Value> {
        let mut __cmds = self.0.borrow_mut();
        if let Some(__pos) = __cmds.iter().position(|__c| {
            __c.get("name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                == __name
        }) {
            Some(__cmds.remove(__pos))
        } else {
            None
        }
    }
    fn get_commands(&self) -> Vec<serde_json::Value> {
        self.0.borrow().clone()
    }
}
impl PartialEq for __XlateCommandTree {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateCommandTree {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateCommandTree {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<CommandTree commands={}>", self.0.borrow().len())
    }
}
#[allow(dead_code)]
struct __XlateBotInner {
    command_prefix: serde_json::Value,
    cogs: Vec<serde_json::Value>,
    commands: Vec<serde_json::Value>,
    app_commands: std::rc::Rc<std::cell::RefCell<Vec<serde_json::Value>>>,
    listeners: Vec<serde_json::Value>,
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateBot(std::rc::Rc<std::cell::RefCell<__XlateBotInner>>);
#[allow(dead_code)]
impl __XlateBot {
    fn new(command_prefix: serde_json::Value, help_command: bool) -> Self {
        let mut __commands: Vec<serde_json::Value> = Vec::new();
        if help_command {
            // discord.py's default help command, registered before
            // any cog command (oracle-measured metadata).
            let mut __m = serde_json::Map::new();
            __m.insert("name".to_string(), serde_json::json!("help"));
            __m.insert("aliases".to_string(), serde_json::json!([]));
            __m.insert("help".to_string(), serde_json::json!("Shows this message"));
            __m.insert("brief".to_string(), serde_json::Value::Null);
            __m.insert("description".to_string(), serde_json::json!(""));
            __m.insert("usage".to_string(), serde_json::Value::Null);
            __m.insert("hidden".to_string(), serde_json::json!(false));
            __m.insert("enabled".to_string(), serde_json::json!(true));
            __m.insert(
                "params".to_string(),
                serde_json::json!([{
                    "name": "command",
                    "annotation": "Optional[str]",
                    "required": false,
                    "has_default": true,
                    "default": null,
                }]),
            );
            __commands.push(serde_json::Value::Object(__m));
        }
        Self(std::rc::Rc::new(std::cell::RefCell::new(__XlateBotInner {
            command_prefix,
            cogs: Vec::new(),
            commands: __commands,
            app_commands: std::rc::Rc::new(std::cell::RefCell::new(Vec::new())),
            listeners: Vec::new(),
        })))
    }
    fn placeholder() -> Self {
        Self::new(serde_json::Value::Null, false)
    }
    fn add_cog(&self, __meta: serde_json::Value) {
        let __name = __meta
            .get("qualified_name")
            .and_then(|__v| __v.as_str())
            .unwrap_or_default()
            .to_string();
        let mut __b = self.0.borrow_mut();
        if __b.cogs.iter().any(|__c| {
            __c.get("qualified_name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                == __name
        }) {
            drop(__b);
            __xlate_raise(
                "ClientException",
                format!("Cog named '{}' already loaded", __name),
            );
        }
        if let Some(__arr) = __meta.get("commands").and_then(|__v| __v.as_array()) {
            __b.commands.extend(__arr.iter().cloned());
        }
        if let Some(__arr) = __meta.get("app_commands").and_then(|__v| __v.as_array()) {
            __b.app_commands.borrow_mut().extend(__arr.iter().cloned());
        }
        if let Some(__arr) = __meta.get("listeners").and_then(|__v| __v.as_array()) {
            for __l in __arr {
                let mut __m = serde_json::Map::new();
                __m.insert("cog".to_string(), serde_json::Value::String(__name.clone()));
                __m.insert("event".to_string(), __l.clone());
                __b.listeners.push(serde_json::Value::Object(__m));
            }
        }
        __b.cogs.push(__meta);
    }
    fn remove_cog(&self, __name: &str) -> Option<serde_json::Value> {
        let mut __b = self.0.borrow_mut();
        let __pos = __b.cogs.iter().position(|__c| {
            __c.get("qualified_name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                == __name
        })?;
        let __meta = __b.cogs.remove(__pos);
        if let Some(__arr) = __meta.get("commands").and_then(|__v| __v.as_array()) {
            let __names: Vec<String> = __arr
                .iter()
                .filter_map(|__c| {
                    __c.get("name")
                        .and_then(|__v| __v.as_str())
                        .map(|__s| __s.to_string())
                })
                .collect();
            __b.commands.retain(|__c| {
                !__names.contains(
                    &__c.get("name")
                        .and_then(|__v| __v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                )
            });
        }
        if let Some(__arr) = __meta.get("app_commands").and_then(|__v| __v.as_array()) {
            let __names: Vec<String> = __arr
                .iter()
                .filter_map(|__c| {
                    __c.get("name")
                        .and_then(|__v| __v.as_str())
                        .map(|__s| __s.to_string())
                })
                .collect();
            __b.app_commands.borrow_mut().retain(|__c| {
                !__names.contains(
                    &__c.get("name")
                        .and_then(|__v| __v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                )
            });
        }
        __b.listeners.retain(|__l| {
            __l.get("cog")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                != __name
        });
        Some(__meta)
    }
    fn get_cog_meta(&self, __name: &str) -> Option<serde_json::Value> {
        self.0
            .borrow()
            .cogs
            .iter()
            .find(|__c| {
                __c.get("qualified_name")
                    .and_then(|__v| __v.as_str())
                    .unwrap_or_default()
                    == __name
            })
            .cloned()
    }
    fn get_cogs(&self) -> serde_json::Value {
        let __b = self.0.borrow();
        let mut __m = serde_json::Map::new();
        for __c in &__b.cogs {
            let __name = __c
                .get("qualified_name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                .to_string();
            __m.insert(__name, __c.clone());
        }
        serde_json::Value::Object(__m)
    }
    fn get_command_prefix(&self) -> serde_json::Value {
        self.0.borrow().command_prefix.clone()
    }
    fn get_tree(&self) -> __XlateCommandTree {
        __XlateCommandTree(self.0.borrow().app_commands.clone())
    }
    fn registration_snapshot(&self) -> serde_json::Value {
        let __b = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("command_prefix".to_string(), __b.command_prefix.clone());
        __m.insert(
            "cogs".to_string(),
            serde_json::Value::Array(
                __b.cogs
                    .iter()
                    .map(|__c| {
                        __c.get("qualified_name")
                            .cloned()
                            .unwrap_or(serde_json::Value::Null)
                    })
                    .collect(),
            ),
        );
        __m.insert(
            "commands".to_string(),
            serde_json::Value::Array(__b.commands.clone()),
        );
        __m.insert(
            "app_commands".to_string(),
            serde_json::Value::Array(__b.app_commands.borrow().clone()),
        );
        __m.insert(
            "listeners".to_string(),
            serde_json::Value::Array(__b.listeners.clone()),
        );
        serde_json::Value::Object(__m)
    }
}
impl PartialEq for __XlateBot {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateBot {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateBot {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Bot cogs={}>", self.0.borrow().cogs.len())
    }
}
// Opaque transport values: only their identity as command
// callback parameters is modelled.
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
struct __XlateContext;
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
struct __XlateInteraction;
impl std::fmt::Display for __XlateContext {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Context>")
    }
}
impl std::fmt::Display for __XlateInteraction {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Interaction>")
    }
}

// import logging (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/muted/cog.py:3:0)

// import discord.ext (subset mapped)

// import datetime (mapped)

// UNIMPLEMENTED: project import `core.channel_safety` has unresolved symbol(s): is_hidden_channel (core/support/muted/cog.py:7:0)

pub use crate::core::support::panel_v2::as_embed_v2;
// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): wrap_panel_view (core/support/muted/cog.py:8:0)

pub use crate::core::support::storage::KVStore;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.muted")))
}

pub const NAMESPACE: &str = "muted";

// UNIMPLEMENTED: function `parse_guild` has unannotated parameter(s): value (core/support/muted/cog.py:16:0)

pub struct Muted {
    pub __base: __XlateCog,
    pub bot: __XlateBot,
    pub store: crate::core::support::storage::KVStore,
    pub mute_tasks: HashMap<(i64, i64), __XlateDatetime>,
    pub admin_roles: HashMap<i64, i64>,
    pub embed_color: i64,
}
impl Muted {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateCog::new({
                let mut __m = serde_json::Map::new();
                __m.insert(
                    "qualified_name".to_string(),
                    serde_json::Value::String("Muted".to_string()),
                );
                __m.insert("description".to_string(), serde_json::Value::String("ミュートの期限と管理ロールは core/support/storage.py（Supabase の bot_kv、namespace \"muted\"）に、\nサーバーごとに 1 件 {\"mutes\": {user_id: 期限}, \"admin_role_id\": ロールID} で保存する。".to_string()));
                __m.insert("commands".to_string(), serde_json::Value::Array(vec![]));
                __m.insert("app_commands".to_string(), serde_json::Value::Array(vec![]));
                __m.insert("listeners".to_string(), serde_json::Value::Array(vec![]));
                serde_json::Value::Object(__m)
            }),
            bot: __XlateBot::placeholder(),
            store: KVStore::__xlate_placeholder(),
            mute_tasks: std::collections::HashMap::new(),
            admin_roles: std::collections::HashMap::new(),
            embed_color: 0i64,
        }
    }
    pub fn new(bot: __XlateBot, store: Option<KVStore>) -> Self {
        let mut __this = Self::__xlate_placeholder();
        __this.bot = bot.clone();
        __this.store = {
            let __v = (store).clone();
            if (__v).as_ref().is_some_and(|__x| true) {
                __v.unwrap()
            } else {
                todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature")
            }
        };
        __this.mute_tasks = serde_json::Value::Object(vec![].into_iter().collect());
        __this.admin_roles = serde_json::Value::Object(vec![].into_iter().collect());
        __this._apply(&(__this.store.load_local()), true);
        __this.embed_color = 16777215;
        __this.check_mute_expiry.start();
        __this
    }
    pub fn __xlate_cog_meta(&self) -> serde_json::Value {
        self.__base.meta.clone()
    }
    pub fn get_qualified_name(&self) -> String {
        "Muted".to_string()
    }
    pub fn get_description(&self) -> String {
        "ミュートの期限と管理ロールは core/support/storage.py（Supabase の bot_kv、namespace \"muted\"）に、\nサーバーごとに 1 件 {\"mutes\": {user_id: 期限}, \"admin_role_id\": ロールID} で保存する。".to_string()
    }
    pub fn cog_unload(&self) {
        self.check_mute_expiry.cancel();
    }
    pub fn _apply(&self, data: &Value, replace: bool) {
        if replace {
            self.mute_tasks.clear();
            self.admin_roles.clear();
        }
        for (key, value) in data.as_object().unwrap().iter() {
            let mut guild_id: i64 = 0i64;
            {
                __xlate_install_exc_hook();
                let mut __try_ret_2: Option<()> = None;
                let mut __try_pend_3: Option<Box<dyn std::any::Any + Send>> = None;
                let mut __try_jump_0: u8 = 0;
                let __try_res_1 =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                        guild_id = __xlate_parse_int(key);
                        None
                    }));
                match __try_res_1 {
                    Ok(__r) => {
                        if __r.is_some() {
                            __try_ret_2 = __r;
                        } else {
                        }
                    }
                    Err(__payload) => {
                        if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                            let __exc = __exc.clone();
                            if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                                let __h_res_4 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<()> {
                                        {
                                            __try_jump_0 = 2;
                                            return None;
                                        }
                                        None
                                    }),
                                );
                                match __h_res_4 {
                                    Ok(__hr) => {
                                        __try_ret_2 = __hr;
                                    }
                                    Err(__hp) => {
                                        __try_pend_3 = Some(__hp);
                                    }
                                }
                            } else {
                                __try_pend_3 = Some(__payload);
                            }
                        } else {
                            __try_pend_3 = Some(__payload);
                        }
                    }
                }
                if let Some(__p) = __try_pend_3 {
                    std::panic::resume_unwind(__p);
                }
                if let Some(__v) = __try_ret_2 {
                    return;
                }
                if __try_jump_0 == 1 {
                    break;
                } else if __try_jump_0 == 2 {
                    continue;
                }
            }
            let (mut mutes, mut role_id) = parse_guild(value);
            for (user_id, expire) in mutes.iter() {
                self.mute_tasks.insert((guild_id, user_id), expire);
            }
            if role_id.is_some() {
                self.admin_roles.insert(guild_id, role_id.unwrap());
            }
        }
    }
    pub fn guild_value(&self, guild_id: i64) -> Value {
        let mut mutes = serde_json::Value::Object(
            {
                let mut __v = self
                    .mute_tasks
                    .iter()
                    .map(|(__k, __v)| (__k.clone(), __v.clone()))
                    .collect::<Vec<_>>()
                    .clone();
                let __rev = false;
                __v.sort_by(|__a, __b| {
                    let __o = __a.cmp(__b);
                    if __rev {
                        __o.reverse()
                    } else {
                        __o
                    }
                });
                __v
            }
            .iter()
            .filter_map(|__comp_item| {
                let ((gid, uid), expire) = __comp_item.clone();
                if gid == guild_id {
                    Some((
                        format!("{}", uid),
                        serde_json::to_value(&(expire.isoformat())).unwrap(),
                    ))
                } else {
                    None
                }
            })
            .collect::<serde_json::Map<_, _>>(),
        );
        let mut value = serde_json::Value::Object(vec![].into_iter().collect());
        if __truthy(&(mutes)) {
            value["mutes"] = serde_json::to_value(&(mutes)).unwrap();
        }
        if self.admin_roles.contains_key(&guild_id) {
            value["admin_role_id"] = serde_json::to_value(
                &(self
                    .admin_roles
                    .get(&guild_id)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", guild_id)))
                    .clone()),
            )
            .unwrap();
        }
        value
    }
    pub async fn save(&self, guild_id: i64) {
        let mut value = self.guild_value(guild_id);
        if __truthy(&(value)) {
            (self.store.set(format!("{}", guild_id), &(value), true)).await;
        } else {
            (self.store.delete(format!("{}", guild_id), true)).await;
        }
    }
    pub async fn load_remote(&self) {
        let mut local_guilds = ((self.mute_tasks)
            .keys()
            .cloned()
            .collect::<Vec<_>>()
            .into_iter()
            .filter_map(|__comp_item| {
                let (gid, _) = __comp_item.clone();
                Some(gid)
            })
            .collect::<std::collections::HashSet<_>>())
        .union(
            &((self.admin_roles)
                .keys()
                .cloned()
                .collect::<Vec<_>>()
                .into_iter()
                .copied()
                .collect::<std::collections::HashSet<_>>()),
        )
        .cloned()
        .collect::<std::collections::HashSet<_>>();
        let mut local_only_values = serde_json::Value::Object(vec![].into_iter().collect());
        let mut remote = (self.store.load_all()).await;
        let mut remote_guilds = std::collections::HashSet::new();
        for key in {
            let __v = (remote);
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
            {
                __xlate_install_exc_hook();
                let mut __try_ret_6: Option<()> = None;
                let mut __try_pend_7: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_5 =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                        {
                            remote_guilds
                                .insert(serde_json::to_value(&(__xlate_val_to_i64(&key))).unwrap());
                        };
                        None
                    }));
                match __try_res_5 {
                    Ok(__r) => {
                        if __r.is_some() {
                            __try_ret_6 = __r;
                        } else {
                        }
                    }
                    Err(__payload) => {
                        if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                            let __exc = __exc.clone();
                            if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                                let __h_res_8 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<()> { None }),
                                );
                                match __h_res_8 {
                                    Ok(__hr) => {
                                        __try_ret_6 = __hr;
                                    }
                                    Err(__hp) => {
                                        __try_pend_7 = Some(__hp);
                                    }
                                }
                            } else {
                                __try_pend_7 = Some(__payload);
                            }
                        } else {
                            __try_pend_7 = Some(__payload);
                        }
                    }
                }
                if let Some(__p) = __try_pend_7 {
                    std::panic::resume_unwind(__p);
                }
                if let Some(__v) = __try_ret_6 {
                    return;
                }
            }
        }
        for gid in (local_guilds)
            .difference(&(remote_guilds))
            .cloned()
            .collect::<std::collections::HashSet<_>>()
            .iter()
            .cloned()
        {
            local_only_values[gid] = serde_json::to_value(&(self.guild_value(gid))).unwrap();
        }
        self._apply(&(remote), true);
        for (gid, value) in local_only_values.as_object().unwrap().iter() {
            self._apply(
                &(serde_json::Value::Object(
                    vec![((format!("{}", gid)).to_string(), (value).clone())]
                        .into_iter()
                        .collect(),
                )),
                false,
            );
            (self.save(gid)).await;
        }
    }
    // UNIMPLEMENTED: function `is_admin_role` has unannotated parameter(s): interaction (core/support/muted/cog.py:104:4)
    // UNIMPLEMENTED: function `get_or_create_muted_role` has unannotated parameter(s): guild (core/support/muted/cog.py:115:4)
    // UNIMPLEMENTED: decorator `@tasks.loop(minutes=1)` is unsupported by default (core/support/muted/cog.py:122:4)
    pub async fn check_mute_expiry(&self) {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_10: Option<()> = None;
            let mut __try_pend_11: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_9 = __xlate_catch_future((async || -> Option<()> {
                (self.unmute_expired({ None })).await;
                None
            })())
            .await;
            match __try_res_9 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_10 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_12 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<()> {
                                    __data_logger().exception(&format!(
                                        "{}",
                                        "ミュート解除の確認に失敗しました"
                                    ));
                                    None
                                }),
                            );
                            match __h_res_12 {
                                Ok(__hr) => {
                                    __try_ret_10 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_11 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_11 = Some(__payload);
                        }
                    } else {
                        __try_pend_11 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_11 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_10 {
                return;
            }
        }
    }
    // UNIMPLEMENTED: decorator `@check_mute_expiry.before_loop` is unsupported by default (core/support/muted/cog.py:130:4)
    pub async fn before_check_mute_expiry(&self) {
        let mut wait = getattr(self.bot, "wait_until_ready", ());
        if wait.is_some() {
            (wait()).await;
        }
        {
            __xlate_install_exc_hook();
            let mut __try_ret_14: Option<()> = None;
            let mut __try_pend_15: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_13 = __xlate_catch_future((async || -> Option<()> {
                (self.load_remote()).await;
                None
            })())
            .await;
            match __try_res_13 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_14 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_16 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<()> {
                                    __data_logger().exception(&format!("{}", "ミュートの保存データを読み直せませんでした（ローカルの控えで続けます）"));
                                    None
                                }),
                            );
                            match __h_res_16 {
                                Ok(__hr) => {
                                    __try_ret_14 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_15 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_15 = Some(__payload);
                        }
                    } else {
                        __try_pend_15 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_15 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_14 {
                return;
            }
        }
    }
    pub async fn unmute_expired(&self, mut now: Option<__XlateDatetime>) -> Vec<(i64, i64)> {
        now = Some({
            let __v = (now).clone();
            if (__v).as_ref().is_some_and(|__x| true) {
                __v.unwrap()
            } else {
                __XlateDatetime::now(Some(__XlateTimezone::utc()))
            }
        });
        let mut done: Vec<(i64, i64)> = Vec::new();
        for (key, expire_time) in self
            .mute_tasks
            .iter()
            .map(|(__k, __v)| (__k.clone(), __v.clone()))
            .collect::<Vec<_>>()
            .iter()
            .cloned()
            .collect::<Vec<_>>()
        {
            if now.clone().unwrap() < expire_time {
                continue;
            }
            {
                __xlate_install_exc_hook();
                let mut __try_ret_19: Option<Vec<(i64, i64)>> = None;
                let mut __try_pend_20: Option<Box<dyn std::any::Any + Send>> = None;
                let mut __try_jump_17: u8 = 0;
                let __try_res_18 = __xlate_catch_future((async || -> Option<Vec<(i64, i64)>> {
                    if (self._unmute(todo!(
                        "UNIMPLEMENTED: starred unpacking expression is unsupported"
                    )))
                    .await
                    {
                        done.push(key.clone());
                    }
                    None
                })())
                .await;
                match __try_res_18 {
                    Ok(__r) => {
                        if __r.is_some() {
                            __try_ret_19 = __r;
                        } else {
                        }
                    }
                    Err(__payload) => {
                        if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                            let __exc = __exc.clone();
                            if __xlate_exc_matches(&__exc, "Exception") {
                                let __h_res_21 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<Vec<(i64, i64)>> {
                                        __data_logger().exception(&format!("ミュート解除に失敗しました: guild={} user={}", todo!("UNIMPLEMENTED: starred unpacking expression is unsupported")));
                                        {
                                            __try_jump_17 = 2;
                                            return None;
                                        }
                                        None
                                    }),
                                );
                                match __h_res_21 {
                                    Ok(__hr) => {
                                        __try_ret_19 = __hr;
                                    }
                                    Err(__hp) => {
                                        __try_pend_20 = Some(__hp);
                                    }
                                }
                            } else {
                                __try_pend_20 = Some(__payload);
                            }
                        } else {
                            __try_pend_20 = Some(__payload);
                        }
                    }
                }
                if let Some(__p) = __try_pend_20 {
                    std::panic::resume_unwind(__p);
                }
                if let Some(__v) = __try_ret_19 {
                    return __v;
                }
                if __try_jump_17 == 1 {
                    break;
                } else if __try_jump_17 == 2 {
                    continue;
                }
            }
            if done.contains(&(key)) && self.mute_tasks.get(&key).cloned() == expire_time {
                {
                    let __k = key;
                    if self.mute_tasks.remove(&__k).is_none() {
                        __xlate_raise("KeyError", format!("{:?}", __k));
                    }
                }
            }
        }
        for guild_id in {
            let mut __v = done
                .iter()
                .filter_map(|__comp_item| {
                    let (gid, _) = __comp_item.clone();
                    Some(gid)
                })
                .collect::<std::collections::HashSet<_>>()
                .iter()
                .cloned()
                .collect::<Vec<_>>();
            let __rev = false;
            __v.sort_by(|__a, __b| {
                let __o = __a.cmp(__b);
                if __rev {
                    __o.reverse()
                } else {
                    __o
                }
            });
            __v
        } {
            (self.save(guild_id)).await;
        }
        done
    }
    pub async fn _unmute(&self, guild_id: i64, user_id: i64) -> bool {
        let mut guild =
            todo!("UNIMPLEMENTED: discord transport method .get_guild() is unsupported");
        if guild.is_none() {
            let mut is_ready = getattr(self.bot, "is_ready", ());
            return {
                let _ = (is_ready);
                false
            } && is_ready();
        }
        let mut member = guild.get_member(user_id);
        if member.is_none() {
            let mut fetch_member = getattr(guild, "fetch_member", ());
            if {
                let _ = &fetch_member;
                false
            } {
                {
                    __xlate_install_exc_hook();
                    let mut __try_ret_23: Option<bool> = None;
                    let mut __try_pend_24: Option<Box<dyn std::any::Any + Send>> = None;
                    let __try_res_22 = __xlate_catch_future((async || -> Option<bool> {
                        member = (fetch_member(user_id)).await;
                        None
                    })())
                    .await;
                    match __try_res_22 {
                        Ok(__r) => {
                            if __r.is_some() {
                                __try_ret_23 = __r;
                            } else {
                            }
                        }
                        Err(__payload) => {
                            if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                                let __exc = __exc.clone();
                                if __xlate_exc_matches(&__exc, "discord.NotFound") {
                                    let __h_res_25 = std::panic::catch_unwind(
                                        std::panic::AssertUnwindSafe(|| -> Option<bool> {
                                            member = ();
                                            None
                                        }),
                                    );
                                    match __h_res_25 {
                                        Ok(__hr) => {
                                            __try_ret_23 = __hr;
                                        }
                                        Err(__hp) => {
                                            __try_pend_24 = Some(__hp);
                                        }
                                    }
                                } else if __xlate_exc_matches(&__exc, "discord.HTTPException") {
                                    let __h_res_26 = std::panic::catch_unwind(
                                        std::panic::AssertUnwindSafe(|| -> Option<bool> {
                                            __data_logger().warning(&format!("ミュート解除: メンバー取得に失敗しました（次の確認でやり直します）: guild={} user={}", guild_id, user_id));
                                            return Some(false);
                                            None
                                        }),
                                    );
                                    match __h_res_26 {
                                        Ok(__hr) => {
                                            __try_ret_23 = __hr;
                                        }
                                        Err(__hp) => {
                                            __try_pend_24 = Some(__hp);
                                        }
                                    }
                                } else {
                                    __try_pend_24 = Some(__payload);
                                }
                            } else {
                                __try_pend_24 = Some(__payload);
                            }
                        }
                    }
                    if let Some(__p) = __try_pend_24 {
                        std::panic::resume_unwind(__p);
                    }
                    if let Some(__v) = __try_ret_23 {
                        return __v;
                    }
                }
            }
        }
        let mut role = discord.utils.get(guild.roles);
        if member.is_none() || role.is_none() {
            return true;
        }
        {
            __xlate_install_exc_hook();
            let mut __try_ret_28: Option<bool> = None;
            let mut __try_pend_29: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_27 = __xlate_catch_future((async || -> Option<bool> {
                (member.remove_roles(role)).await;
                None
            })())
            .await;
            match __try_res_27 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_28 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "discord.Forbidden") {
                            let __h_res_30 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<bool> {
                                    __data_logger().warning(&format!("権限がないためミュートを解除できませんでした: guild={} user={}", guild_id, user_id));
                                    return Some(true);
                                    None
                                }),
                            );
                            match __h_res_30 {
                                Ok(__hr) => {
                                    __try_ret_28 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_29 = Some(__hp);
                                }
                            }
                        } else if __xlate_exc_matches(&__exc, "discord.HTTPException") {
                            let __h_res_31 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<bool> {
                                    __data_logger().warning(&format!("ミュート解除に失敗しました（次の確認でやり直します）: guild={} user={}", guild_id, user_id));
                                    return Some(false);
                                    None
                                }),
                            );
                            match __h_res_31 {
                                Ok(__hr) => {
                                    __try_ret_28 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_29 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_29 = Some(__payload);
                        }
                    } else {
                        __try_pend_29 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_29 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_28 {
                return __v;
            }
        }
        true
    }
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/support/muted/cog.py:197:4)
    // UNIMPLEMENTED: function `show_muted_settings` has unannotated parameter(s): interaction (core/support/muted/cog.py:260:4)
    // UNIMPLEMENTED: function `muted_setting` has unannotated parameter(s): isolation_channel (core/support/muted/cog.py:272:4)
}

pub async fn setup(bot: __XlateBot) {
    {
        let __bot = bot.clone();
        __bot.add_cog(Muted::new(bot, { None }).__xlate_cog_meta())
    };
}

fn main() {}
