//! Bot が参加しているサーバーの一覧（Web ダッシュボードの導入判定用）。
//!
//! core/support/storage.py（自前API の bot_kv、namespace "guild_registry"）に、サーバーごとに
//! ``{"name": ..., "member_count": ..., "icon": ..., "updated_at": ...}`` を保存する。
//! Web ダッシュボードはこの一覧を「Bot が導入されているサーバー」の正として読む
//! （設定の有無では判定できないため）。
//!
//! 加えて、ダッシュボードのチャンネル/ロール選択UIのために、サーバー構造の
//! スナップショット（channels / roles / bots / bot: ID・名前・種別・並び順のみ。
//! メッセージ内容や一般メンバーの個人情報は載せない）も同じ値に含める。
//!
//! 起動時（on_ready）に全件を書き直し、参加・退出のたびに 1 件だけ更新する。
//! 構造の定期更新は公開ランキング Cog の1時間ループが sync_all を兼ねる。
//! 書き込みはすべて background（失敗しても Bot の動作は止めない。次回起動時に直る）。

use std::collections::HashMap;

use std::collections::HashSet;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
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
    fn isoformat_sep_timespec(&self, sep: &str, timespec: &str) -> String {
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

// import datetime (mapped)

// import logging (mapped)

// typing import (Any, Optional) (erased)

pub use crate::core::support::storage::KVStore;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.guild_registry"))
}

pub const NAMESPACE: &str = "guild_registry";

pub const HISTORY_NAMESPACE: &str = "guild_history";

pub fn _now_iso() -> String {
    datetime.datetime.now(datetime.timezone.utc).isoformat()
}

pub fn count_recent_joins(events: &Value, now: __XlateDatetime, days: i64) -> i64 {
    if !(events.is_array() || events.is_array()) {
        return 0;
    }
    let mut cutoff = ((now) - (__XlateTimedelta::from_parts(days, 0, 0, 0, 0, 0, 0)));
    let mut total = 0;
    for event in {
        let __v = (events);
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
        if !(event.is_object()) || __get(&event, "event").as_str() != Some("joined") {
            continue;
        }
        let mut at = __get(&event, "at");
        if !(at.is_string()) {
            continue;
        }
        // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (when) escape into enclosing scope (core/support/guild_registry.py:46:8)
        if when.tzinfo.is_none() {
            let mut when = when.replace();
        }
        if when >= cutoff {
            total += 1;
        }
    }
    total
}

pub fn _structure(guild: &Value) -> Value {
    let mut channels: Vec<Value> = Vec::<serde_json::Value>::new();
    for channel in {
        let __v = (guild
            .get("channels")
            .cloned()
            .unwrap_or(serde_json::to_value(&(())).unwrap()))
        .clone();
        if {
            let _ = (__v);
            false
        } {
            __v
        } else {
            vec![]
        }
    } {
        let mut channel_id = {
            let _ = &channel;
            ()
        };
        if !({
            let _ = &channel_id;
            false
        }) || ({
            let _ = &channel_id;
            false
        }) {
            continue;
        }
        let mut ctype = {
            let _ = &channel;
            ()
        };
        channels.push(serde_json::Value::Object(
            vec![
                (
                    ("id").to_string(),
                    serde_json::to_value(&(format!("{}", channel_id))).unwrap(),
                ),
                (
                    ("name").to_string(),
                    serde_json::to_value(
                        &(format!("{}", {
                            let __v = ({
                                let _ = &channel;
                                ""
                            })
                            .clone();
                            if !(__v).is_empty() {
                                __v
                            } else {
                                ""
                            }
                        })),
                    )
                    .unwrap(),
                ),
                (
                    ("type").to_string(),
                    serde_json::to_value(
                        &({
                            let __v = ({
                                let _ = &ctype;
                                0
                            })
                            .clone();
                            if (__v != 0) {
                                __v
                            } else {
                                0
                            }
                        } as i64),
                    )
                    .unwrap(),
                ),
                (
                    ("position").to_string(),
                    serde_json::to_value(
                        &({
                            let __v = ({
                                let _ = &channel;
                                0
                            })
                            .clone();
                            if (__v != 0) {
                                __v
                            } else {
                                0
                            }
                        } as i64),
                    )
                    .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        ));
    }
    channels.sort_by_cached_key(|item| {
        (
            (*item)
                .get("position")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "position")))
                .clone(),
            ((*item)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone() as i64),
        )
    });
    let mut roles: Vec<Value> = Vec::<serde_json::Value>::new();
    for role in {
        let __v = (guild
            .get("roles")
            .cloned()
            .unwrap_or(serde_json::to_value(&(())).unwrap()))
        .clone();
        if {
            let _ = (__v);
            false
        } {
            __v
        } else {
            vec![]
        }
    } {
        let mut role_id = {
            let _ = &role;
            ()
        };
        if !({
            let _ = &role_id;
            false
        }) || ({
            let _ = &role_id;
            false
        }) {
            continue;
        }
        roles.push(serde_json::Value::Object(
            vec![
                (
                    ("id").to_string(),
                    serde_json::to_value(&(format!("{}", role_id))).unwrap(),
                ),
                (
                    ("name").to_string(),
                    serde_json::to_value(
                        &(format!("{}", {
                            let __v = ({
                                let _ = &role;
                                ""
                            })
                            .clone();
                            if !(__v).is_empty() {
                                __v
                            } else {
                                ""
                            }
                        })),
                    )
                    .unwrap(),
                ),
                (
                    ("position").to_string(),
                    serde_json::to_value(
                        &({
                            let __v = ({
                                let _ = &role;
                                0
                            })
                            .clone();
                            if (__v != 0) {
                                __v
                            } else {
                                0
                            }
                        } as i64),
                    )
                    .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        ));
    }
    roles.sort_by_cached_key(|item| {
        (
            -(*item)
                .get("position")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "position")))
                .clone(),
            ((*item)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone() as i64),
        )
    });
    let mut bots: Vec<HashMap<String, String>> = Vec::<HashMap<String, String>>::new();
    for member in {
        let __v = (guild
            .get("members")
            .cloned()
            .unwrap_or(serde_json::to_value(&(())).unwrap()))
        .clone();
        if {
            let _ = (__v);
            false
        } {
            __v
        } else {
            vec![]
        }
    } {
        let mut member_id = {
            let _ = &member;
            ()
        };
        if !({
            let _ = &member;
            false
        }) {
            continue;
        }
        if !({
            let _ = &member_id;
            false
        }) || ({
            let _ = &member_id;
            false
        }) {
            continue;
        }
        bots.push(serde_json::Value::Object(
            vec![
                (
                    ("id").to_string(),
                    serde_json::to_value(&(format!("{}", member_id))).unwrap(),
                ),
                (
                    ("name").to_string(),
                    serde_json::to_value(
                        &(format!("{}", {
                            let __v = ({
                                let _ = &member;
                                ()
                            })
                            .clone();
                            if {
                                let _ = (__v);
                                false
                            } {
                                __v
                            } else {
                                {
                                    let __v = ({
                                        let _ = &member;
                                        ""
                                    })
                                    .clone();
                                    if !(__v).is_empty() {
                                        __v
                                    } else {
                                        ""
                                    }
                                }
                            }
                        })),
                    )
                    .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        ));
    }
    bots.sort_by_cached_key(|item| {
        __xlate_parse_int(
            &(*item)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "id")))
                .clone(),
        )
    });
    let mut me = guild
        .get("me")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    let mut me_id = if me.is_some() {
        {
            let _ = &me;
            ()
        }
    } else {
        ()
    };
    let mut bot_info = ();
    if ({
        let _ = &me_id;
        false
    }) && !({
        let _ = &me_id;
        false
    }) {
        bot_info = serde_json::Value::Object(
            vec![
                (
                    ("id").to_string(),
                    serde_json::to_value(&(format!("{}", me_id))).unwrap(),
                ),
                (
                    ("name").to_string(),
                    serde_json::to_value(
                        &(format!("{}", {
                            let __v = ({
                                let _ = &me;
                                ()
                            })
                            .clone();
                            if {
                                let _ = (__v);
                                false
                            } {
                                __v
                            } else {
                                {
                                    let __v = ({
                                        let _ = &me;
                                        ""
                                    })
                                    .clone();
                                    if !(__v).is_empty() {
                                        __v
                                    } else {
                                        ""
                                    }
                                }
                            }
                        })),
                    )
                    .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
    }
    serde_json::Value::Object(
        vec![
            (
                ("channels").to_string(),
                serde_json::to_value(&(channels)).unwrap(),
            ),
            (
                ("roles").to_string(),
                serde_json::to_value(&(roles)).unwrap(),
            ),
            (("bots").to_string(), serde_json::to_value(&(bots)).unwrap()),
            (
                ("bot").to_string(),
                serde_json::to_value(&(bot_info)).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

pub fn _guild_value(guild: &Value) -> Value {
    let mut icon = guild
        .get("icon")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    let mut icon_key = if icon.is_some() {
        {
            let _ = &icon;
            ()
        }
    } else {
        ()
    };
    {
        let mut __dict_1 = serde_json::Map::new();
        __dict_1.insert(
            ("name").to_string(),
            serde_json::to_value(
                &(format!("{}", {
                    let __v = (guild
                        .get("name")
                        .cloned()
                        .unwrap_or(serde_json::to_value(&("")).unwrap()))
                    .clone();
                    if !(__v).is_empty() {
                        __v
                    } else {
                        ""
                    }
                })),
            )
            .unwrap(),
        );
        __dict_1.insert(
            ("member_count").to_string(),
            serde_json::to_value(
                &({
                    let __v = (guild
                        .get("member_count")
                        .cloned()
                        .unwrap_or(serde_json::to_value(&(0)).unwrap()))
                    .clone();
                    if (__v != 0) {
                        __v
                    } else {
                        0
                    }
                } as i64),
            )
            .unwrap(),
        );
        __dict_1.insert(
            ("icon").to_string(),
            serde_json::to_value(
                &(if ({
                    let _ = &icon_key;
                    false
                }) {
                    {
                        let _ = (icon_key);
                        serde_json::Value::Null
                    }
                } else {
                    {
                        let _ = (());
                        serde_json::Value::Null
                    }
                }),
            )
            .unwrap(),
        );
        __dict_1.insert(
            ("updated_at").to_string(),
            serde_json::to_value(&(datetime.datetime.now(datetime.timezone.utc).isoformat()))
                .unwrap(),
        );
        match &(_structure(guild)) {
            serde_json::Value::Object(__dm) => {
                for (__dk, __dv) in __dm {
                    __dict_1.insert(__dk.clone(), __dv.clone());
                }
            }
            __other => {
                __xlate_raise(
                    "TypeError",
                    format!(
                        "'{}' object is not a mapping",
                        match __other {
                            serde_json::Value::Null => "NoneType",
                            serde_json::Value::Bool(_) => "bool",
                            serde_json::Value::Number(__n) =>
                                if __n.is_i64() || __n.is_u64() {
                                    "int"
                                } else {
                                    "float"
                                },
                            serde_json::Value::String(_) => "str",
                            serde_json::Value::Array(_) => "list",
                            serde_json::Value::Object(_) => "dict",
                        }
                    ),
                );
            }
        }
        serde_json::Value::Object(__dict_1)
    }
}

pub struct GuildRegistry {
    pub kv: crate::core::support::storage::KVStore,
    pub history_kv: crate::core::support::storage::KVStore,
}
impl GuildRegistry {
    pub fn __xlate_placeholder() -> Self {
        Self {
            kv: KVStore::__xlate_placeholder(),
            history_kv: KVStore::__xlate_placeholder(),
        }
    }
    pub fn new(kv: Option<KVStore>, history_kv: Option<KVStore>) -> Self {
        let mut __this = Self {
            kv: KVStore::__xlate_placeholder(),
            history_kv: KVStore::__xlate_placeholder(),
        };
        __this.kv = {
            let __v = (kv).clone();
            if (__v).as_ref().is_some_and(|__x| true) {
                __v.unwrap()
            } else {
                todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature")
            }
        };
        __this.history_kv = {
            let __v = (history_kv).clone();
            if (__v).as_ref().is_some_and(|__x| true) {
                __v.unwrap()
            } else {
                todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature")
            }
        };
        __this
    }
    pub async fn record(&mut self, guild: &Value) {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_3: Option<()> = None;
            let mut __try_pend_4: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_2 = __xlate_catch_future((async || -> Option<()> {
                (self.kv.set(
                    format!("{}", (guild.id as i64)),
                    &(_guild_value(guild)),
                    false,
                ))
                .await;
                None
            })())
            .await;
            match __try_res_2 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_3 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_5 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<()> {
                                    __data_logger().exception(&format!(
                                        "サーバー一覧への登録に失敗しました: guild={}",
                                        guild
                                            .get("id")
                                            .cloned()
                                            .unwrap_or(serde_json::to_value(&("?")).unwrap())
                                    ));
                                    None
                                },
                            ));
                            match __h_res_5 {
                                Ok(__hr) => {
                                    __try_ret_3 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_4 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_4 = Some(__payload);
                        }
                    } else {
                        __try_pend_4 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_4 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_3 {
                return;
            }
        }
    }
    pub async fn record_event(&mut self, guild: &Value, event: String) {
        if !("joined".to_string(), "removed".to_string()).contains(&event) {
            return;
        }
        {
            __xlate_install_exc_hook();
            let mut __try_ret_7: Option<()> = None;
            let mut __try_pend_8: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_6 = __xlate_catch_future((async || -> Option<()> {
                let mut at = _now_iso();
                let mut guild_id = format!("{}", (guild.id as i64));
                let mut value = _guild_value(guild);
                let mut key = format!("{}:{}:{}", at, guild_id, event);
                (self.history_kv.set(
                    key,
                    &(serde_json::Value::Object(
                        vec![
                            (
                                ("guild_id").to_string(),
                                serde_json::to_value(&(guild_id)).unwrap(),
                            ),
                            (
                                ("name").to_string(),
                                ((value)
                                    .get("name")
                                    .unwrap_or_else(|| {
                                        __xlate_raise("KeyError", format!("'{}'", "name"))
                                    })
                                    .clone())
                                .clone(),
                            ),
                            (
                                ("member_count").to_string(),
                                ((value)
                                    .get("member_count")
                                    .unwrap_or_else(|| {
                                        __xlate_raise("KeyError", format!("'{}'", "member_count"))
                                    })
                                    .clone())
                                .clone(),
                            ),
                            (
                                ("event").to_string(),
                                serde_json::to_value(&(event)).unwrap(),
                            ),
                            (("at").to_string(), serde_json::to_value(&(at)).unwrap()),
                        ]
                        .into_iter()
                        .collect(),
                    )),
                    false,
                ))
                .await;
                None
            })())
            .await;
            match __try_res_6 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_7 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_9 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<()> {
                                    __data_logger().exception(&format!(
                                        "導入履歴への記録に失敗しました: guild={} event={}",
                                        guild
                                            .get("id")
                                            .cloned()
                                            .unwrap_or(serde_json::to_value(&("?")).unwrap()),
                                        event
                                    ));
                                    None
                                },
                            ));
                            match __h_res_9 {
                                Ok(__hr) => {
                                    __try_ret_7 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_8 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_8 = Some(__payload);
                        }
                    } else {
                        __try_pend_8 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_8 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_7 {
                return;
            }
        }
    }
    pub async fn load_history(&mut self) -> Vec<Value> {
        let mut rows: Value = serde_json::Value::Null;
        {
            __xlate_install_exc_hook();
            let mut __try_ret_11: Option<Vec<Value>> = None;
            let mut __try_pend_12: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_10 = __xlate_catch_future((async || -> Option<Vec<Value>> {
                rows = (self.history_kv.load_all()).await;
                None
            })())
            .await;
            match __try_res_10 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_11 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_13 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<Vec<Value>> {
                                    __data_logger().exception(&format!(
                                        "{}",
                                        "導入履歴を読み込めませんでした"
                                    ));
                                    return Some(Vec::<serde_json::Value>::new());
                                    None
                                }),
                            );
                            match __h_res_13 {
                                Ok(__hr) => {
                                    __try_ret_11 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_12 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_12 = Some(__payload);
                        }
                    } else {
                        __try_pend_12 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_12 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_11 {
                return __v;
            }
        }
        rows.as_object()
            .unwrap()
            .values()
            .filter(|value| (value.is_object()))
            .map(|value| value)
            .collect::<Vec<_>>()
    }
    pub async fn remove(&mut self, guild_id: i64) {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_15: Option<()> = None;
            let mut __try_pend_16: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_14 = __xlate_catch_future((async || -> Option<()> {
                (self.kv.delete(format!("{}", (guild_id as i64)), false)).await;
                None
            })())
            .await;
            match __try_res_14 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_15 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_17 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<()> {
                                    __data_logger().exception(&format!(
                                        "サーバー一覧からの削除に失敗しました: guild={}",
                                        guild_id
                                    ));
                                    None
                                }),
                            );
                            match __h_res_17 {
                                Ok(__hr) => {
                                    __try_ret_15 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_16 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_16 = Some(__payload);
                        }
                    } else {
                        __try_pend_16 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_16 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_15 {
                return;
            }
        }
    }
    pub async fn sync_all(&mut self, guilds: &Value) {
        let mut current: Value = serde_json::Value::Null;
        {
            __xlate_install_exc_hook();
            let mut __try_ret_19: Option<()> = None;
            let mut __try_pend_20: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_18 = __xlate_catch_future((async || -> Option<()> {
                current = (self.kv.load_all()).await;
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
                                std::panic::AssertUnwindSafe(|| -> Option<()> {
                                    __data_logger().exception(&format!(
                                        "{}",
                                        "サーバー一覧を読み込めませんでした（登録だけ続けます）"
                                    ));
                                    current =
                                        serde_json::Value::Object(vec![].into_iter().collect());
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
                return;
            }
        }
        let mut seen: HashSet<String> = {
            let __src: HashSet<Value> = (std::collections::HashSet::new());
            __src
                .into_iter()
                .map(|__x| __str_of(&(__x)))
                .collect::<HashSet<String>>()
        };
        for guild in {
            let __v = (guilds);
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
            let mut guild_id = guild
                .get("id")
                .cloned()
                .unwrap_or(serde_json::to_value(&(())).unwrap());
            if !({
                let _ = &guild_id;
                false
            }) || ({
                let _ = &guild_id;
                false
            }) {
                continue;
            }
            {
                seen.insert(format!("{}", guild_id));
            };
            (self.record(&(guild))).await;
        }
        for key in {
            let __v = (current);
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
        .collect::<Vec<_>>()
        {
            if !seen.contains(&key) {
                (self.remove((key as i64))).await;
            }
        }
    }
}

pub fn __global__registry() -> &'static std::sync::Mutex<Option<GuildRegistry>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<GuildRegistry>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn get_registry() -> GuildRegistry {
    if __global__registry().lock().unwrap().clone().is_none() {
        *__global__registry().lock().unwrap() = Some(GuildRegistry::new(None, None));
    }
    (__global__registry().lock().unwrap().clone()).unwrap()
}

pub fn set_registry(registry: Option<GuildRegistry>) {
    *__global__registry().lock().unwrap() = registry;
}

fn main() {}
