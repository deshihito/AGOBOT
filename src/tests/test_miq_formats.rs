//! MIQ の新フォーマット (漫画風/音楽再生風/LINE風/ニュース速報風/X投稿風/RPG風/
//! 設計図風/レトロゲーム風/トレカ風/ネオン風/ダーク風/ポップ風/パステル風/
//! チケット風/ノート風/ペアハート風/ゴールド縦書き風/和風縦書き風/小説風/
//! グラスカード風) のテスト。
//!
//! Discord に接続せず、生成したテスト用アバターで各レンダラが 1200x675 の
//! PNG を返すこと、prefs の format の扱い (既定はランダム)、ランダム解決で
//! LINE/ペアが選ばれないこと、LINE の返信チェーン収集 (最大4件・時系列順・循環防止)、
//! LINE のメディア合成 (写真/スタンプ/カスタム絵文字) を確認する。

use std::collections::HashMap;

use std::collections::HashSet;

use std::path::PathBuf;

use serde_json::Value;

fn __str_of(v: &serde_json::Value) -> String {
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
}
fn __pymod(a: i64, b: i64) -> i64 {
    if b == 0 {
        __xlate_raise("ZeroDivisionError", "integer modulo by zero".to_string());
    }
    let r = a % b;
    if r != 0 && ((r < 0) != (b < 0)) {
        r + b
    } else {
        r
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
fn __xlate_block_on<F: std::future::Future>(f: F) -> F::Output {
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
    unsafe fn clone(_: *const ()) -> RawWaker {
        raw()
    }
    unsafe fn wake(_: *const ()) {}
    unsafe fn wake_by_ref(_: *const ()) {}
    unsafe fn drop(_: *const ()) {}
    fn raw() -> RawWaker {
        static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, wake, wake_by_ref, drop);
        RawWaker::new(std::ptr::null(), &VTABLE)
    }
    let waker = unsafe { Waker::from_raw(raw()) };
    let mut cx = Context::from_waker(&waker);
    let mut f = std::pin::pin!(f);
    loop {
        match f.as_mut().poll(&mut cx) {
            Poll::Ready(v) => return v,
            Poll::Pending => std::thread::yield_now(),
        }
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
fn __xlate_normpath(__p: &str) -> String {
    if __p.is_empty() {
        return ".".to_string();
    }
    let __absolute = __p.starts_with('/');
    let mut __parts: Vec<&str> = Vec::new();
    for __part in __p.split('/') {
        match __part {
            "" | "." => {}
            ".." => {
                if __parts.last().is_some_and(|__x| *__x != "..") {
                    __parts.pop();
                } else if !__absolute {
                    __parts.push("..");
                }
            }
            _ => __parts.push(__part),
        }
    }
    let mut __out = if __absolute {
        format!("/{}", __parts.join("/"))
    } else if __parts.is_empty() {
        ".".to_string()
    } else {
        __parts.join("/")
    };
    if __out.is_empty() {
        __out = "/".to_string();
    }
    __out
}
fn __xlate_abspath(__p: &str) -> String {
    if __p.starts_with('/') {
        return __xlate_normpath(__p);
    }
    let __cwd = std::env::current_dir()
        .map(|__d| __d.to_string_lossy().into_owned())
        .unwrap_or_default();
    __xlate_normpath(&format!("{}/{}", __cwd.trim_end_matches('/'), __p))
}
fn __xlate_expanduser(__p: &str) -> String {
    if __p == "~" || __p.starts_with("~/") {
        if let Ok(__home) = std::env::var("HOME") {
            if !__home.is_empty() {
                return format!("{}{}", __home.trim_end_matches('/'), &__p[1..]);
            }
        }
    }
    __p.to_string()
}
fn __xlate_expandvars(__p: &str) -> String {
    let mut __out = String::new();
    let __bytes: Vec<char> = __p.chars().collect();
    let mut __i = 0usize;
    while __i < __bytes.len() {
        if __bytes[__i] == '$' && __i + 1 < __bytes.len() {
            if __bytes[__i + 1] == '{' {
                if let Some(__end) = __bytes[__i + 2..].iter().position(|__c| *__c == '}') {
                    let __name: String = __bytes[__i + 2..__i + 2 + __end].iter().collect();
                    match std::env::var(&__name) {
                        Ok(__v) => __out.push_str(&__v),
                        Err(_) => {
                            __out.push_str("${");
                            __out.push_str(&__name);
                            __out.push('}');
                        }
                    }
                    __i += 2 + __end + 1;
                    continue;
                }
            } else if __bytes[__i + 1].is_ascii_alphabetic() || __bytes[__i + 1] == '_' {
                let mut __j = __i + 1;
                while __j < __bytes.len()
                    && (__bytes[__j].is_ascii_alphanumeric() || __bytes[__j] == '_')
                {
                    __j += 1;
                }
                let __name: String = __bytes[__i + 1..__j].iter().collect();
                match std::env::var(&__name) {
                    Ok(__v) => __out.push_str(&__v),
                    Err(_) => {
                        __out.push('$');
                        __out.push_str(&__name);
                    }
                }
                __i = __j;
                continue;
            }
        }
        __out.push(__bytes[__i]);
        __i += 1;
    }
    __out
}
fn __xlate_glob_match(__pat: &str, __name: &str) -> bool {
    let __p: Vec<char> = __pat.chars().collect();
    let __n: Vec<char> = __name.chars().collect();
    fn __m(__p: &[char], __n: &[char]) -> bool {
        if __p.is_empty() {
            return __n.is_empty();
        }
        match __p[0] {
            '*' => {
                for __i in 0..=__n.len() {
                    if __m(&__p[1..], &__n[__i..]) {
                        return true;
                    }
                }
                false
            }
            '?' => !__n.is_empty() && __m(&__p[1..], &__n[1..]),
            '[' => {
                if __n.is_empty() {
                    return false;
                }
                let mut __i = 1usize;
                let __neg = __i < __p.len() && (__p[__i] == '!' || __p[__i] == '^');
                if __neg {
                    __i += 1;
                }
                let mut __matched = false;
                let mut __first = true;
                while __i < __p.len() && (__p[__i] != ']' || __first) {
                    __first = false;
                    if __i + 2 < __p.len() && __p[__i + 1] == '-' && __p[__i + 2] != ']' {
                        if __p[__i] <= __n[0] && __n[0] <= __p[__i + 2] {
                            __matched = true;
                        }
                        __i += 3;
                    } else {
                        if __p[__i] == __n[0] {
                            __matched = true;
                        }
                        __i += 1;
                    }
                }
                if __i >= __p.len() {
                    return __n[0] == '[' && __m(&__p[1..], &__n[1..]);
                }
                (__matched != __neg) && __m(&__p[__i + 1..], &__n[1..])
            }
            __c => !__n.is_empty() && __n[0] == __c && __m(&__p[1..], &__n[1..]),
        }
    }
    __m(&__p, &__n)
}
fn __xlate_glob(
    __base: &std::path::Path,
    __pat: &str,
    __recursive: bool,
) -> Vec<std::path::PathBuf> {
    fn __walk(__dir: &std::path::Path, __parts: &[&str], __out: &mut Vec<std::path::PathBuf>) {
        if __parts.is_empty() {
            return;
        }
        let __head = __parts[0];
        if __head == "**" {
            __walk(__dir, &__parts[1..], __out);
            if let Ok(__rd) = std::fs::read_dir(__dir) {
                for __e in __rd.flatten() {
                    if __e.path().is_dir() {
                        __walk(&__e.path(), __parts, __out);
                    }
                }
            }
            return;
        }
        if let Ok(__rd) = std::fs::read_dir(__dir) {
            for __e in __rd.flatten() {
                let __name = __e.file_name().to_string_lossy().into_owned();
                if __xlate_glob_match(__head, &__name) {
                    if __parts.len() == 1 {
                        __out.push(__e.path());
                    } else if __e.path().is_dir() {
                        __walk(&__e.path(), &__parts[1..], __out);
                    }
                }
            }
        }
    }
    let mut __out = Vec::new();
    if __recursive {
        let mut __parts: Vec<&str> = vec!["**"];
        __parts.extend(__pat.split('/'));
        __walk(__base, &__parts, &mut __out);
    } else {
        let __parts: Vec<&str> = __pat.split('/').collect();
        __walk(__base, &__parts, &mut __out);
    }
    __out
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
enum __XlatePyVal {
    Null,
    Bool(bool),
    Int(i128),
    Float(f64),
    Str(String),
    Bytes(Vec<u8>),
    List(Vec<__XlatePyVal>),
    Tuple(Vec<__XlatePyVal>),
    Set(Vec<__XlatePyVal>),
    Dict(Vec<(__XlatePyVal, __XlatePyVal)>),
    Path(String),
    Repr(String, String),
}
#[allow(dead_code)]
enum __XlateCleanup {
    Named(String),
    Closure(Box<dyn FnMut()>),
}
#[allow(dead_code)]
struct __XlateTestCase {
    cleanups: Vec<__XlateCleanup>,
    sub_failures: Vec<(String, String, String)>,
    long_message: bool,
    max_diff: Option<i64>,
    test_id: String,
}
impl __XlateTestCase {
    fn new() -> Self {
        Self {
            cleanups: Vec::new(),
            sub_failures: Vec::new(),
            long_message: true,
            max_diff: None,
            test_id: String::new(),
        }
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateRaisedExc {
    kind: String,
    msg: String,
}
impl std::fmt::Display for __XlateRaisedExc {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.msg)
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateExcContext {
    exception: __XlateRaisedExc,
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateLogRecord {
    levelno: i64,
    levelname: String,
    name: String,
    msg: String,
}
impl __XlateLogRecord {
    fn get_message(&self) -> String {
        self.msg.clone()
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateLogsContext {
    output: Vec<String>,
    records: Vec<__XlateLogRecord>,
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateWarning {
    message: String,
    category: String,
}
impl std::fmt::Display for __XlateWarning {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateWarnContext {
    warning: __XlateWarning,
    filename: String,
    lineno: i64,
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateTestSummary {
    success: bool,
    tests_run: i64,
    failures: i64,
    errors: i64,
    skipped: i64,
}
impl __XlateTestSummary {
    fn was_successful(&self) -> bool {
        self.success
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateTestProgram {
    result: __XlateTestSummary,
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateTestOpts {
    verbosity: i64,
    failfast: bool,
    buffer: bool,
    names: Vec<String>,
    patterns: Vec<String>,
}
fn __xlate_py_float_repr(__v: f64) -> String {
    if __v.is_nan() {
        return "nan".to_string();
    }
    if __v.is_infinite() {
        return if __v < 0.0 {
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
    let __a = __v.abs();
    if __a >= 1e16 || __a < 1e-4 {
        let __s = format!("{:e}", __v);
        if let Some((__m, __e)) = __s.split_once('e') {
            let __exp: i64 = __e.parse().unwrap_or(0);
            let __mant = if __m.contains('.') {
                __m.to_string()
            } else {
                format!("{}.0", __m)
            };
            return format!(
                "{}e{}{:02}",
                __mant,
                if __exp < 0 { "-" } else { "+" },
                __exp.abs()
            );
        }
        return __s;
    }
    let __s = format!("{}", __v);
    if __s.contains('.') || __s.contains('e') {
        __s
    } else {
        format!("{}.0", __s)
    }
}
fn __xlate_py_str_repr(__s: &str) -> String {
    let __quote = if __s.contains('\'') && !__s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut __out = String::new();
    __out.push(__quote);
    for __c in __s.chars() {
        match __c {
            '\\' => __out.push_str("\\\\"),
            '\n' => __out.push_str("\\n"),
            '\r' => __out.push_str("\\r"),
            '\t' => __out.push_str("\\t"),
            __c if __c == __quote => {
                __out.push('\\');
                __out.push(__c);
            }
            __c if (__c as u32) < 0x20 || (__c as u32) == 0x7f => {
                __out.push_str(&format!("\\x{:02x}", __c as u32));
            }
            __c => __out.push(__c),
        }
    }
    __out.push(__quote);
    __out
}
fn __xlate_py_bytes_repr(__b: &[u8]) -> String {
    let mut __out = String::from("b'");
    for &__byte in __b {
        match __byte {
            b'\\' => __out.push_str("\\\\"),
            b'\'' => __out.push_str("\\'"),
            b'\n' => __out.push_str("\\n"),
            b'\r' => __out.push_str("\\r"),
            b'\t' => __out.push_str("\\t"),
            0x20..=0x7e => __out.push(__byte as char),
            _ => __out.push_str(&format!("\\x{:02x}", __byte)),
        }
    }
    __out.push('\'');
    __out
}
fn __xlate_py_repr(__v: &__XlatePyVal) -> String {
    match __v {
        __XlatePyVal::Null => "None".to_string(),
        __XlatePyVal::Bool(__b) => {
            if *__b {
                "True".to_string()
            } else {
                "False".to_string()
            }
        }
        __XlatePyVal::Int(__n) => format!("{}", __n),
        __XlatePyVal::Float(__f) => __xlate_py_float_repr(*__f),
        __XlatePyVal::Str(__s) => __xlate_py_str_repr(__s),
        __XlatePyVal::Bytes(__b) => __xlate_py_bytes_repr(__b),
        __XlatePyVal::List(__xs) => format!(
            "[{}]",
            __xs.iter()
                .map(__xlate_py_repr)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        __XlatePyVal::Tuple(__xs) => {
            if __xs.len() == 1 {
                format!("({},)", __xlate_py_repr(&__xs[0]))
            } else {
                format!(
                    "({})",
                    __xs.iter()
                        .map(__xlate_py_repr)
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }
        }
        __XlatePyVal::Set(__xs) => {
            if __xs.is_empty() {
                "set()".to_string()
            } else {
                format!(
                    "{{{}}}",
                    __xs.iter()
                        .map(__xlate_py_repr)
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }
        }
        __XlatePyVal::Dict(__pairs) => format!(
            "{{{}}}",
            __pairs
                .iter()
                .map(|(__k, __val)| format!("{}: {}", __xlate_py_repr(__k), __xlate_py_repr(__val)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        __XlatePyVal::Path(__p) => format!("PosixPath({})", __xlate_py_str_repr(__p)),
        __XlatePyVal::Repr(__r, _) => __r.clone(),
    }
}
fn __xlate_py_str(__v: &__XlatePyVal) -> String {
    match __v {
        __XlatePyVal::Str(__s) => __s.clone(),
        __XlatePyVal::Path(__p) => __p.clone(),
        _ => __xlate_py_repr(__v),
    }
}
fn __xlate_py_type_name(__v: &__XlatePyVal) -> String {
    match __v {
        __XlatePyVal::Null => "NoneType".to_string(),
        __XlatePyVal::Bool(_) => "bool".to_string(),
        __XlatePyVal::Int(_) => "int".to_string(),
        __XlatePyVal::Float(_) => "float".to_string(),
        __XlatePyVal::Str(_) => "str".to_string(),
        __XlatePyVal::Bytes(_) => "bytes".to_string(),
        __XlatePyVal::List(_) => "list".to_string(),
        __XlatePyVal::Tuple(_) => "tuple".to_string(),
        __XlatePyVal::Set(_) => "set".to_string(),
        __XlatePyVal::Dict(_) => "dict".to_string(),
        __XlatePyVal::Path(_) => "PosixPath".to_string(),
        __XlatePyVal::Repr(_, __t) => __t.clone(),
    }
}
fn __xlate_py_num(__v: &__XlatePyVal) -> Option<f64> {
    match __v {
        __XlatePyVal::Bool(__b) => Some(if *__b { 1.0 } else { 0.0 }),
        __XlatePyVal::Int(__n) => Some(*__n as f64),
        __XlatePyVal::Float(__f) => Some(*__f),
        _ => None,
    }
}
fn __xlate_py_path_norm(__p: &str) -> String {
    let __abs = __p.starts_with('/');
    let mut __parts: Vec<&str> = Vec::new();
    for __part in __p.split('/') {
        match __part {
            "" | "." => {}
            ".." => {
                if __parts.last().is_some_and(|__l| *__l != "..") {
                    __parts.pop();
                } else if !__abs {
                    __parts.push("..");
                }
            }
            __part => __parts.push(__part),
        }
    }
    let __joined = __parts.join("/");
    if __abs {
        format!("/{}", __joined)
    } else if __joined.is_empty() {
        ".".to_string()
    } else {
        __joined
    }
}
fn __xlate_py_eq(__a: &__XlatePyVal, __b: &__XlatePyVal) -> bool {
    use __XlatePyVal::*;
    match (__a, __b) {
        (Null, Null) => true,
        (Bool(__x), Bool(__y)) => __x == __y,
        (Int(__x), Int(__y)) => __x == __y,
        (Str(__x), Str(__y)) => __x == __y,
        (Bytes(__x), Bytes(__y)) => __x == __y,
        (List(__x), List(__y)) | (Tuple(__x), Tuple(__y)) => {
            __x.len() == __y.len()
                && __x
                    .iter()
                    .zip(__y.iter())
                    .all(|(__u, __w)| __xlate_py_eq(__u, __w))
        }
        (Set(__x), Set(__y)) => {
            __x.len() == __y.len()
                && __x
                    .iter()
                    .all(|__u| __y.iter().any(|__w| __xlate_py_eq(__u, __w)))
        }
        (Dict(__x), Dict(__y)) => {
            __x.len() == __y.len()
                && __x.iter().all(|(__k, __v)| {
                    __y.iter()
                        .any(|(__k2, __v2)| __xlate_py_eq(__k, __k2) && __xlate_py_eq(__v, __v2))
                })
        }
        (Path(__x), Path(__y)) => __xlate_py_path_norm(__x) == __xlate_py_path_norm(__y),
        (Repr(__x, _), Repr(__y, _)) => __x == __y,
        _ => match (__xlate_py_num(__a), __xlate_py_num(__b)) {
            (Some(__x), Some(__y)) => __x == __y,
            _ => false,
        },
    }
}
fn __xlate_py_truthy(__v: &__XlatePyVal) -> bool {
    match __v {
        __XlatePyVal::Null => false,
        __XlatePyVal::Bool(__b) => *__b,
        __XlatePyVal::Int(__n) => *__n != 0,
        __XlatePyVal::Float(__f) => *__f != 0.0,
        __XlatePyVal::Str(__s) => !__s.is_empty(),
        __XlatePyVal::Bytes(__b) => !__b.is_empty(),
        __XlatePyVal::List(__xs) | __XlatePyVal::Tuple(__xs) | __XlatePyVal::Set(__xs) => {
            !__xs.is_empty()
        }
        __XlatePyVal::Dict(__pairs) => !__pairs.is_empty(),
        __XlatePyVal::Path(_) | __XlatePyVal::Repr(_, _) => true,
    }
}
fn __xlate_py_cmp(__a: &__XlatePyVal, __b: &__XlatePyVal) -> Option<std::cmp::Ordering> {
    use __XlatePyVal::*;
    match (__a, __b) {
        (Str(__x), Str(__y)) => Some(__x.cmp(__y)),
        (Bytes(__x), Bytes(__y)) => Some(__x.cmp(__y)),
        (List(__x), List(__y)) | (Tuple(__x), Tuple(__y)) => {
            for (__u, __w) in __x.iter().zip(__y.iter()) {
                if !__xlate_py_eq(__u, __w) {
                    return __xlate_py_cmp(__u, __w);
                }
            }
            Some(__x.len().cmp(&__y.len()))
        }
        _ => {
            let __x = __xlate_py_num(__a)?;
            let __y = __xlate_py_num(__b)?;
            __x.partial_cmp(&__y)
        }
    }
}
fn __xlate_py_from_json(__v: &serde_json::Value) -> __XlatePyVal {
    match __v {
        serde_json::Value::Null => __XlatePyVal::Null,
        serde_json::Value::Bool(__b) => __XlatePyVal::Bool(*__b),
        serde_json::Value::Number(__n) => {
            if let Some(__i) = __n.as_i64() {
                __XlatePyVal::Int(__i as i128)
            } else if let Some(__u) = __n.as_u64() {
                __XlatePyVal::Int(__u as i128)
            } else {
                __XlatePyVal::Float(__n.as_f64().unwrap_or(0.0))
            }
        }
        serde_json::Value::String(__s) => __XlatePyVal::Str(__s.clone()),
        serde_json::Value::Array(__xs) => {
            __XlatePyVal::List(__xs.iter().map(__xlate_py_from_json).collect())
        }
        serde_json::Value::Object(__map) => __XlatePyVal::Dict(
            __map
                .iter()
                .map(|(__k, __val)| (__XlatePyVal::Str(__k.clone()), __xlate_py_from_json(__val)))
                .collect(),
        ),
    }
}
fn __xlate_assert_fail(__long: bool, __standard: String, __msg: Option<String>) -> ! {
    let __text = match __msg {
        Some(__m) => {
            if __long && !__standard.is_empty() {
                format!("{} : {}", __standard, __m)
            } else {
                __m
            }
        }
        None => __standard,
    };
    __xlate_raise("AssertionError", __text)
}
fn __xlate_diff_caret(__a: &str, __b: &str) -> String {
    // difflib-style caret line under the first differing position,
    // as CPython's assertSequenceEqual/assertDictEqual emit it.
    let __ac: Vec<char> = __a.chars().collect();
    let __bc: Vec<char> = __b.chars().collect();
    let mut __i = 0;
    while __i < __ac.len() && __i < __bc.len() && __ac[__i] == __bc[__i] {
        __i += 1;
    }
    format!("? {}^", " ".repeat(__i))
}
fn __xlate_eq_standard_msg(__a: &__XlatePyVal, __b: &__XlatePyVal) -> String {
    use __XlatePyVal::*;
    let __ra = __xlate_py_repr(__a);
    let __rb = __xlate_py_repr(__b);
    match (__a, __b) {
        (Str(__x), Str(__y)) => {
            if __x.contains('\n') || __y.contains('\n') {
                let __xl: Vec<&str> = __x.split('\n').collect();
                let __yl: Vec<&str> = __y.split('\n').collect();
                // LCS line diff in ndiff notation (partial: difflib
                // may choose a different alignment on repeats).
                let __n = __xl.len();
                let __m = __yl.len();
                let mut __dp = vec![vec![0usize; __m + 1]; __n + 1];
                for __i in (0..__n).rev() {
                    for __j in (0..__m).rev() {
                        __dp[__i][__j] = if __xl[__i] == __yl[__j] {
                            __dp[__i + 1][__j + 1] + 1
                        } else {
                            __dp[__i + 1][__j].max(__dp[__i][__j + 1])
                        };
                    }
                }
                let mut __out = format!("{} != {}\n", __ra, __rb);
                let (mut __i, mut __j) = (0, 0);
                while __i < __n && __j < __m {
                    if __xl[__i] == __yl[__j] {
                        __out.push_str(&format!("  {}\n", __xl[__i]));
                        __i += 1;
                        __j += 1;
                    } else if __dp[__i + 1][__j] >= __dp[__i][__j + 1] {
                        __out.push_str(&format!("- {}\n", __xl[__i]));
                        __i += 1;
                    } else {
                        __out.push_str(&format!("+ {}\n", __yl[__j]));
                        __j += 1;
                    }
                }
                while __i < __n {
                    __out.push_str(&format!("- {}\n", __xl[__i]));
                    __i += 1;
                }
                while __j < __m {
                    __out.push_str(&format!("+ {}\n", __yl[__j]));
                    __j += 1;
                }
                __out
            } else {
                format!("{} != {}\n- {}\n+ {}\n", __ra, __rb, __x, __y)
            }
        }
        (List(__x), List(__y)) | (Tuple(__x), Tuple(__y)) => {
            let __kind = if matches!(__a, List(_)) {
                "Lists"
            } else {
                "Tuples"
            };
            let __singular = if matches!(__a, List(_)) {
                "list"
            } else {
                "tuple"
            };
            let mut __out = format!("{} differ: {} != {}\n", __kind, __ra, __rb);
            let __min = __x.len().min(__y.len());
            let mut __first: Option<usize> = None;
            for __i in 0..__min {
                if !__xlate_py_eq(&__x[__i], &__y[__i]) {
                    __first = Some(__i);
                    break;
                }
            }
            if let Some(__i) = __first {
                __out.push_str(&format!(
                    "\nFirst differing element {}:\n{}\n{}\n",
                    __i,
                    __xlate_py_repr(&__x[__i]),
                    __xlate_py_repr(&__y[__i])
                ));
            }
            if __x.len() > __y.len() {
                __out.push_str(&format!(
                    "\nFirst {} contains {} additional elements.\nFirst extra element {}:\n{}\n",
                    __singular,
                    __x.len() - __y.len(),
                    __y.len(),
                    __xlate_py_repr(&__x[__y.len()])
                ));
            } else if __y.len() > __x.len() {
                __out.push_str(&format!(
                    "\nSecond {} contains {} additional elements.\nFirst extra element {}:\n{}\n",
                    __singular,
                    __y.len() - __x.len(),
                    __x.len(),
                    __xlate_py_repr(&__y[__x.len()])
                ));
            }
            __out.push_str(&format!("\n- {}\n", __ra));
            if __first.is_some() {
                __out.push_str(&format!("{}\n", __xlate_diff_caret(&__ra, &__rb)));
            }
            __out.push_str(&format!("\n+ {}", __rb));
            if __first.is_some() {
                __out.push_str(&format!("\n{}\n", __xlate_diff_caret(&__rb, &__ra)));
            }
            __out
        }
        (Dict(_), Dict(_)) => {
            let mut __out = format!("{} != {}\n- {}\n", __ra, __rb, __ra);
            // CPython adds caret lines only when the reprs share a
            // differing position inside both (same key sets roughly);
            // approximate by length equality of the shared prefix.
            let __caret = __ra.len() == __rb.len();
            if __caret {
                __out.push_str(&format!("{}\n", __xlate_diff_caret(&__ra, &__rb)));
            }
            __out.push_str(&format!("\n+ {}", __rb));
            if __caret {
                __out.push_str(&format!("\n{}\n", __xlate_diff_caret(&__rb, &__ra)));
            }
            __out
        }
        (Set(__x), Set(__y)) => {
            let __only_a: Vec<String> = __x
                .iter()
                .filter(|__u| !__y.iter().any(|__w| __xlate_py_eq(__u, __w)))
                .map(__xlate_py_repr)
                .collect();
            let __only_b: Vec<String> = __y
                .iter()
                .filter(|__u| !__x.iter().any(|__w| __xlate_py_eq(__u, __w)))
                .map(__xlate_py_repr)
                .collect();
            let mut __parts = Vec::new();
            if !__only_a.is_empty() {
                __parts.push(format!(
                    "Items in the first set but not the second:\n{}",
                    __only_a.join("\n")
                ));
            }
            if !__only_b.is_empty() {
                __parts.push(format!(
                    "Items in the second set but not the first:\n{}",
                    __only_b.join("\n")
                ));
            }
            __parts.join("\n")
        }
        _ => format!("{} != {}", __ra, __rb),
    }
}
fn __xlate_assert_eq(__a: __XlatePyVal, __b: __XlatePyVal, __long: bool, __msg: Option<String>) {
    if !__xlate_py_eq(&__a, &__b) {
        let __standard = __xlate_eq_standard_msg(&__a, &__b);
        __xlate_assert_fail(__long, __standard, __msg);
    }
}
fn __xlate_assert_ne(__a: __XlatePyVal, __b: __XlatePyVal, __long: bool, __msg: Option<String>) {
    if __xlate_py_eq(&__a, &__b) {
        __xlate_assert_fail(
            __long,
            format!("{} == {}", __xlate_py_repr(&__a), __xlate_py_repr(&__b)),
            __msg,
        );
    }
}
fn __xlate_assert_true(__v: __XlatePyVal, __long: bool, __msg: Option<String>) {
    if !__xlate_py_truthy(&__v) {
        __xlate_assert_fail(
            __long,
            format!("{} is not true", __xlate_py_repr(&__v)),
            __msg,
        );
    }
}
fn __xlate_assert_false(__v: __XlatePyVal, __long: bool, __msg: Option<String>) {
    if __xlate_py_truthy(&__v) {
        __xlate_assert_fail(
            __long,
            format!("{} is not false", __xlate_py_repr(&__v)),
            __msg,
        );
    }
}
fn __xlate_py_contains(__container: &__XlatePyVal, __member: &__XlatePyVal) -> bool {
    use __XlatePyVal::*;
    match __container {
        Str(__s) => match __member {
            Str(__m) => __s.contains(__m.as_str()),
            _ => __xlate_raise(
                "TypeError",
                format!(
                    "'in <string>' requires string as left operand, not {}",
                    __xlate_py_type_name(__member)
                ),
            ),
        },
        Bytes(__b) => match __member {
            Bytes(__m) => {
                if __m.is_empty() {
                    true
                } else {
                    __b.windows(__m.len()).any(|__w| __w == __m.as_slice())
                }
            }
            Int(__n) => __n >= &0 && __n <= &255 && __b.contains(&(*__n as u8)),
            _ => __xlate_raise(
                "TypeError",
                format!(
                    "a bytes-like object is required, not '{}'",
                    __xlate_py_type_name(__member)
                ),
            ),
        },
        List(__xs) | Tuple(__xs) | Set(__xs) => __xs.iter().any(|__x| __xlate_py_eq(__x, __member)),
        Dict(__pairs) => __pairs.iter().any(|(__k, _)| __xlate_py_eq(__k, __member)),
        _ => __xlate_raise(
            "TypeError",
            format!(
                "argument of type '{}' is not iterable",
                __xlate_py_type_name(__container)
            ),
        ),
    }
}
fn __xlate_assert_in(
    __member: __XlatePyVal,
    __container: __XlatePyVal,
    __long: bool,
    __msg: Option<String>,
) {
    if !__xlate_py_contains(&__container, &__member) {
        __xlate_assert_fail(
            __long,
            format!(
                "{} not found in {}",
                __xlate_py_repr(&__member),
                __xlate_py_repr(&__container)
            ),
            __msg,
        );
    }
}
fn __xlate_assert_not_in(
    __member: __XlatePyVal,
    __container: __XlatePyVal,
    __long: bool,
    __msg: Option<String>,
) {
    if __xlate_py_contains(&__container, &__member) {
        __xlate_assert_fail(
            __long,
            format!(
                "{} unexpectedly found in {}",
                __xlate_py_repr(&__member),
                __xlate_py_repr(&__container)
            ),
            __msg,
        );
    }
}
fn __xlate_assert_cmp(
    __a: __XlatePyVal,
    __b: __XlatePyVal,
    __op: &str,
    __long: bool,
    __msg: Option<String>,
) {
    let __ord = match __xlate_py_cmp(&__a, &__b) {
        Some(__o) => __o,
        None => {
            let __sym = match __op {
                "greater" => ">",
                "greater_equal" => ">=",
                "less" => "<",
                _ => "<=",
            };
            __xlate_raise(
                "TypeError",
                format!(
                    "'{}' not supported between instances of '{}' and '{}'",
                    __sym,
                    __xlate_py_type_name(&__a),
                    __xlate_py_type_name(&__b)
                ),
            );
        }
    };
    use std::cmp::Ordering::*;
    let (__ok, __phrase) = match __op {
        "greater" => (__ord == Greater, "not greater than"),
        "greater_equal" => (__ord != Less, "not greater than or equal to"),
        "less" => (__ord == Less, "not less than"),
        _ => (__ord != Greater, "not less than or equal to"),
    };
    if !__ok {
        __xlate_assert_fail(
            __long,
            format!(
                "{} {} {}",
                __xlate_py_repr(&__a),
                __phrase,
                __xlate_py_repr(&__b)
            ),
            __msg,
        );
    }
}
fn __xlate_assert_is_instance(
    __v: __XlatePyVal,
    __types: &[&str],
    __negate: bool,
    __long: bool,
    __msg: Option<String>,
) {
    let __actual = __xlate_py_type_name(&__v);
    let __matches = |__expected: &str| -> bool {
        if __expected == "object" {
            return true;
        }
        if __expected == __actual {
            return true;
        }
        match (__actual.as_str(), __expected) {
            ("bool", "int") => true,
            ("PosixPath", "Path" | "PurePath" | "PurePosixPath") => true,
            _ => false,
        }
    };
    let __is = __types.iter().any(|__t| __matches(__t));
    let __class_repr = if __types.len() == 1 {
        format!("<class '{}'>", __types[0])
    } else {
        format!(
            "({})",
            __types
                .iter()
                .map(|__t| format!("<class '{}'>", __t))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    if __is == __negate {
        let __standard = if __negate {
            format!(
                "{} is an instance of {}",
                __xlate_py_repr(&__v),
                __class_repr
            )
        } else {
            format!(
                "{} is not an instance of {}",
                __xlate_py_repr(&__v),
                __class_repr
            )
        };
        __xlate_assert_fail(__long, __standard, __msg);
    }
}
fn __xlate_assert_almost_eq(
    __a: __XlatePyVal,
    __b: __XlatePyVal,
    __places: Option<i64>,
    __delta: Option<f64>,
    __negate: bool,
    __long: bool,
    __msg: Option<String>,
) {
    let (__x, __y) = match (__xlate_py_num(&__a), __xlate_py_num(&__b)) {
        (Some(__x), Some(__y)) => (__x, __y),
        _ => __xlate_raise(
            "TypeError",
            "assertAlmostEqual requires numeric arguments".to_string(),
        ),
    };
    let __diff = (__x - __y).abs();
    if let Some(__d) = __delta {
        let __ok = if __negate {
            __diff > __d
        } else {
            __diff <= __d
        };
        if !__ok {
            let __standard = if __negate {
                format!(
                    "{} == {} within {} delta ({} difference)",
                    __xlate_py_repr(&__a),
                    __xlate_py_repr(&__b),
                    __xlate_py_float_repr(__d),
                    __xlate_py_float_repr(__diff)
                )
            } else {
                format!(
                    "{} != {} within {} delta ({} difference)",
                    __xlate_py_repr(&__a),
                    __xlate_py_repr(&__b),
                    __xlate_py_float_repr(__d),
                    __xlate_py_float_repr(__diff)
                )
            };
            __xlate_assert_fail(__long, __standard, __msg);
        }
        return;
    }
    let __places = __places.unwrap_or(7);
    let __factor = 10f64.powi(__places as i32);
    let __rounded = (__diff * __factor).round() / __factor;
    let __ok = if __negate {
        __rounded != 0.0
    } else {
        __rounded == 0.0
    };
    if !__ok {
        let __standard = if __negate {
            format!(
                "{} == {} within {} places",
                __xlate_py_repr(&__a),
                __xlate_py_repr(&__b),
                __places
            )
        } else {
            format!(
                "{} != {} within {} places ({} difference)",
                __xlate_py_repr(&__a),
                __xlate_py_repr(&__b),
                __places,
                __xlate_py_float_repr(__diff)
            )
        };
        __xlate_assert_fail(__long, __standard, __msg);
    }
}
fn __xlate_assert_regex(
    __text: String,
    __pattern: String,
    __negate: bool,
    __long: bool,
    __msg: Option<String>,
) {
    let __re = match regex::Regex::new(&__pattern) {
        Ok(__r) => __r,
        Err(__e) => __xlate_raise("error", format!("{}", __e)),
    };
    match __re.find(&__text) {
        Some(__m) => {
            if __negate {
                __xlate_assert_fail(
                    __long,
                    format!(
                        "Regex matched: {} matches {} in {}",
                        __xlate_py_str_repr(&__pattern),
                        __xlate_py_str_repr(__m.as_str()),
                        __xlate_py_str_repr(&__text)
                    ),
                    __msg,
                );
            }
        }
        None => {
            if !__negate {
                __xlate_assert_fail(
                    __long,
                    format!(
                        "Regex didn't match: {} not found in {}",
                        __xlate_py_str_repr(&__pattern),
                        __xlate_py_str_repr(&__text)
                    ),
                    __msg,
                );
            }
        }
    }
}
fn __xlate_exc_payload(__payload: Box<dyn std::any::Any + Send>) -> (String, String) {
    if let Some(__e) = __payload.downcast_ref::<__XlateExc>() {
        let __kind = __e
            .kind
            .split('|')
            .next()
            .unwrap_or("Exception")
            .to_string();
        return (__kind, __e.msg.clone());
    }
    if let Some(__s) = __payload.downcast_ref::<&str>() {
        return ("RuntimeError".to_string(), __s.to_string());
    }
    if let Some(__s) = __payload.downcast_ref::<String>() {
        let __kind = if __s.starts_with("index out of bounds") {
            "IndexError"
        } else if __s.starts_with("attempt to divide by zero") {
            "ZeroDivisionError"
        } else {
            "RuntimeError"
        };
        return (__kind.to_string(), __s.clone());
    }
    ("RuntimeError".to_string(), "unknown panic".to_string())
}
fn __xlate_catch<F: FnOnce()>(__f: F) -> Result<(), (String, String)> {
    __xlate_install_exc_hook();
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(__f)) {
        Ok(()) => Ok(()),
        Err(__payload) => Err(__xlate_exc_payload(__payload)),
    }
}
async fn __xlate_catch_future<F: std::future::Future<Output = ()>>(
    __f: F,
) -> Result<(), (String, String)> {
    __xlate_install_exc_hook();
    let mut __f = std::pin::pin!(__f);
    std::future::poll_fn(|__cx| {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| __f.as_mut().poll(__cx))) {
            Ok(std::task::Poll::Ready(())) => std::task::Poll::Ready(Ok(())),
            Ok(std::task::Poll::Pending) => std::task::Poll::Pending,
            Err(__payload) => std::task::Poll::Ready(Err(__xlate_exc_payload(__payload))),
        }
    })
    .await
}
fn __xlate_skip(__reason: String) -> ! {
    __xlate_raise("__XlateSkipTest", __reason)
}
fn __xlate_is_skip(__kind: &str) -> bool {
    __kind == "__XlateSkipTest" || __kind == "SkipTest"
}
fn __xlate_exc_body(__kind: &str, __msg: &str) -> String {
    // Partial traceback: header and final line match CPython, the
    // frame list is not reproduced.
    if __msg.is_empty() {
        format!("Traceback (most recent call last):\n{}: \n", __kind)
    } else {
        format!(
            "Traceback (most recent call last):\n{}: {}\n",
            __kind, __msg
        )
    }
}
#[allow(dead_code)]
struct __XlateTestResult {
    verbosity: i64,
    failfast: bool,
    tests_run: i64,
    failures: Vec<(String, String)>,
    errors: Vec<(String, String)>,
    skipped: i64,
    expected_failures: i64,
    unexpected: Vec<String>,
    start: std::time::Instant,
}
impl __XlateTestResult {
    fn new(__opts: &__XlateTestOpts) -> Self {
        Self {
            verbosity: __opts.verbosity,
            failfast: __opts.failfast,
            tests_run: 0,
            failures: Vec::new(),
            errors: Vec::new(),
            skipped: 0,
            expected_failures: 0,
            unexpected: Vec::new(),
            start: std::time::Instant::now(),
        }
    }
    fn should_stop(&self) -> bool {
        self.failfast
            && (!self.failures.is_empty() || !self.errors.is_empty() || !self.unexpected.is_empty())
    }
    fn start_test(&self, __display: &str) {
        use std::io::Write;
        if self.verbosity > 1 {
            eprint!("{} ... ", __display);
            let _ = std::io::stderr().flush();
        }
    }
    fn dot(&self, __ch: char) {
        use std::io::Write;
        if self.verbosity == 1 {
            eprint!("{}", __ch);
            let _ = std::io::stderr().flush();
        }
    }
    fn verbose_word(&self, __word: &str) {
        if self.verbosity > 1 {
            eprintln!("{}", __word);
        }
    }
    // outcome: ok | fail | error | skip | xfail | xpass
    fn finish_test(
        &mut self,
        __display: &str,
        __id: &str,
        __outcome: &str,
        __body: &str,
        __skip_reason: &str,
        __sub_failures: &[(String, String, String)],
        __extra: &[(String, String, String)],
    ) {
        self.tests_run += 1;
        let mut __sub_failed = false;
        for (__label, __kind, __msg) in __sub_failures {
            __sub_failed = true;
            let __header = if __label.is_empty() {
                __display.to_string()
            } else {
                format!("{} ({})", __display, __label)
            };
            self.failures
                .push((__header, __xlate_exc_body(__kind, __msg)));
        }
        // CPython: a passing / expected-failure / unexpected-success
        // outcome is suppressed when tearDown or cleanups error;
        // other outcomes are reported alongside the extra outcomes.
        let __suppress_main = (__outcome == "ok" && !__sub_failed && !__extra.is_empty())
            || ((__outcome == "xfail" || __outcome == "xpass")
                && __extra.iter().any(|(__k, _, _)| __k == "error"));
        if !__suppress_main {
            match __outcome {
                "ok" => {
                    if __sub_failed {
                        for _ in __sub_failures {
                            self.dot('F');
                        }
                        if self.verbosity > 1 {
                            eprintln!();
                            for (__label, _, _) in __sub_failures {
                                if __label.is_empty() {
                                    eprintln!("  {} ... FAIL", __display);
                                } else {
                                    eprintln!("  {} ({}) ... FAIL", __display, __label);
                                }
                            }
                        }
                    } else {
                        self.dot('.');
                        self.verbose_word("ok");
                    }
                }
                "fail" => {
                    self.dot('F');
                    self.verbose_word("FAIL");
                    self.failures
                        .push((__display.to_string(), __body.to_string()));
                }
                "error" => {
                    self.dot('E');
                    self.verbose_word("ERROR");
                    self.errors
                        .push((__display.to_string(), __body.to_string()));
                }
                "skip" => {
                    self.dot('s');
                    self.skipped += 1;
                    if self.verbosity > 1 {
                        eprintln!("skipped {}", __xlate_py_str_repr(__skip_reason));
                    }
                }
                "xfail" => {
                    self.dot('x');
                    self.expected_failures += 1;
                    self.verbose_word("expected failure");
                }
                "xpass" => {
                    self.dot('u');
                    self.verbose_word("unexpected success");
                    self.unexpected.push(__display.to_string());
                }
                _ => {}
            }
        }
        for (__i, (__kind, __ebody, __ereason)) in __extra.iter().enumerate() {
            let __word = match __kind.as_str() {
                "error" => {
                    self.dot('E');
                    self.errors.push((__display.to_string(), __ebody.clone()));
                    "ERROR".to_string()
                }
                "skip" => {
                    self.dot('s');
                    self.skipped += 1;
                    format!("skipped {}", __xlate_py_str_repr(__ereason))
                }
                _ => continue,
            };
            if self.verbosity > 1 {
                if __i == 0 && __suppress_main {
                    eprintln!("{}", __word);
                } else {
                    eprintln!("{} ... {}", __display, __word);
                }
            }
        }
        let _ = __id;
    }
    fn class_error(&mut self, __display: &str, __kind: &str, __msg: &str) {
        if __xlate_is_skip(__kind) {
            self.skipped += 1;
            if self.verbosity > 1 {
                eprintln!("{} ... skipped {}", __display, __xlate_py_str_repr(__msg));
            } else {
                self.dot('s');
            }
            return;
        }
        if self.verbosity > 1 {
            eprintln!("{} ... ERROR", __display);
        } else {
            self.dot('E');
        }
        self.errors
            .push((__display.to_string(), __xlate_exc_body(__kind, __msg)));
    }
    fn failed_test(&mut self, __name: &str, __module: &str) {
        self.tests_run += 1;
        let __display = format!("{} (unittest.loader._FailedTest.{})", __name, __name);
        if self.verbosity > 1 {
            eprintln!("{} ... ERROR", __display);
        } else {
            self.dot('E');
        }
        self.errors.push((
            __display,
            format!(
                "AttributeError: module '{}' has no attribute '{}'\n",
                __module, __name
            ),
        ));
    }
    fn summary(&mut self) -> bool {
        let __elapsed = self.start.elapsed().as_secs_f64();
        if self.verbosity >= 1 {
            eprintln!();
        }
        for (__title, __list) in [("ERROR", &self.errors), ("FAIL", &self.failures)] {
            for (__header, __body) in __list.iter() {
                eprintln!("{}", "=".repeat(70));
                eprintln!("{}: {}", __title, __header);
                eprintln!("{}", "-".repeat(70));
                eprint!("{}", __body);
                if !__body.ends_with('\n') {
                    eprintln!();
                }
                eprintln!();
            }
        }
        for __header in &self.unexpected {
            eprintln!("{}", "=".repeat(70));
            eprintln!("UNEXPECTED SUCCESS: {}", __header);
        }
        eprintln!("{}", "-".repeat(70));
        eprintln!(
            "Ran {} test{} in {:.3}s",
            self.tests_run,
            if self.tests_run == 1 { "" } else { "s" },
            __elapsed
        );
        eprintln!();
        let __no_tests = self.tests_run == 0
            && self.skipped == 0
            && self.failures.is_empty()
            && self.errors.is_empty()
            && self.unexpected.is_empty();
        let __success = !__no_tests
            && self.failures.is_empty()
            && self.errors.is_empty()
            && self.unexpected.is_empty();
        let mut __infos: Vec<String> = Vec::new();
        if !self.failures.is_empty() {
            __infos.push(format!("failures={}", self.failures.len()));
        }
        if !self.errors.is_empty() {
            __infos.push(format!("errors={}", self.errors.len()));
        }
        if self.skipped > 0 {
            __infos.push(format!("skipped={}", self.skipped));
        }
        if self.expected_failures > 0 {
            __infos.push(format!("expected failures={}", self.expected_failures));
        }
        if !self.unexpected.is_empty() {
            __infos.push(format!("unexpected successes={}", self.unexpected.len()));
        }
        if __no_tests {
            eprintln!("NO TESTS RAN");
        } else if __success {
            if __infos.is_empty() {
                eprintln!("OK");
            } else {
                eprintln!("OK ({})", __infos.join(", "));
            }
        } else {
            eprintln!("FAILED ({})", __infos.join(", "));
        }
        __success
    }
}
fn __xlate_test_usage(__prog: &str) -> String {
    format!(
        "usage: {0} [-h] [-v] [-q] [--locals] [--durations N] [-f] [-c] [-b]\n                 [-k TESTNAMEPATTERNS]\n                 [tests ...]\n",
        __prog
    )
}
fn __xlate_parse_test_argv(
    __argv: Option<Vec<String>>,
    __verbosity: Option<i64>,
    __failfast: Option<bool>,
    __buffer: Option<bool>,
) -> __XlateTestOpts {
    let __raw: Vec<String> = match __argv {
        Some(__a) => __a,
        None => std::env::args().collect(),
    };
    let __prog_full = __raw
        .first()
        .cloned()
        .unwrap_or_else(|| "unittest".to_string());
    let __prog = __prog_full
        .rsplit('/')
        .next()
        .unwrap_or(&__prog_full)
        .to_string();
    let mut __opts = __XlateTestOpts {
        verbosity: __verbosity.unwrap_or(1),
        failfast: __failfast.unwrap_or(false),
        buffer: __buffer.unwrap_or(false),
        names: Vec::new(),
        patterns: Vec::new(),
    };
    let mut __verbose = false;
    let mut __quiet = false;
    let mut __i = 1;
    let mut __positional_only = false;
    while __i < __raw.len() {
        let __arg = __raw[__i].clone();
        __i += 1;
        if __positional_only || !__arg.starts_with('-') || __arg == "-" {
            __opts.names.push(__arg);
            continue;
        }
        if __arg == "--" {
            __positional_only = true;
            continue;
        }
        if let Some(__long) = __arg.strip_prefix("--") {
            let (__name, __value) = match __long.split_once('=') {
                Some((__n, __v)) => (__n, Some(__v.to_string())),
                None => (__long, None),
            };
            match __name {
                "help" => {
                    print!("{}\npositional arguments:\n  tests                a list of any number of test modules, classes and test\n                       methods.\n\noptions:\n  -h, --help           show this help message and exit\n  -v, --verbose        Verbose output\n  -q, --quiet          Quiet output\n  --locals             Show local variables in tracebacks\n  --durations N        Show the N slowest test cases (N=0 for all)\n  -f, --failfast       Stop on first fail or error\n  -c, --catch          Catch Ctrl-C and display results so far\n  -b, --buffer         Buffer stdout and stderr during tests\n  -k TESTNAMEPATTERNS  Only run tests which match the given substring\n\nExamples:\n  {1}                           - run default set of tests\n  {1} MyTestSuite               - run suite 'MyTestSuite'\n  {1} MyTestCase.testSomething  - run MyTestCase.testSomething\n  {1} MyTestCase                - run all 'test*' test methods\n                                       in MyTestCase\n\n", __xlate_test_usage(&__prog), __prog);
                    std::process::exit(0);
                }
                "verbose" => __verbose = true,
                "quiet" => __quiet = true,
                "failfast" => __opts.failfast = true,
                "catch" => {}
                "buffer" => __opts.buffer = true,
                "locals" => {}
                "durations" => {
                    if __value.is_none() {
                        __i += 1;
                    }
                }
                _ => {
                    eprint!("{}", __xlate_test_usage(&__prog));
                    eprintln!("{}: error: unrecognized arguments: {}", __prog, __arg);
                    std::process::exit(2);
                }
            }
            continue;
        }
        // short options, possibly combined
        let __chars: Vec<char> = __arg[1..].chars().collect();
        let mut __j = 0;
        while __j < __chars.len() {
            match __chars[__j] {
                'h' => {
                    print!("{}\npositional arguments:\n  tests                a list of any number of test modules, classes and test\n                       methods.\n\noptions:\n  -h, --help           show this help message and exit\n  -v, --verbose        Verbose output\n  -q, --quiet          Quiet output\n  --locals             Show local variables in tracebacks\n  --durations N        Show the N slowest test cases (N=0 for all)\n  -f, --failfast       Stop on first fail or error\n  -c, --catch          Catch Ctrl-C and display results so far\n  -b, --buffer         Buffer stdout and stderr during tests\n  -k TESTNAMEPATTERNS  Only run tests which match the given substring\n\nExamples:\n  {1}                           - run default set of tests\n  {1} MyTestSuite               - run suite 'MyTestSuite'\n  {1} MyTestCase.testSomething  - run MyTestCase.testSomething\n  {1} MyTestCase                - run all 'test*' test methods\n                                       in MyTestCase\n\n", __xlate_test_usage(&__prog), __prog);
                    std::process::exit(0);
                }
                'v' => __verbose = true,
                'q' => __quiet = true,
                'f' => __opts.failfast = true,
                'c' => {}
                'b' => __opts.buffer = true,
                'k' => {
                    let __rest: String = __chars[__j + 1..].iter().collect();
                    if !__rest.is_empty() {
                        __opts.patterns.push(__rest);
                    } else if __i < __raw.len() {
                        __opts.patterns.push(__raw[__i].clone());
                        __i += 1;
                    } else {
                        eprint!("{}", __xlate_test_usage(&__prog));
                        eprintln!("{}: error: argument -k: expected one argument", __prog);
                        std::process::exit(2);
                    }
                    break;
                }
                __other => {
                    eprint!("{}", __xlate_test_usage(&__prog));
                    eprintln!("{}: error: unrecognized arguments: -{}", __prog, __other);
                    std::process::exit(2);
                }
            }
            __j += 1;
        }
    }
    if __verbose {
        __opts.verbosity = 2;
    }
    if __quiet {
        __opts.verbosity = 0;
    }
    __opts
}
fn __xlate_fnmatch(__pattern: &str, __text: &str) -> bool {
    // Minimal fnmatch: * and ? wildcards.
    let __p: Vec<char> = __pattern.chars().collect();
    let __t: Vec<char> = __text.chars().collect();
    fn __m(__p: &[char], __t: &[char]) -> bool {
        if __p.is_empty() {
            return __t.is_empty();
        }
        match __p[0] {
            '*' => {
                for __k in 0..=__t.len() {
                    if __m(&__p[1..], &__t[__k..]) {
                        return true;
                    }
                }
                false
            }
            '?' => !__t.is_empty() && __m(&__p[1..], &__t[1..]),
            __c => !__t.is_empty() && __t[0] == __c && __m(&__p[1..], &__t[1..]),
        }
    }
    __m(&__p, &__t)
}
fn __xlate_test_selected(
    __opts: &__XlateTestOpts,
    __module: &str,
    __class: &str,
    __method: &str,
) -> bool {
    let __id = format!("{}.{}.{}", __module, __class, __method);
    if !__opts.patterns.is_empty()
        && !__opts
            .patterns
            .iter()
            .any(|__p| __id.contains(__p.as_str()) || __xlate_fnmatch(__p, &__id))
    {
        return false;
    }
    if __opts.names.is_empty() {
        return true;
    }
    __opts.names.iter().any(|__name| {
        __name == __module
            || __name == __class
            || __name == &format!("{}.{}", __module, __class)
            || __name == &format!("{}.{}", __class, __method)
            || __name == &__id
    })
}
fn __xlate_test_name_known(
    __opts: &__XlateTestOpts,
    __name: &str,
    __module: &str,
    __classes: &[(&str, &[&str])],
) -> bool {
    if __name == __module {
        return true;
    }
    for (__class, __methods) in __classes {
        if __name == *__class || __name == format!("{}.{}", __module, __class) {
            return true;
        }
        for __method in __methods.iter() {
            if __name == format!("{}.{}", __class, __method)
                || __name == format!("{}.{}.{}", __module, __class, __method)
            {
                return true;
            }
        }
    }
    let _ = __opts;
    false
}
thread_local! {
    static __XLATE_WARN_CAPTURES: std::cell::RefCell<Vec<Vec<__XlateWarning>>> = const { std::cell::RefCell::new(Vec::new()) };
}
fn __xlate_warn(__category: &str, __message: String) {
    let __warning = __XlateWarning {
        message: __message,
        category: __category.to_string(),
    };
    let __captured = __XLATE_WARN_CAPTURES.with(|__caps| {
        let mut __caps = __caps.borrow_mut();
        if let Some(__top) = __caps.last_mut() {
            __top.push(__warning.clone());
            true
        } else {
            false
        }
    });
    if !__captured {
        eprintln!("{}: {}", __warning.category, __warning.message);
    }
}
fn __xlate_warn_capture_begin() {
    __XLATE_WARN_CAPTURES.with(|__caps| __caps.borrow_mut().push(Vec::new()));
}
fn __xlate_warn_capture_end() -> Vec<__XlateWarning> {
    __XLATE_WARN_CAPTURES.with(|__caps| __caps.borrow_mut().pop().unwrap_or_default())
}
fn __xlate_warning_matches(__actual: &str, __expected: &str) -> bool {
    __actual == __expected || __expected == "Warning" || __expected == "Exception"
}
fn __xlate_check_raises(
    __res: Result<(), (String, String)>,
    __match: &str,
    __display: &str,
    __regex: Option<String>,
    __long: bool,
    __msg: Option<String>,
) -> __XlateExcContext {
    match __res {
        Ok(()) => {
            __xlate_assert_fail(__long, format!("{} not raised", __display), __msg);
        }
        Err((__kind, __text)) => {
            let __exc = __XlateExc {
                kind: __kind.clone(),
                msg: __text.clone(),
            };
            if !__xlate_exc_matches(&__exc, __match) {
                __xlate_raise(&__kind, __text);
            }
            if let Some(__pattern) = __regex {
                let __re = match regex::Regex::new(&__pattern) {
                    Ok(__r) => __r,
                    Err(__e) => __xlate_raise("error", format!("{}", __e)),
                };
                if !__re.is_match(&__text) {
                    __xlate_assert_fail(
                        __long,
                        format!("{:?} does not match {:?}", __pattern, __text),
                        __msg,
                    );
                }
            }
            __XlateExcContext {
                exception: __XlateRaisedExc {
                    kind: __kind,
                    msg: __text,
                },
            }
        }
    }
}
fn __xlate_check_logs(
    __res: Result<(), (String, String)>,
    __records: Vec<(i64, String, String)>,
    __target_name: String,
    __level: i64,
    __no_logs: bool,
    __long: bool,
) -> __XlateLogsContext {
    if let Err((__kind, __msg)) = __res {
        __xlate_raise(&__kind, __msg);
    }
    let __output: Vec<String> = __records
        .iter()
        .map(|(__lvl, __name, __msg)| {
            format!("{}:{}:{}", __xlate_log_level_name(*__lvl), __name, __msg)
        })
        .collect();
    if __no_logs {
        if !__records.is_empty() {
            __xlate_assert_fail(
                __long,
                format!(
                    "Unexpected logs found: [{}]",
                    __output
                        .iter()
                        .map(|__s| __xlate_py_str_repr(__s))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                None,
            );
        }
    } else if __records.is_empty() {
        __xlate_assert_fail(
            __long,
            format!(
                "no logs of level {} or higher triggered on {}",
                __xlate_log_level_name(__level),
                __target_name
            ),
            None,
        );
    }
    __XlateLogsContext {
        output: __output,
        records: __records
            .into_iter()
            .map(|(__lvl, __name, __msg)| __XlateLogRecord {
                levelno: __lvl,
                levelname: __xlate_log_level_name(__lvl),
                name: __name,
                msg: __msg,
            })
            .collect(),
    }
}
fn __xlate_check_warns(
    __res: Result<(), (String, String)>,
    __warnings: Vec<__XlateWarning>,
    __expected: &str,
    __regex: Option<String>,
    __long: bool,
    __msg: Option<String>,
) -> __XlateWarnContext {
    if let Err((__kind, __text)) = __res {
        __xlate_raise(&__kind, __text);
    }
    let __found = __warnings
        .iter()
        .find(|__w| __xlate_warning_matches(&__w.category, __expected));
    match __found {
        None => {
            __xlate_assert_fail(__long, format!("{} not triggered", __expected), __msg);
        }
        Some(__w) => {
            if let Some(__pattern) = __regex {
                let __re = match regex::Regex::new(&__pattern) {
                    Ok(__r) => __r,
                    Err(__e) => __xlate_raise("error", format!("{}", __e)),
                };
                if !__re.is_match(&__w.message) {
                    __xlate_assert_fail(
                        __long,
                        format!("{:?} does not match {:?}", __pattern, __w.message),
                        __msg,
                    );
                }
            }
            __XlateWarnContext {
                warning: __w.clone(),
                filename: String::new(),
                lineno: 0,
            }
        }
    }
}

fn __xlate_assert_count_eq(
    __a: __XlatePyVal,
    __b: __XlatePyVal,
    __long: bool,
    __msg: Option<String>,
) {
    let __xs = match &__a {
        __XlatePyVal::List(__v) | __XlatePyVal::Tuple(__v) | __XlatePyVal::Set(__v) => __v.clone(),
        __XlatePyVal::Str(__s) => __s
            .chars()
            .map(|__c| __XlatePyVal::Str(__c.to_string()))
            .collect(),
        _ => vec![__a.clone()],
    };
    let __ys = match &__b {
        __XlatePyVal::List(__v) | __XlatePyVal::Tuple(__v) | __XlatePyVal::Set(__v) => __v.clone(),
        __XlatePyVal::Str(__s) => __s
            .chars()
            .map(|__c| __XlatePyVal::Str(__c.to_string()))
            .collect(),
        _ => vec![__b.clone()],
    };
    let mut __distinct: Vec<__XlatePyVal> = Vec::new();
    for __x in __xs.iter().chain(__ys.iter()) {
        if !__distinct.iter().any(|__d| __xlate_py_eq(__d, __x)) {
            __distinct.push(__x.clone());
        }
    }
    let mut __lines: Vec<String> = Vec::new();
    for __d in &__distinct {
        let __c1 = __xs.iter().filter(|__x| __xlate_py_eq(__x, __d)).count();
        let __c2 = __ys.iter().filter(|__x| __xlate_py_eq(__x, __d)).count();
        if __c1 != __c2 {
            __lines.push(format!(
                "First has {}, Second has {}:  {}",
                __c1,
                __c2,
                __xlate_py_repr(__d)
            ));
        }
    }
    if !__lines.is_empty() {
        __xlate_assert_fail(
            __long,
            format!("Element counts were not equal:\n{}", __lines.join("\n")),
            __msg,
        );
    }
}

// import asyncio (mapped)

// import io (mapped)

// import json (mapped)

// import os (mapped)

// import random (mapped)

// import sys (mapped)

// import tempfile (mapped)

// import unittest (mapped)

// import datetime (mapped)

// import pathlib (mapped)

// UNIMPLEMENTED: import `PIL` has no Rust mapping (tests/test_miq_formats.py:26:0)

// project import `core.general.entry` resolved via crate::

// UNIMPLEMENTED: function `_avatar_bytes` has unannotated parameter(s): color (tests/test_miq_formats.py:31:0)

// UNIMPLEMENTED: return type of `_font_path` cannot be determined uniquely from its return statements (tests/test_miq_formats.py:41:0)

// UNIMPLEMENTED: function `_entry` has unannotated parameter(s): name, text, author_key, minute, avatar (tests/test_miq_formats.py:46:0)

pub struct MiqRendererTest {
    pub __base: __XlateTestCase,
    pub avatar: Vec<u8>,
    pub font_path: Option<Value>,
}
impl MiqRendererTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            avatar: Vec::new(),
            font_path: None,
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "_check_png" => __xlate_catch(|| {
                            self._check_png(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_manga_renderer" => __xlate_catch(|| {
                            self.test_manga_renderer();
                        }),
                        "test_manga_renderer_without_avatar" => __xlate_catch(|| {
                            self.test_manga_renderer_without_avatar();
                        }),
                        "test_music_renderer" => __xlate_catch(|| {
                            self.test_music_renderer();
                        }),
                        "test_music_renderer_is_deterministic" => __xlate_catch(|| {
                            self.test_music_renderer_is_deterministic();
                        }),
                        "test_line_renderer_single" => __xlate_catch(|| {
                            self.test_line_renderer_single();
                        }),
                        "test_line_renderer_two_authors_has_green_bubble" => __xlate_catch(|| {
                            self.test_line_renderer_two_authors_has_green_bubble();
                        }),
                        "test_line_renderer_four_entries" => __xlate_catch(|| {
                            self.test_line_renderer_four_entries();
                        }),
                        "test_line_renderer_dataclass_entry" => __xlate_catch(|| {
                            self.test_line_renderer_dataclass_entry();
                        }),
                        "test_line_renderer_long_conversation_fits" => __xlate_catch(|| {
                            self.test_line_renderer_long_conversation_fits();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn setUp(&mut self) {
        self.avatar = _avatar_bytes((200, 80, 120));
        self.font_path = Some(serde_json::json!(_font_path()));
    }
    pub fn _check_png<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_check_png` has unannotated parameter `data`")
    }
    pub fn test_manga_renderer(&mut self) {
        let mut data = g.render_miq_manga_png(
            self.avatar,
            "これはテストのセリフです",
            "サンプル",
            "sample",
        );
        self._check_png(data);
    }
    pub fn test_manga_renderer_without_avatar(&mut self) {
        let mut data = g.render_miq_manga_png((), "アバターなし", "名無し", "noname");
        self._check_png(data);
    }
    pub fn test_music_renderer(&mut self) {
        let mut data = g.render_miq_music_png(
            self.avatar,
            "再生中の曲みたいな本文です",
            "サンプル",
            "sample",
        );
        self._check_png(data);
    }
    pub fn test_music_renderer_is_deterministic(&mut self) {
        let mut a = g.render_miq_music_png(self.avatar, "同じ本文", "名前", "user");
        let mut b = g.render_miq_music_png(self.avatar, "同じ本文", "名前", "user");
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_line_renderer_single(&mut self) {
        let mut data =
            g.render_miq_line_png(vec![_entry("一人", "ひとりだけのメッセージ", 1, 39, ())]);
        self._check_png(data);
    }
    pub fn test_line_renderer_two_authors_has_green_bubble(&mut self) {
        let mut entries = vec![
            _entry("相手", "質問のメッセージです", 1, 39, ()),
            _entry("対象", "返事のメッセージです", 2, 40, ()),
        ];
        let mut img = self._check_png(g.render_miq_line_png(entries));
        let mut raw = img.convert("RGB").tobytes();
        let mut green = bytes((131, 226, 79));
        __xlate_assert_true(__XlatePyVal::Bool(range(0, ((raw).len() as i64), 3).into_iter().any(|i| todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported") == green)), self.__base.long_message, None);
    }
    pub fn test_line_renderer_four_entries(&mut self) {
        let mut entries = vec![
            _entry("A", "1件目", 1, 36, ()),
            _entry("B", "2件目", 2, 37, ()),
            _entry("A", "3件目", 1, 38, ()),
            _entry("B", "4件目 (対象)", 2, 39, ()),
        ];
        self._check_png(g.render_miq_line_png(entries));
    }
    pub fn test_line_renderer_dataclass_entry(&mut self) {
        let mut entry = g.MiqLineEntry();
        self._check_png(g.render_miq_line_png(vec![entry]));
    }
    pub fn test_line_renderer_long_conversation_fits(&mut self) {
        let mut entries = (0..4)
            .collect::<Vec<i64>>()
            .into_iter()
            .map(|i| {
                _entry(
                    format!("作者{}", i),
                    "長い会話のテストです。" * 4,
                    __pymod(i, 2),
                    30 + i,
                    (),
                )
            })
            .collect::<Vec<_>>();
        self._check_png(g.render_miq_line_png(entries));
    }
}

pub struct MiqFormatPrefsTest {
    pub __base: __XlateTestCase,
    pub _orig_file: Option<Value>,
    pub _orig_data: Option<Value>,
    pub _tmp: Option<Value>,
}
impl MiqFormatPrefsTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            _orig_file: None,
            _orig_data: None,
            _tmp: None,
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "tearDown" => __xlate_catch(|| {
                            self.tearDown();
                        }),
                        "test_default_format_is_random" => __xlate_catch(|| {
                            self.test_default_format_is_random();
                        }),
                        "test_invalid_format_falls_back_to_default" => __xlate_catch(|| {
                            self.test_invalid_format_falls_back_to_default();
                        }),
                        "test_format_roundtrip" => __xlate_catch(|| {
                            self.test_format_roundtrip();
                        }),
                        "test_each_format_roundtrips" => __xlate_catch(|| {
                            self.test_each_format_roundtrips();
                        }),
                        "test_render_options_include_format" => __xlate_catch(|| {
                            self.test_render_options_include_format();
                        }),
                        "test_formats_constant" => __xlate_catch(|| {
                            self.test_formats_constant();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn setUp(&mut self) {
        self._orig_file = Some(serde_json::json!(g.MIQ_FILE));
        self._orig_data = Some(serde_json::json!(g._MIQ_DATA));
        self._tmp = Some(serde_json::json!(tempfile.TemporaryDirectory()));
        g.MIQ_FILE = std::path::PathBuf::from(self._tmp.name).join("miq.json");
        g._MIQ_DATA = ();
    }
    pub fn tearDown(&mut self) {
        g.MIQ_FILE = self._orig_file;
        g._MIQ_DATA = self._orig_data;
        self._tmp.cleanup();
    }
    pub fn test_default_format_is_random(&mut self) {
        let mut prefs = g.miq_get_prefs(111);
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_invalid_format_falls_back_to_default(&mut self) {
        g.MIQ_FILE.write_text(serde_json::to_string(&serde_json::json!({ "users": serde_json::json!({ "222": HashMap::from([("format".to_string(), "bogus-format")]) }) })).unwrap());
        g._MIQ_DATA = ();
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_format_roundtrip(&mut self) {
        let mut prefs = g.miq_get_prefs(333);
        // UNIMPLEMENTED: assignment target is unsupported (tests/test_miq_formats.py:156:8)
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        g._MIQ_DATA = ();
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_each_format_roundtrips(&mut self) {
        for (i, fmt) in (
            "quote",
            "manga",
            "music",
            "line",
            "news",
            "xpost",
            "rpg",
            "random",
            "blueprint",
            "pixel",
            "card",
            "neon",
            "dark",
            "pop",
            "pastel",
            "ticket",
            "note",
            "pair",
            "luxury",
            "tate",
            "novel",
            "glass",
            "versus",
        )
            .into_iter()
            .enumerate()
            .map(|(__i, __x)| (__i as i64 + 0, __x))
        {
            let mut prefs = g.miq_get_prefs(400 + i);
            // UNIMPLEMENTED: assignment target is unsupported (tests/test_miq_formats.py:168:12)
            todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
            g._MIQ_DATA = ();
            todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
        }
    }
    pub fn test_render_options_include_format(&mut self) {
        let mut prefs = g.miq_get_prefs(555);
        // UNIMPLEMENTED: assignment target is unsupported (tests/test_miq_formats.py:175:8)
        let mut opts = g.miq_render_options(prefs);
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        // UNIMPLEMENTED: assignment target is unsupported (tests/test_miq_formats.py:178:8)
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_formats_constant(&mut self) {
        __xlate_assert_eq(
            __XlatePyVal::Int(((g.MIQ_FORMATS).len() as i64) as i128),
            __XlatePyVal::Int((23) as i128),
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        for (label, emoji) in g.MIQ_FORMATS.values() {
            todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
            todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        }
    }
}

pub struct MiqResolveFormatTest {
    pub __base: __XlateTestCase,
}
impl MiqResolveFormatTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_random_never_picks_line_or_random" => __xlate_catch(|| {
                            self.test_random_never_picks_line_or_random();
                        }),
                        "test_random_pool_composition" => __xlate_catch(|| {
                            self.test_random_pool_composition();
                        }),
                        "test_concrete_formats_pass_through" => __xlate_catch(|| {
                            self.test_concrete_formats_pass_through();
                        }),
                        "test_invalid_falls_back_to_quote" => __xlate_catch(|| {
                            self.test_invalid_falls_back_to_quote();
                        }),
                        "test_random_from_prefs_dict" => __xlate_catch(|| {
                            self.test_random_from_prefs_dict();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn test_random_never_picks_line_or_random(&mut self) {
        let mut seen = (0..300)
            .collect::<Vec<i64>>()
            .into_iter()
            .map(|_| g.miq_resolve_format("random"))
            .collect::<std::collections::HashSet<_>>();
        todo!(
            "UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_true(
            __XlatePyVal::Bool(
                seen <= g
                    .MIQ_RANDOM_POOL
                    .into_iter()
                    .copied()
                    .collect::<std::collections::HashSet<_>>(),
            ),
            self.__base.long_message,
            None,
        );
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
    }
    pub fn test_random_pool_composition(&mut self) {
        todo!(
            "UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((g.MIQ_RANDOM_POOL).len() as i64) as i128),
            __XlatePyVal::Int((19) as i128),
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_concrete_formats_pass_through(&mut self) {
        for fmt in (
            "quote",
            "manga",
            "music",
            "line",
            "news",
            "xpost",
            "rpg",
            "blueprint",
            "pixel",
            "card",
            "neon",
            "dark",
            "pop",
            "pastel",
            "ticket",
            "note",
            "pair",
            "luxury",
            "tate",
            "novel",
            "glass",
            "versus",
        )
            .into_iter()
        {
            todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
            todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
        }
    }
    pub fn test_invalid_falls_back_to_quote(&mut self) {
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_random_from_prefs_dict(&mut self) {
        for _ in 0..50 {
            todo!(
                "UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison"
            );
        }
    }
}

pub struct MiqNewRendererTest {
    pub __base: __XlateTestCase,
    pub avatar: Vec<u8>,
    pub font_path: Option<Value>,
}
impl MiqNewRendererTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            avatar: Vec::new(),
            font_path: None,
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "_check_png" => __xlate_catch(|| {
                            self._check_png(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_news_renderer" => __xlate_catch(|| {
                            self.test_news_renderer();
                        }),
                        "test_news_renderer_without_avatar" => __xlate_catch(|| {
                            self.test_news_renderer_without_avatar();
                        }),
                        "test_xpost_renderer" => __xlate_catch(|| {
                            self.test_xpost_renderer();
                        }),
                        "test_xpost_renderer_is_deterministic" => __xlate_catch(|| {
                            self.test_xpost_renderer_is_deterministic();
                        }),
                        "test_rpg_renderer" => __xlate_catch(|| {
                            self.test_rpg_renderer();
                        }),
                        "test_rpg_renderer_without_avatar" => __xlate_catch(|| {
                            self.test_rpg_renderer_without_avatar();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn setUp(&mut self) {
        self.avatar = _avatar_bytes((200, 80, 120));
        self.font_path = Some(serde_json::json!(_font_path()));
    }
    pub fn _check_png<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_check_png` has unannotated parameter `data`")
    }
    pub fn test_news_renderer(&mut self) {
        let mut data = g.render_miq_news_png(
            self.avatar,
            "大きなニュースが入りました",
            "サンプル",
            "sample",
        );
        let mut img = self._check_png(data);
        let mut raw = img.convert("RGB").tobytes();
        let mut red = bytes((208, 28, 38));
        __xlate_assert_true(__XlatePyVal::Bool(range(0, ((raw).len() as i64), 3).into_iter().any(|i| todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported") == red)), self.__base.long_message, None);
    }
    pub fn test_news_renderer_without_avatar(&mut self) {
        self._check_png(g.render_miq_news_png((), "アバターなし速報", "名無し", "noname"));
    }
    pub fn test_xpost_renderer(&mut self) {
        let mut data =
            g.render_miq_xpost_png(self.avatar, "これはX投稿風の本文です", "サンプル", "sample");
        self._check_png(data);
    }
    pub fn test_xpost_renderer_is_deterministic(&mut self) {
        let mut a = g.render_miq_xpost_png(self.avatar, "同じ本文", "名前", "user");
        let mut b = g.render_miq_xpost_png(self.avatar, "同じ本文", "名前", "user");
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_rpg_renderer(&mut self) {
        let mut data =
            g.render_miq_rpg_png(self.avatar, "ぼうけんの しょを開いた", "サンプル", "sample");
        self._check_png(data);
    }
    pub fn test_rpg_renderer_without_avatar(&mut self) {
        self._check_png(g.render_miq_rpg_png((), "アバターなし", "名無し", "noname"));
    }
}

pub struct MiqExtraRendererTest {
    pub __base: __XlateTestCase,
    pub avatar: Vec<u8>,
    pub font_path: Option<Value>,
}
impl MiqExtraRendererTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            avatar: Vec::new(),
            font_path: None,
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "_check_png" => __xlate_catch(|| {
                            self._check_png(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_blueprint_renderer" => __xlate_catch(|| {
                            self.test_blueprint_renderer();
                        }),
                        "test_blueprint_renderer_without_avatar" => __xlate_catch(|| {
                            self.test_blueprint_renderer_without_avatar();
                        }),
                        "test_pixel_renderer" => __xlate_catch(|| {
                            self.test_pixel_renderer();
                        }),
                        "test_pixel_renderer_is_deterministic" => __xlate_catch(|| {
                            self.test_pixel_renderer_is_deterministic();
                        }),
                        "test_card_renderer" => __xlate_catch(|| {
                            self.test_card_renderer();
                        }),
                        "test_card_renderer_without_avatar" => __xlate_catch(|| {
                            self.test_card_renderer_without_avatar();
                        }),
                        "test_neon_renderer" => __xlate_catch(|| {
                            self.test_neon_renderer();
                        }),
                        "test_dark_renderer" => __xlate_catch(|| {
                            self.test_dark_renderer();
                        }),
                        "test_dark_renderer_without_avatar" => __xlate_catch(|| {
                            self.test_dark_renderer_without_avatar();
                        }),
                        "test_pop_renderer" => __xlate_catch(|| {
                            self.test_pop_renderer();
                        }),
                        "test_pastel_renderer" => __xlate_catch(|| {
                            self.test_pastel_renderer();
                        }),
                        "test_ticket_renderer" => __xlate_catch(|| {
                            self.test_ticket_renderer();
                        }),
                        "test_ticket_renderer_is_deterministic" => __xlate_catch(|| {
                            self.test_ticket_renderer_is_deterministic();
                        }),
                        "test_note_renderer" => __xlate_catch(|| {
                            self.test_note_renderer();
                        }),
                        "test_note_renderer_without_avatar" => __xlate_catch(|| {
                            self.test_note_renderer_without_avatar();
                        }),
                        "test_renderer_table_covers_all_single_formats" => __xlate_catch(|| {
                            self.test_renderer_table_covers_all_single_formats();
                        }),
                        "test_date_str_converts_to_jst" => __xlate_catch(|| {
                            self.test_date_str_converts_to_jst();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn setUp(&mut self) {
        self.avatar = _avatar_bytes((200, 80, 120));
        self.font_path = Some(serde_json::json!(_font_path()));
    }
    pub fn _check_png<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_check_png` has unannotated parameter `data`")
    }
    pub fn test_blueprint_renderer(&mut self) {
        let mut data =
            g.render_miq_blueprint_png(self.avatar, "設計図風の本文です", "サンプル", "sample");
        let mut img = self._check_png(data);
        __xlate_assert_true(
            __XlatePyVal::Bool(_has_color(img, (27, 90, 190))),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_blueprint_renderer_without_avatar(&mut self) {
        self._check_png(g.render_miq_blueprint_png((), "アバターなし", "名無し", "noname"));
    }
    pub fn test_pixel_renderer(&mut self) {
        self._check_png(g.render_miq_pixel_png(
            self.avatar,
            "レトロな本文です",
            "サンプル",
            "sample",
        ));
    }
    pub fn test_pixel_renderer_is_deterministic(&mut self) {
        let mut a = g.render_miq_pixel_png(self.avatar, "同じ本文", "名前", "user");
        let mut b = g.render_miq_pixel_png(self.avatar, "同じ本文", "名前", "user");
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_card_renderer(&mut self) {
        self._check_png(g.render_miq_card_png(
            self.avatar,
            "トレカ風の本文です",
            "サンプル",
            "sample",
        ));
    }
    pub fn test_card_renderer_without_avatar(&mut self) {
        self._check_png(g.render_miq_card_png((), "アバターなし", "名無し", "noname"));
    }
    pub fn test_neon_renderer(&mut self) {
        self._check_png(g.render_miq_neon_png(
            self.avatar,
            "ネオンな本文です",
            "サンプル",
            "sample",
        ));
    }
    pub fn test_dark_renderer(&mut self) {
        self._check_png(g.render_miq_dark_png(
            self.avatar,
            "ダークな本文です",
            "サンプル",
            "sample",
        ));
    }
    pub fn test_dark_renderer_without_avatar(&mut self) {
        self._check_png(g.render_miq_dark_png((), "アバターなし", "名無し", "noname"));
    }
    pub fn test_pop_renderer(&mut self) {
        let mut img = self._check_png(g.render_miq_pop_png(
            self.avatar,
            "ポップな本文です",
            "サンプル",
            "sample",
        ));
        __xlate_assert_true(
            __XlatePyVal::Bool(_has_color(img, (255, 208, 40))),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_pastel_renderer(&mut self) {
        self._check_png(g.render_miq_pastel_png(
            self.avatar,
            "パステルな本文です",
            "サンプル",
            "sample",
        ));
    }
    pub fn test_ticket_renderer(&mut self) {
        self._check_png(g.render_miq_ticket_png(
            self.avatar,
            "チケット風の本文です",
            "サンプル",
            "sample",
        ));
    }
    pub fn test_ticket_renderer_is_deterministic(&mut self) {
        let mut a = g.render_miq_ticket_png(self.avatar, "同じ本文", "名前", "user");
        let mut b = g.render_miq_ticket_png(self.avatar, "同じ本文", "名前", "user");
        self._check_png(a);
        self._check_png(b);
    }
    pub fn test_note_renderer(&mut self) {
        self._check_png(g.render_miq_note_png(
            self.avatar,
            "ノート風の本文です",
            "サンプル",
            "sample",
        ));
    }
    pub fn test_note_renderer_without_avatar(&mut self) {
        self._check_png(g.render_miq_note_png((), "アバターなし", "名無し", "noname"));
    }
    pub fn test_renderer_table_covers_all_single_formats(&mut self) {
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_date_str_converts_to_jst(&mut self) {
        let mut dt = __XlateDatetime::new(2026, 11, 4, 15, 30, 0, 0, Some(__XlateTimezone::utc()));
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
}

pub struct MiqMoreFormatsTest {
    pub __base: __XlateTestCase,
    pub avatar: Vec<u8>,
    pub font_path: Option<Value>,
}
impl MiqMoreFormatsTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            avatar: Vec::new(),
            font_path: None,
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "_check_png" => __xlate_catch(|| {
                            self._check_png(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "_pair_entry" => __xlate_catch(|| {
                            self._pair_entry(
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                            );
                        }),
                        "test_pair_renderer_two_entries" => __xlate_catch(|| {
                            self.test_pair_renderer_two_entries();
                        }),
                        "test_pair_renderer_single_entry" => __xlate_catch(|| {
                            self.test_pair_renderer_single_entry();
                        }),
                        "test_pair_renderer_uses_latest_two_of_chain" => __xlate_catch(|| {
                            self.test_pair_renderer_uses_latest_two_of_chain();
                        }),
                        "test_pair_renderer_empty_text_omits_bubble" => __xlate_catch(|| {
                            self.test_pair_renderer_empty_text_omits_bubble();
                        }),
                        "test_pair_renderer_without_avatar" => __xlate_catch(|| {
                            self.test_pair_renderer_without_avatar();
                        }),
                        "test_versus_renderer_two_entries" => __xlate_catch(|| {
                            self.test_versus_renderer_two_entries();
                        }),
                        "test_versus_renderer_single_entry" => __xlate_catch(|| {
                            self.test_versus_renderer_single_entry();
                        }),
                        "test_versus_renderer_uses_latest_two_of_chain" => __xlate_catch(|| {
                            self.test_versus_renderer_uses_latest_two_of_chain();
                        }),
                        "test_versus_renderer_empty_text_omits_bubble" => __xlate_catch(|| {
                            self.test_versus_renderer_empty_text_omits_bubble();
                        }),
                        "test_versus_renderer_without_avatar" => __xlate_catch(|| {
                            self.test_versus_renderer_without_avatar();
                        }),
                        "test_luxury_renderer" => __xlate_catch(|| {
                            self.test_luxury_renderer();
                        }),
                        "test_luxury_renderer_long_text" => __xlate_catch(|| {
                            self.test_luxury_renderer_long_text();
                        }),
                        "test_luxury_renderer_without_avatar" => __xlate_catch(|| {
                            self.test_luxury_renderer_without_avatar();
                        }),
                        "test_tate_renderer" => __xlate_catch(|| {
                            self.test_tate_renderer();
                        }),
                        "test_tate_renderer_without_avatar" => __xlate_catch(|| {
                            self.test_tate_renderer_without_avatar();
                        }),
                        "test_novel_renderer" => __xlate_catch(|| {
                            self.test_novel_renderer();
                        }),
                        "test_novel_renderer_without_avatar" => __xlate_catch(|| {
                            self.test_novel_renderer_without_avatar();
                        }),
                        "test_glass_renderer" => __xlate_catch(|| {
                            self.test_glass_renderer();
                        }),
                        "test_glass_renderer_without_avatar" => __xlate_catch(|| {
                            self.test_glass_renderer_without_avatar();
                        }),
                        "test_glass_renderer_long_text" => __xlate_catch(|| {
                            self.test_glass_renderer_long_text();
                        }),
                        "test_vertical_columns_split_into_columns" => __xlate_catch(|| {
                            self.test_vertical_columns_split_into_columns();
                        }),
                        "test_vertical_columns_newline_breaks_column" => __xlate_catch(|| {
                            self.test_vertical_columns_newline_breaks_column();
                        }),
                        "test_fit_vertical_fits_width" => __xlate_catch(|| {
                            self.test_fit_vertical_fits_width();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn setUp(&mut self) {
        self.avatar = _avatar_bytes((200, 80, 120));
        self.font_path = Some(serde_json::json!(_font_path()));
    }
    pub fn _check_png<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_check_png` has unannotated parameter `data`")
    }
    pub fn _pair_entry<__T0, __T1, __T2, __T3, __T4>(
        &mut self,
        __arg0: __T0,
        __arg1: __T1,
        __arg2: __T2,
        __arg3: __T3,
        __arg4: __T4,
    ) {
        todo!("UNIMPLEMENTED: method `_pair_entry` has unannotated parameter `name`")
    }
    pub fn test_pair_renderer_two_entries(&mut self) {
        let mut entries = vec![
            self._pair_entry("あな", "anag2bgod", "人間の作り方を教えて", 1),
            self._pair_entry("いる科のCちゃん", "ciajo08", "おしえてあげよっか", 2),
        ];
        self._check_png(g.render_miq_pair_png(entries));
    }
    pub fn test_pair_renderer_single_entry(&mut self) {
        let mut entries = vec![self._pair_entry("ひとり", "solo", "単独モードの発言です", 1)];
        self._check_png(g.render_miq_pair_png(entries));
    }
    pub fn test_pair_renderer_uses_latest_two_of_chain(&mut self) {
        let mut entries = vec![
            self._pair_entry("A", "a", "古い発言", 1),
            self._pair_entry("B", "b", "前の発言", 2),
            self._pair_entry("A", "a", "対象の発言", 1),
        ];
        self._check_png(g.render_miq_pair_png(entries));
    }
    pub fn test_pair_renderer_empty_text_omits_bubble(&mut self) {
        let mut entries = vec![
            self._pair_entry("あな", "anag2bgod", "", 1),
            self._pair_entry("いる科のCちゃん", "ciajo08", "テキストあり", 2),
        ];
        self._check_png(g.render_miq_pair_png(entries));
    }
    pub fn test_pair_renderer_without_avatar(&mut self) {
        let mut entries = vec![
            self._pair_entry("あな", "anag2bgod", "アバターなし", 1),
            self._pair_entry("Cちゃん", "ciajo08", "こちらもなし", 2),
        ];
        for entry in entries {
            // UNIMPLEMENTED: assignment target is unsupported (tests/test_miq_formats.py:439:12)
        }
        self._check_png(g.render_miq_pair_png(entries));
    }
    pub fn test_versus_renderer_two_entries(&mut self) {
        let mut entries = vec![
            self._pair_entry(
                "StudioYebisu",
                "studioyebisu_71733",
                "モテる漢は辛いンゴねぇ…",
                1,
            ),
            self._pair_entry("きのこの山", "fafrotski_es", "しっし どっかいけ", 2),
        ];
        let mut img = self._check_png(g.render_miq_versus_png(entries));
        let mut px = img.convert("RGB");
        let (mut lr, mut _lg, mut lb) = px.getpixel((10, 660));
        todo!(
            "UNIMPLEMENTED: assertGreater: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertLess: argument type cannot be proven for assertion comparison");
        let (mut rr, mut _rg, mut rb) = px.getpixel((1190, 660));
        todo!(
            "UNIMPLEMENTED: assertGreater: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertLess: argument type cannot be proven for assertion comparison");
    }
    pub fn test_versus_renderer_single_entry(&mut self) {
        let mut entries = vec![self._pair_entry("ひとり", "solo", "単独モードの発言です", 1)];
        self._check_png(g.render_miq_versus_png(entries));
    }
    pub fn test_versus_renderer_uses_latest_two_of_chain(&mut self) {
        let mut entries = vec![
            self._pair_entry("A", "a", "古い発言", 1),
            self._pair_entry("B", "b", "前の発言", 2),
            self._pair_entry("A", "a", "対象の発言", 1),
        ];
        self._check_png(g.render_miq_versus_png(entries));
    }
    pub fn test_versus_renderer_empty_text_omits_bubble(&mut self) {
        let mut entries = vec![
            self._pair_entry("あな", "anag2bgod", "", 1),
            self._pair_entry("いる科のCちゃん", "ciajo08", "テキストあり", 2),
        ];
        self._check_png(g.render_miq_versus_png(entries));
    }
    pub fn test_versus_renderer_without_avatar(&mut self) {
        let mut entries = vec![
            self._pair_entry("あな", "anag2bgod", "アバターなし", 1),
            self._pair_entry("Cちゃん", "ciajo08", "こちらもなし", 2),
        ];
        for entry in entries {
            // UNIMPLEMENTED: assignment target is unsupported (tests/test_miq_formats.py:483:12)
        }
        self._check_png(g.render_miq_versus_png(entries));
    }
    pub fn test_luxury_renderer(&mut self) {
        let mut img = self._check_png(g.render_miq_luxury_png(
            self.avatar,
            "あっ イク あう",
            "sahen",
            "lln_hen",
        ));
        __xlate_assert_true(
            __XlatePyVal::Bool(_has_color(img, (232, 201, 128))),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_luxury_renderer_long_text(&mut self) {
        self._check_png(g.render_miq_luxury_png(
            self.avatar,
            "長い文章も縦書きで収まるはずです。" * 6,
            "sahen",
            "lln_hen",
        ));
    }
    pub fn test_luxury_renderer_without_avatar(&mut self) {
        self._check_png(g.render_miq_luxury_png((), "アバターなし", "名無し", "noname"));
    }
    pub fn test_tate_renderer(&mut self) {
        self._check_png(g.render_miq_tate_png(
            self.avatar,
            "オイシマサヨシにもたまねこさんにも負けた",
            "いる科のCちゃん",
            "ciajo08",
        ));
    }
    pub fn test_tate_renderer_without_avatar(&mut self) {
        self._check_png(g.render_miq_tate_png((), "アバターなし", "名無し", "noname"));
    }
    pub fn test_novel_renderer(&mut self) {
        self._check_png(g.render_miq_novel_png(self.avatar, "ちいかわの世界で草むしり検定に落ち続けて、滑るのが得意、ということからフィギュアスケーターを志すも、オリンピック出場のかかった選手権でオイシマサヨシがトリプルアクセルを成功させてスタンディングオベーションが起きるって夢を見ました", "いる科のCちゃん", "ciajo08"));
    }
    pub fn test_novel_renderer_without_avatar(&mut self) {
        self._check_png(g.render_miq_novel_png((), "アバターなし", "名無し", "noname"));
    }
    pub fn test_glass_renderer(&mut self) {
        self._check_png(g.render_miq_glass_png(
            self.avatar,
            "イクぅぅぅ❤️❤️❤️❤️",
            "sahen",
            "karld114514",
        ));
    }
    pub fn test_glass_renderer_without_avatar(&mut self) {
        self._check_png(g.render_miq_glass_png((), "アバターなし", "名無し", "noname"));
    }
    pub fn test_glass_renderer_long_text(&mut self) {
        self._check_png(g.render_miq_glass_png(
            self.avatar,
            "長い本文でもカードの中に収まります。" * 8,
            "sahen",
            "karld114514",
        ));
    }
    pub fn test_vertical_columns_split_into_columns(&mut self) {
        let mut font = g._miq_load_font(self.font_path, 40);
        let mut text = "あいうえおかきくけこさしすせそたちつてと";
        let (mut columns, mut adv) = g._miq_vertical_columns(text, font, 200);
        __xlate_assert_cmp(
            __XlatePyVal::Int(((columns).len() as i64) as i128),
            __XlatePyVal::Int((2) as i128),
            "greater_equal",
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Str(
                columns
                    .into_iter()
                    .map(|col| col.join(""))
                    .join("")
                    .to_string(),
            ),
            __XlatePyVal::Str(text.to_string()),
            self.__base.long_message,
            None,
        );
        for col in columns {
            __xlate_assert_cmp(
                __XlatePyVal::Int((((col).len() as i64) * adv) as i128),
                __XlatePyVal::Int((200) as i128),
                "less_equal",
                self.__base.long_message,
                None,
            );
        }
    }
    pub fn test_vertical_columns_newline_breaks_column(&mut self) {
        let mut font = g._miq_load_font(self.font_path, 40);
        let (mut columns, mut _adv) = g._miq_vertical_columns("あっ\nイク\nあう", font, 1000);
        __xlate_assert_eq(
            __XlatePyVal::List(
                columns
                    .into_iter()
                    .map(|col| col.join(""))
                    .collect::<Vec<_>>()
                    .iter()
                    .map(|__pyv_1| __XlatePyVal::Str(__pyv_1.to_string()))
                    .collect(),
            ),
            __XlatePyVal::List(vec![
                __XlatePyVal::Str("あっ".to_string()),
                __XlatePyVal::Str("イク".to_string()),
                __XlatePyVal::Str("あう".to_string()),
            ]),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_fit_vertical_fits_width(&mut self) {
        let (mut font, mut columns, mut adv_y, mut adv_x, mut _size) = g._miq_fit_vertical(
            "長い文章を縦書きにすると列が増えていきます" * 4,
            self.font_path,
            300,
            400,
        );
        __xlate_assert_cmp(
            __XlatePyVal::Int((((columns).len() as i64) * adv_x) as i128),
            __XlatePyVal::Int((400) as i128),
            "less_equal",
            self.__base.long_message,
            None,
        );
    }
}

pub struct MiqHiddenVariationTest {
    pub __base: __XlateTestCase,
}
impl MiqHiddenVariationTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_ticket_palettes_are_weighted_with_standard_first" => {
                            __xlate_catch(|| {
                                self.test_ticket_palettes_are_weighted_with_standard_first();
                            })
                        }
                        "test_card_rarities_are_weighted_descending" => __xlate_catch(|| {
                            self.test_card_rarities_are_weighted_descending();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn test_ticket_palettes_are_weighted_with_standard_first(&mut self) {
        let mut weights = g
            ._MIQ_TICKET_PALETTES
            .into_iter()
            .map(|p| p[0 as usize])
            .collect::<Vec<_>>();
        __xlate_assert_cmp(
            __XlatePyVal::Int(((g._MIQ_TICKET_PALETTES).len() as i64) as i128),
            __XlatePyVal::Int((5) as i128),
            "greater_equal",
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        let mut rng = random.Random(42);
        for _ in 0..50 {
            todo!(
                "UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison"
            );
        }
    }
    pub fn test_card_rarities_are_weighted_descending(&mut self) {
        let mut weights = g
            ._MIQ_CARD_RARITIES
            .into_iter()
            .map(|p| p[0 as usize])
            .collect::<Vec<_>>();
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertLessEqual: argument type cannot be proven for assertion comparison");
        for (_w, (lo, hi), mult, key) in g._MIQ_CARD_RARITIES {
            todo!(
                "UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison"
            );
            todo!("UNIMPLEMENTED: assertLessEqual: argument type cannot be proven for assertion comparison");
            todo!("UNIMPLEMENTED: assertGreaterEqual: argument type cannot be proven for assertion comparison");
        }
        let mut rng = random.Random(1);
        for _ in 0..50 {
            todo!(
                "UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison"
            );
        }
    }
}

pub struct MiqAgoOverlayTest {
    pub __base: __XlateTestCase,
    pub font_path: Option<Value>,
    pub base: Option<Value>,
}
impl MiqAgoOverlayTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            font_path: None,
            base: None,
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "test_assets_are_five_transparent_pngs" => __xlate_catch(|| {
                            self.test_assets_are_five_transparent_pngs();
                        }),
                        "test_force_overlay_changes_image" => __xlate_catch(|| {
                            self.test_force_overlay_changes_image();
                        }),
                        "test_no_hit_returns_input_unchanged" => __xlate_catch(|| {
                            self.test_no_hit_returns_input_unchanged();
                        }),
                        "test_rare_rate_is_two_percent" => __xlate_catch(|| {
                            self.test_rare_rate_is_two_percent();
                        }),
                        "test_hit_ratio_roughly_matches_rate" => __xlate_catch(|| {
                            self.test_hit_ratio_roughly_matches_rate();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn setUp(&mut self) {
        self.font_path = Some(serde_json::json!(_font_path()));
        g._MIQ_AGO_CACHE = ();
        self.base = Some(serde_json::json!(g.render_miq_dark_png(
            _avatar_bytes((200, 80, 120)),
            "テスト本文",
            "名前",
            "user"
        )));
    }
    pub fn test_assets_are_five_transparent_pngs(&mut self) {
        todo!("UNIMPLEMENTED: decorator `@_needs_ago_assets` on method `test_assets_are_five_transparent_pngs` is unsupported (mock patching is not modelled)")
    }
    pub fn test_force_overlay_changes_image(&mut self) {
        todo!("UNIMPLEMENTED: decorator `@_needs_ago_assets` on method `test_force_overlay_changes_image` is unsupported (mock patching is not modelled)")
    }
    pub fn test_no_hit_returns_input_unchanged(&mut self) {
        pub struct _MissRng {}
        impl _MissRng {
            pub fn random(&self) -> f64 {
                0.99
            }
            // UNIMPLEMENTED: function `choice` has unannotated parameter(s): seq (tests/test_miq_formats.py:625:12)
            // UNIMPLEMENTED: function `uniform` has unannotated parameter(s): a, b (tests/test_miq_formats.py:628:12)
        }
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_rare_rate_is_two_percent(&mut self) {
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_hit_ratio_roughly_matches_rate(&mut self) {
        todo!("UNIMPLEMENTED: decorator `@_needs_ago_assets` on method `test_hit_ratio_roughly_matches_rate` is unsupported (mock patching is not modelled)")
    }
}

// UNIMPLEMENTED: function `_solid_bytes` has unannotated parameter(s): color, size (tests/test_miq_formats.py:664:0)

// UNIMPLEMENTED: function `_has_color` has unannotated parameter(s): img, color (tests/test_miq_formats.py:671:0)

pub struct MiqLineMediaTest {
    pub __base: __XlateTestCase,
    pub font_path: Option<Value>,
}
impl MiqLineMediaTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            font_path: None,
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "_check_png" => __xlate_catch(|| {
                            self._check_png(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_image_only_entry_renders" => __xlate_catch(|| {
                            self.test_image_only_entry_renders();
                        }),
                        "test_custom_emoji_segment_renders_inline" => __xlate_catch(|| {
                            self.test_custom_emoji_segment_renders_inline();
                        }),
                        "test_sticker_entry_renders_without_bubble" => __xlate_catch(|| {
                            self.test_sticker_entry_renders_without_bubble();
                        }),
                        "test_mixed_conversation_with_media" => __xlate_catch(|| {
                            self.test_mixed_conversation_with_media();
                        }),
                        "test_unicode_emoji_text_renders" => __xlate_catch(|| {
                            self.test_unicode_emoji_text_renders();
                        }),
                        "test_split_segments_with_and_without_image" => __xlate_catch(|| {
                            self.test_split_segments_with_and_without_image();
                        }),
                        "test_sticker_renderable" => __xlate_catch(|| {
                            self.test_sticker_renderable();
                        }),
                        "test_has_media_detection" => __xlate_catch(|| {
                            self.test_has_media_detection();
                        }),
                        "test_unicode_emoji_probe" => __xlate_catch(|| {
                            self.test_unicode_emoji_probe();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn setUp(&mut self) {
        self.font_path = Some(serde_json::json!(_font_path()));
    }
    pub fn _check_png<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_check_png` has unannotated parameter `data`")
    }
    pub fn test_image_only_entry_renders(&mut self) {
        let mut color = (255, 0, 128);
        let mut entry = _entry("写真家", "", 1, 39, ());
        // UNIMPLEMENTED: assignment target is unsupported (tests/test_miq_formats.py:691:8)
        let mut img = self._check_png(g.render_miq_line_png(vec![entry]));
        __xlate_assert_true(
            __XlatePyVal::Bool(_has_color(img, color)),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_custom_emoji_segment_renders_inline(&mut self) {
        let mut color = (10, 200, 90);
        let mut entry = _entry("絵文字", "", 1, 39, ());
        // UNIMPLEMENTED: assignment target is unsupported (tests/test_miq_formats.py:698:8)
        let mut img = self._check_png(g.render_miq_line_png(vec![entry]));
        __xlate_assert_true(
            __XlatePyVal::Bool(_has_color(img, color)),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_sticker_entry_renders_without_bubble(&mut self) {
        let mut color = (255, 140, 0);
        let mut entry = _entry("スタンプ", "", 1, 39, ());
        // UNIMPLEMENTED: assignment target is unsupported (tests/test_miq_formats.py:709:8)
        let mut img = self._check_png(g.render_miq_line_png(vec![entry]));
        __xlate_assert_true(
            __XlatePyVal::Bool(_has_color(img, color)),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_mixed_conversation_with_media(&mut self) {
        let mut entries = vec![
            _entry("相手", "写真送るね", 1, 36, ()),
            todo!("UNIMPLEMENTED: dict unpacking (`{{**d}}`) is unsupported in Rust"),
            todo!("UNIMPLEMENTED: dict unpacking (`{{**d}}`) is unsupported in Rust"),
            _entry("自分", "ありがとう！", 2, 39, ()),
        ];
        self._check_png(g.render_miq_line_png(entries));
    }
    pub fn test_unicode_emoji_text_renders(&mut self) {
        let mut entry = _entry("絵文字", "テスト😀です🎉", 1, 39, ());
        self._check_png(g.render_miq_line_png(vec![entry]));
    }
    pub fn test_split_segments_with_and_without_image(&mut self) {
        let mut raw = "前<:party:123>後<a:live:456>";
        let mut segs = g._miq_line_split_segments(
            raw,
            HashMap::from([(
                123,
                vec![105u8, 109u8, 103u8, 98u8, 121u8, 116u8, 101u8, 115u8],
            )]),
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_sticker_renderable(&mut self) {
        // UNIMPLEMENTED: class _S: field `format_type` has no usable type annotation (from the __init__ parameter) (tests/test_miq_formats.py:737:8)
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertFalse: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_has_media_detection(&mut self) {
        // UNIMPLEMENTED: class _Att: field `content_type` has no usable type annotation (from the __init__ parameter) (tests/test_miq_formats.py:747:8)
        // UNIMPLEMENTED: class _Msg: field `attachments` has no usable type annotation (from the __init__ parameter) (tests/test_miq_formats.py:752:8)
        todo!(
            "UNIMPLEMENTED: assertFalse: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertFalse: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_unicode_emoji_probe(&mut self) {
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
    }
}

pub struct _FakeAuthor {
    pub id: Option<Value>,
    pub display_name: String,
    pub name: String,
}
impl _FakeAuthor {
    pub fn new(user_id: Value) -> Self {
        let mut __this = Self {
            id: None,
            display_name: String::new(),
            name: String::new(),
        };
        __this.id = Some(user_id);
        __this.display_name = format!("user{}", __str_of(&user_id));
        __this.name = format!("user{}", __str_of(&user_id));
        __this
    }
}

pub struct _FakeReference {
    pub message_id: Option<Value>,
    pub resolved: Option<Value>,
    pub channel_id: Option<Value>,
}
impl _FakeReference {
    pub fn new(message_id: Value, resolved: Value, channel_id: Value) -> Self {
        let mut __this = Self {
            message_id: None,
            resolved: None,
            channel_id: None,
        };
        __this.message_id = Some(message_id);
        __this.resolved = Some(resolved);
        __this.channel_id = Some(channel_id);
        __this
    }
}

// UNIMPLEMENTED: class _FakeMessage: field `id` has no usable type annotation (from the __init__ parameter) (tests/test_miq_formats.py:784:0)

pub struct MiqLineChainTest {
    pub __base: __XlateTestCase,
}
impl MiqLineChainTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "_build_chain" => __xlate_catch(|| {
                            self._build_chain(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_chain_is_capped_at_four_and_chronological" => __xlate_catch(|| {
                            self.test_chain_is_capped_at_four_and_chronological();
                        }),
                        "test_chain_single_message_without_reference" => __xlate_catch(|| {
                            self.test_chain_single_message_without_reference();
                        }),
                        "test_chain_full_when_short" => __xlate_catch(|| {
                            self.test_chain_full_when_short();
                        }),
                        "test_chain_cycle_does_not_loop" => __xlate_catch(|| {
                            self.test_chain_cycle_does_not_loop();
                        }),
                        "test_chain_unresolved_reference_stops_quietly" => __xlate_catch(|| {
                            self.test_chain_unresolved_reference_stops_quietly();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn _build_chain<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_build_chain` has unannotated parameter `count`")
    }
    pub fn test_chain_is_capped_at_four_and_chronological(&mut self) {
        let mut msgs = self._build_chain(6);
        let mut chain = __xlate_block_on(g.miq_collect_line_chain(msgs[-1 as usize]));
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_chain_single_message_without_reference(&mut self) {
        let mut msg = _FakeMessage::new(1, "msg".to_string(), ());
        let mut chain = __xlate_block_on(g.miq_collect_line_chain(msg));
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_chain_full_when_short(&mut self) {
        let mut msgs = self._build_chain(3);
        let mut chain = __xlate_block_on(g.miq_collect_line_chain(msgs[-1 as usize]));
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_chain_cycle_does_not_loop(&mut self) {
        let mut a = _FakeMessage::new(1, "a".to_string(), ());
        let mut b = _FakeMessage::new(2, "b".to_string(), ());
        a.reference = _FakeReference::new(
            serde_json::json!(2),
            serde_json::json!(b),
            serde_json::Value::Null,
        );
        b.reference = _FakeReference::new(
            serde_json::json!(1),
            serde_json::json!(a),
            serde_json::Value::Null,
        );
        let mut chain = __xlate_block_on(g.miq_collect_line_chain(a));
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_chain_unresolved_reference_stops_quietly(&mut self) {
        pub struct _Channel {}
        impl _Channel {
            // UNIMPLEMENTED: function `fetch_message` has unannotated parameter(s): message_id (tests/test_miq_formats.py:829:12)
        }
        pub struct _Resp {}
        impl _Resp {
            pub const status: i64 = 404;
            pub const reason: &'static str = "Not Found";
        }
        let mut msg = _FakeMessage::new(5, "top".to_string(), ());
        msg.reference = _FakeReference::new(
            serde_json::json!(4),
            serde_json::Value::Null,
            serde_json::Value::Null,
        );
        msg.channel = _Channel();
        let mut chain = __xlate_block_on(g.miq_collect_line_chain(msg));
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
}

// UNIMPLEMENTED: from unittest import mock is unsupported (tests/test_miq_formats.py:845:0)

// project import `core.general.miq.miq` resolved via crate::

// project import `core.general.miq.miq_line` resolved via crate::

// project import `core.general.miq.miq_styles` resolved via crate::

pub struct MiqFontPathRegressionTest {
    pub __base: __XlateTestCase,
}
impl MiqFontPathRegressionTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_asset_fonts_dir_is_bundled_dir" => __xlate_catch(|| {
                            self.test_asset_fonts_dir_is_bundled_dir();
                        }),
                        "test_repo_font_points_at_existing_file" => __xlate_catch(|| {
                            self.test_repo_font_points_at_existing_file();
                        }),
                        "test_special_font_path_finds_bundled_dela" => __xlate_catch(|| {
                            self.test_special_font_path_finds_bundled_dela();
                        }),
                        "test_emoji_font_path_prefers_bundled" => __xlate_catch(|| {
                            self.test_emoji_font_path_prefers_bundled();
                        }),
                        "test_ago_dir_resolves_under_repo_assets" => __xlate_catch(|| {
                            self.test_ago_dir_resolves_under_repo_assets();
                        }),
                        "test_miq_file_default_is_repo_data_dir" => __xlate_catch(|| {
                            self.test_miq_file_default_is_repo_data_dir();
                        }),
                        "test_read_file_falls_back_to_stray" => __xlate_catch(|| {
                            self.test_read_file_falls_back_to_stray();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn test_asset_fonts_dir_is_bundled_dir(&mut self) {
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_repo_font_points_at_existing_file(&mut self) {
        __xlate_assert_true(
            __XlatePyVal::Bool(std::path::PathBuf::from(_miq_mod._MIQ_REPO_FONT).is_file()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Path(
                std::path::PathBuf::from(_miq_mod._MIQ_REPO_FONT)
                    .display()
                    .to_string(),
            ),
            __XlatePyVal::Path(
                std::path::PathBuf::from(ROOT)
                    .join("font.ttf")
                    .display()
                    .to_string(),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_special_font_path_finds_bundled_dela(&mut self) {
        let mut found = crate::core::general::miq::miq_styles::_miq_special_font_path(vec![
            "DelaGothicOne".to_string(),
        ]);
        {
            let __v = match &found {
                Some(__pyv_3) => __XlatePyVal::Str(__pyv_3.to_string()),
                None => __XlatePyVal::Null,
            };
            if matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    "unexpectedly None".to_string(),
                    None,
                );
            }
        };
        __xlate_assert_true(
            __XlatePyVal::Bool(std::path::PathBuf::from(found).is_file()),
            self.__base.long_message,
            None,
        );
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
    }
    pub fn test_emoji_font_path_prefers_bundled(&mut self) {
        let mut orig = _miq_mod._MIQ_EMOJI_PATH_CACHE;
        _miq_mod._MIQ_EMOJI_PATH_CACHE = ();
        // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (found) escape into enclosing scope (tests/test_miq_formats.py:879:8)
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_ago_dir_resolves_under_repo_assets(&mut self) {
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        if _miq_line_mod._MIQ_AGO_DIR.is_dir() {
            __xlate_assert_eq(
                __XlatePyVal::Int(
                    ((_miq_line_mod
                        ._MIQ_AGO_DIR
                        .glob("ago_*.png")
                        .into_iter()
                        .collect::<Vec<_>>())
                    .len() as i64) as i128,
                ),
                __XlatePyVal::Int((5) as i128),
                self.__base.long_message,
                None,
            );
        }
    }
    pub fn test_miq_file_default_is_repo_data_dir(&mut self) {
        if (std::env::var(&"MIQ_DATA_PATH").ok()).is_some() {
            __xlate_skip(format!("{}", "MIQ_DATA_PATH 指定時は既定パスの対象外"));
        }
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_read_file_falls_back_to_stray(&mut self) {
        // UNIMPLEMENTED: `with` context manager is unsupported (tests/test_miq_formats.py:897:8)
    }
}

pub struct MiqBundledOnlyRenderTest {
    pub __base: __XlateTestCase,
    pub _orig_defs: Option<Value>,
    pub _orig_symbols: Option<Value>,
}
impl MiqBundledOnlyRenderTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            _orig_defs: None,
            _orig_symbols: None,
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "_restore" => __xlate_catch(|| {
                            self._restore();
                        }),
                        "_dark_pixels" => __xlate_catch(|| {
                            self._dark_pixels(
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                            );
                        }),
                        "test_available_fonts_are_bundled_and_cover_japanese" => {
                            __xlate_catch(|| {
                                self.test_available_fonts_are_bundled_and_cover_japanese();
                            })
                        }
                        "test_unit_chain_covers_japanese_text" => __xlate_catch(|| {
                            self.test_unit_chain_covers_japanese_text();
                        }),
                        "test_pop_renders_body_and_name" => __xlate_catch(|| {
                            self.test_pop_renders_body_and_name();
                        }),
                        "test_quote_renders_japanese" => __xlate_catch(|| {
                            self.test_quote_renders_japanese();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn setUp(&mut self) {
        self._orig_defs = Some(serde_json::json!(_miq_mod._MIQ_FONT_DEFS));
        self._orig_symbols = Some(serde_json::json!(
            crate::core::general::miq::miq::_MIQ_SYMBOL_PATHS
        ));
        let mut root = std::path::PathBuf::from(ROOT);
        // UNIMPLEMENTED: function `_bundled` has unannotated parameter(s): paths (tests/test_miq_formats.py:924:8)
        _miq_mod._MIQ_FONT_DEFS = self
            ._orig_defs
            .into_iter()
            .filter_map(|__comp_item| {
                let (key, label, paths) = __comp_item.clone();
                Some((key, label, _bundled(paths)))
            })
            .into_iter()
            .collect::<Vec<_>>();
        _miq_mod._MIQ_SYMBOL_PATHS = ();
        _miq_mod._MIQ_FONTS_CACHE = ();
        self.__base
            .cleanups
            .push(__XlateCleanup::Named("_restore".to_string()));
    }
    pub fn _restore(&mut self) {
        _miq_mod._MIQ_FONT_DEFS = self._orig_defs;
        _miq_mod._MIQ_SYMBOL_PATHS = self._orig_symbols;
        _miq_mod._MIQ_FONTS_CACHE = ();
    }
    pub fn _dark_pixels<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `_dark_pixels` has unannotated parameter `img`")
    }
    pub fn test_available_fonts_are_bundled_and_cover_japanese(&mut self) {
        let mut fonts = crate::core::general::miq::miq::_miq_available_fonts();
        __xlate_assert_true(
            __XlatePyVal::List(
                fonts
                    .iter()
                    .map(|__pyv_7| {
                        let __pyt_8 = __pyv_7;
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::Str(&__pyt_8.0.to_string()),
                            __XlatePyVal::Str(&__pyt_8.1.to_string()),
                            match &__pyt_8.2 {
                                Some(__pyv_9) => __XlatePyVal::Str(__pyv_9.to_string()),
                                None => __XlatePyVal::Null,
                            },
                        ])
                    })
                    .collect(),
            ),
            self.__base.long_message,
            None,
        );
        for (_key, _label, path) in fonts {
            if path {
                todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
            }
        }
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
    }
    pub fn test_unit_chain_covers_japanese_text(&mut self) {
        let mut font_path = (__xlate_index(
            &crate::core::general::miq::miq::_miq_available_fonts(),
            0 as i64,
        ))
        .2;
        let mut chain = _miq_mod._miq_fallback_fonts(font_path, 40);
        let mut emoji_path = crate::core::general::miq::miq::_miq_emoji_font_path();
        for unit in
            crate::core::general::miq::miq::_miq_split_units("アミノともうします".to_string())
        {
            let (mut kind, mut _font) = _miq_mod._miq_unit_font(unit, chain, emoji_path);
            todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
        }
    }
    pub fn test_pop_renders_body_and_name(&mut self) {
        let mut font_path = (__xlate_index(
            &crate::core::general::miq::miq::_miq_available_fonts(),
            0 as i64,
        ))
        .2;
        let mut data = g.render_miq_pop_png(
            _avatar_bytes((200, 80, 120)),
            "アミノともうします",
            "アミノ",
            "amino",
        );
        let mut img = Image.open(io.BytesIO(data)).convert("RGB");
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertGreater: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertGreater: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
    }
    pub fn test_quote_renders_japanese(&mut self) {
        let mut font_path = (__xlate_index(
            &crate::core::general::miq::miq::_miq_available_fonts(),
            0 as i64,
        ))
        .2;
        let mut data = g.render_miq_png(
            _avatar_bytes((200, 80, 120)),
            "アミノともうします",
            "アミノ",
            "amino",
        );
        let mut img = Image.open(io.BytesIO(data));
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
}

// import types (SimpleNamespace mapped)

// UNIMPLEMENTED: class _FakeCogForRegen: inheritance from g.MiqMixin is not supported in v1 (tests/test_miq_formats.py:986:0)

pub struct MiqRegenerateDispatchTest {
    pub __base: __XlateTestCase,
    pub _orig_file: Option<Value>,
    pub _orig_data: Option<Value>,
    pub _tmp: Option<Value>,
    pub cog: _FakeCogForRegen,
}
impl MiqRegenerateDispatchTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            _orig_file: None,
            _orig_data: None,
            _tmp: None,
            cog: _FakeCogForRegen::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "tearDown" => __xlate_catch(|| {
                            self.tearDown();
                        }),
                        "_target" => __xlate_catch(|| {
                            self._target(
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                            );
                        }),
                        "_regen" => __xlate_catch(|| {
                            self._regen(
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                            );
                        }),
                        "test_single_format_dispatches_to_build_file" => __xlate_catch(|| {
                            self.test_single_format_dispatches_to_build_file();
                        }),
                        "test_line_dispatches_to_chain_builder" => __xlate_catch(|| {
                            self.test_line_dispatches_to_chain_builder();
                        }),
                        "test_pair_dispatches_to_chain_builder" => __xlate_catch(|| {
                            self.test_pair_dispatches_to_chain_builder();
                        }),
                        "test_versus_dispatches_to_chain_builder" => __xlate_catch(|| {
                            self.test_versus_dispatches_to_chain_builder();
                        }),
                        "test_random_resolves_into_pool_each_time" => __xlate_catch(|| {
                            self.test_random_resolves_into_pool_each_time();
                        }),
                        "test_regenerate_rereads_requester_prefs" => __xlate_catch(|| {
                            self.test_regenerate_rereads_requester_prefs();
                        }),
                        "test_refusing_author_blocks_regeneration" => __xlate_catch(|| {
                            self.test_refusing_author_blocks_regeneration();
                        }),
                        "test_own_message_allowed_even_when_refusing" => __xlate_catch(|| {
                            self.test_own_message_allowed_even_when_refusing();
                        }),
                        "test_chain_refusal_blocks_regeneration" => __xlate_catch(|| {
                            self.test_chain_refusal_blocks_regeneration();
                        }),
                        "test_textless_target_rejected_for_single_format" => __xlate_catch(|| {
                            self.test_textless_target_rejected_for_single_format();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn setUp(&mut self) {
        self._orig_file = Some(serde_json::json!(_miq_mod.MIQ_FILE));
        self._orig_data = Some(serde_json::json!(_miq_mod._MIQ_DATA));
        self._tmp = Some(serde_json::json!(tempfile.TemporaryDirectory()));
        _miq_mod.MIQ_FILE = std::path::PathBuf::from(self._tmp.name).join("miq.json");
        _miq_mod._MIQ_DATA = ();
        self.cog = _FakeCogForRegen::new();
    }
    pub fn tearDown(&mut self) {
        _miq_mod.MIQ_FILE = self._orig_file;
        _miq_mod._MIQ_DATA = self._orig_data;
        self._tmp.cleanup();
    }
    pub fn _target(&mut self, author_id: i64, text: String) -> _FakeMessage {
        _FakeMessage::new(author_id, text, ())
    }
    pub fn _regen<__T0, __T1, __T2>(&mut self, __arg0: __T0, __arg1: __T1, __arg2: __T2) {
        todo!("UNIMPLEMENTED: method `_regen` has unannotated parameter `target`")
    }
    pub fn test_single_format_dispatches_to_build_file(&mut self) {
        let (mut file, mut resolved, mut error) = self._regen(self._target(), 999, "manga");
        todo!(
            "UNIMPLEMENTED: assertIsNone: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertIsNotNone: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_line_dispatches_to_chain_builder(&mut self) {
        let (mut file, mut resolved, mut error) = self._regen(self._target(), 999, "line");
        todo!(
            "UNIMPLEMENTED: assertIsNone: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_pair_dispatches_to_chain_builder(&mut self) {
        let (mut file, mut resolved, mut error) = self._regen(self._target(), 999, "pair");
        todo!(
            "UNIMPLEMENTED: assertIsNone: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_versus_dispatches_to_chain_builder(&mut self) {
        let (mut file, mut resolved, mut error) = self._regen(self._target(), 999, "versus");
        todo!(
            "UNIMPLEMENTED: assertIsNone: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_random_resolves_into_pool_each_time(&mut self) {
        let (mut file, mut resolved, mut error) = self._regen(self._target(), 999, "random");
        todo!(
            "UNIMPLEMENTED: assertIsNone: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_regenerate_rereads_requester_prefs(&mut self) {
        let mut prefs = _miq_mod.miq_get_prefs(999);
        // UNIMPLEMENTED: assignment target is unsupported (tests/test_miq_formats.py:1072:8)
        __xlate_block_on(_miq_mod.miq_save_prefs(999, prefs));
        let (mut file, mut resolved, mut error) = self._regen(self._target(), 999, "manga");
        todo!(
            "UNIMPLEMENTED: assertIsNone: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_refusing_author_blocks_regeneration(&mut self) {
        let mut prefs = _miq_mod.miq_get_prefs(42);
        // UNIMPLEMENTED: assignment target is unsupported (tests/test_miq_formats.py:1081:8)
        __xlate_block_on(_miq_mod.miq_save_prefs(42, prefs));
        let (mut file, mut resolved, mut error) = self._regen(self._target(), 999, "manga");
        todo!(
            "UNIMPLEMENTED: assertIsNone: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertIsNotNone: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_own_message_allowed_even_when_refusing(&mut self) {
        let mut prefs = _miq_mod.miq_get_prefs(42);
        // UNIMPLEMENTED: assignment target is unsupported (tests/test_miq_formats.py:1090:8)
        __xlate_block_on(_miq_mod.miq_save_prefs(42, prefs));
        let (mut file, mut resolved, mut error) = self._regen(self._target(), 42, "manga");
        todo!(
            "UNIMPLEMENTED: assertIsNone: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_chain_refusal_blocks_regeneration(&mut self) {
        self.cog.line_refused = true;
        let (mut file, mut resolved, mut error) = self._regen(self._target(), 999, "line");
        todo!(
            "UNIMPLEMENTED: assertIsNone: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertIsNotNone: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_textless_target_rejected_for_single_format(&mut self) {
        let (mut file, mut resolved, mut error) = self._regen(self._target(), 999, "manga");
        todo!(
            "UNIMPLEMENTED: assertIsNone: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertIsNotNone: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
}

pub struct _FakeViewMessage {
    pub edits: Vec<HashMap<String, Value>>,
    pub delete_calls: i64,
}
impl _FakeViewMessage {
    pub fn new() -> Self {
        let mut __this = Self {
            edits: Vec::new(),
            delete_calls: 0i64,
        };
        __this.edits = vec![];
        __this.delete_calls = 0;
        __this
    }
    pub async fn edit(&mut self, kwargs: HashMap<String, Value>) {
        self.edits.push(kwargs);
    }
    pub async fn delete(&mut self) {
        self.delete_calls += 1;
    }
}

pub struct _FakeInteractionResponse {
    pub messages: Vec<Value>,
    pub deferred: bool,
}
impl _FakeInteractionResponse {
    pub fn new() -> Self {
        let mut __this = Self {
            messages: Vec::new(),
            deferred: false,
        };
        __this.messages = vec![];
        __this.deferred = false;
        __this
    }
    pub async fn send_message<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `send_message` has unannotated parameter `content`")
    }
    pub async fn defer(&mut self, kwargs: HashMap<String, Value>) {
        self.deferred = true;
    }
}

pub struct _FakeInteractionFollowup {
    pub messages: Vec<Value>,
}
impl _FakeInteractionFollowup {
    pub fn new() -> Self {
        let mut __this = Self {
            messages: Vec::new(),
        };
        __this.messages = vec![];
        __this
    }
    pub async fn send<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `send` has unannotated parameter `content`")
    }
}

// UNIMPLEMENTED: class _FakeInteraction: field `user` has no usable type annotation (from the __init__ parameter) (tests/test_miq_formats.py:1142:0)

pub struct _FakeChannel {
    pub _target: Option<Value>,
    pub _error: Option<Value>,
}
impl _FakeChannel {
    pub fn new(target: Value, error: Value) -> Self {
        let mut __this = Self {
            _target: None,
            _error: None,
        };
        __this._target = Some(target);
        __this._error = Some(error);
        __this
    }
    pub async fn fetch_message<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `fetch_message` has unannotated parameter `message_id`")
    }
}

pub struct _FakeBotForOutput {
    pub _channel: Option<Value>,
}
impl _FakeBotForOutput {
    pub fn new(channel: Value) -> Self {
        let mut __this = Self { _channel: None };
        __this._channel = Some(channel);
        __this
    }
    pub fn get_channel<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `get_channel` has unannotated parameter `channel_id`")
    }
}

// UNIMPLEMENTED: class _FakeCogForOutputView: field `bot` has no usable type annotation (from the __init__ parameter) (tests/test_miq_formats.py:1170:0)

pub struct MiqOutputViewTest {
    pub __base: __XlateTestCase,
}
impl MiqOutputViewTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "_view" => __xlate_catch(|| {
                            self._view(
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                            );
                        }),
                        "_select_of" => __xlate_catch(|| {
                            self._select_of(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_can_manage_helper" => __xlate_catch(|| {
                            self.test_can_manage_helper();
                        }),
                        "test_select_options_cover_all_formats_within_limit" => {
                            __xlate_catch(|| {
                                self.test_select_options_cover_all_formats_within_limit();
                            })
                        }
                        "test_delete_by_requester" => __xlate_catch(|| {
                            self.test_delete_by_requester();
                        }),
                        "test_delete_by_target_author" => __xlate_catch(|| {
                            self.test_delete_by_target_author();
                        }),
                        "test_delete_denied_for_third_party" => __xlate_catch(|| {
                            self.test_delete_denied_for_third_party();
                        }),
                        "test_format_change_edits_message_with_new_file" => __xlate_catch(|| {
                            self.test_format_change_edits_message_with_new_file();
                        }),
                        "test_format_change_failure_keeps_message" => __xlate_catch(|| {
                            self.test_format_change_failure_keeps_message();
                        }),
                        "test_format_change_missing_target_keeps_message" => __xlate_catch(|| {
                            self.test_format_change_missing_target_keeps_message();
                        }),
                        "test_format_change_denied_for_third_party" => __xlate_catch(|| {
                            self.test_format_change_denied_for_third_party();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn _view<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `_view` has unannotated parameter `cog`")
    }
    pub fn _select_of<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_select_of` has unannotated parameter `view`")
    }
    pub fn test_can_manage_helper(&mut self) {
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertFalse: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertFalse: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_select_options_cover_all_formats_within_limit(&mut self) {
        let mut view = self._view();
        let mut select = self._select_of(view);
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((select.options).len() as i64) as i128),
            __XlatePyVal::Int((23) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_cmp(
            __XlatePyVal::Int(((select.options).len() as i64) as i128),
            __XlatePyVal::Int((25) as i128),
            "less_equal",
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_delete_by_requester(&mut self) {
        let mut view = self._view();
        let mut msg = _FakeViewMessage::new();
        __xlate_block_on(view.handle_delete(_FakeInteraction::new(100, msg)));
        __xlate_assert_eq(
            __XlatePyVal::Int((msg.delete_calls) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_delete_by_target_author(&mut self) {
        let mut view = self._view();
        let mut msg = _FakeViewMessage::new();
        __xlate_block_on(view.handle_delete(_FakeInteraction::new(200, msg)));
        __xlate_assert_eq(
            __XlatePyVal::Int((msg.delete_calls) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_delete_denied_for_third_party(&mut self) {
        let mut view = self._view();
        let mut msg = _FakeViewMessage::new();
        let mut inter = _FakeInteraction::new(300, msg);
        __xlate_block_on(view.handle_delete(inter));
        __xlate_assert_eq(
            __XlatePyVal::Int((msg.delete_calls) as i128),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((inter.response.messages).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
    }
    pub fn test_format_change_edits_message_with_new_file(&mut self) {
        let mut sentinel = object();
        let mut cog = _FakeCogForOutputView::new(
            _FakeChannel::new(
                serde_json::json!(_FakeMessage::new(200, "本文です".to_string(), ())),
                serde_json::Value::Null,
            ),
            (sentinel, "neon", ()),
        );
        let mut view = self._view();
        let mut msg = _FakeViewMessage::new();
        __xlate_block_on(view.handle_format(_FakeInteraction::new(200, msg), "neon"));
        __xlate_assert_eq(
            __XlatePyVal::Int(((cog.regen_calls).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((msg.edits).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertIs: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_format_change_failure_keeps_message(&mut self) {
        let mut cog = _FakeCogForOutputView::new(
            _FakeChannel::new(
                serde_json::json!(_FakeMessage::new(200, "本文です".to_string(), ())),
                serde_json::Value::Null,
            ),
            ((), (), "作れませんでした理由"),
        );
        let mut view = self._view();
        let mut msg = _FakeViewMessage::new();
        let mut inter = _FakeInteraction::new(100, msg);
        __xlate_block_on(view.handle_format(inter, "neon"));
        __xlate_assert_eq(
            __XlatePyVal::List(
                msg.edits
                    .iter()
                    .map(|__pyv_13| {
                        __XlatePyVal::Dict(
                            __pyv_13
                                .iter()
                                .map(|(__pyk_14, __pyv_15)| {
                                    (
                                        __XlatePyVal::Str(__pyk_14.to_string()),
                                        __xlate_py_from_json(__pyv_15),
                                    )
                                })
                                .collect(),
                        )
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((inter.followup.messages).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
    }
    pub fn test_format_change_missing_target_keeps_message(&mut self) {
        pub struct _Resp {}
        impl _Resp {
            pub const status: i64 = 404;
            pub const reason: &'static str = "Not Found";
        }
        let mut error = g.discord.NotFound();
        let mut cog = _FakeCogForOutputView::new(
            _FakeChannel::new(serde_json::Value::Null, serde_json::json!(error)),
            (),
        );
        let mut view = self._view();
        let mut msg = _FakeViewMessage::new();
        let mut inter = _FakeInteraction::new(100, msg);
        __xlate_block_on(view.handle_format(inter, "neon"));
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                msg.edits
                    .iter()
                    .map(|__pyv_19| {
                        __XlatePyVal::Dict(
                            __pyv_19
                                .iter()
                                .map(|(__pyk_20, __pyv_21)| {
                                    (
                                        __XlatePyVal::Str(__pyk_20.to_string()),
                                        __xlate_py_from_json(__pyv_21),
                                    )
                                })
                                .collect(),
                        )
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((inter.followup.messages).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_format_change_denied_for_third_party(&mut self) {
        let mut cog = _FakeCogForOutputView::new(
            _FakeChannel::new(
                serde_json::json!(_FakeMessage::new(200, "本文です".to_string(), ())),
                serde_json::Value::Null,
            ),
            (),
        );
        let mut view = self._view();
        let mut msg = _FakeViewMessage::new();
        let mut inter = _FakeInteraction::new(300, msg);
        __xlate_block_on(view.handle_format(inter, "neon"));
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                msg.edits
                    .iter()
                    .map(|__pyv_25| {
                        __XlatePyVal::Dict(
                            __pyv_25
                                .iter()
                                .map(|(__pyk_26, __pyv_27)| {
                                    (
                                        __XlatePyVal::Str(__pyk_26.to_string()),
                                        __xlate_py_from_json(__pyv_27),
                                    )
                                })
                                .collect(),
                        )
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
    }
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut ROOT = std::path::Path::new(
            &std::path::Path::new(&__xlate_abspath(&std::path::PathBuf::from(file!())))
                .parent()
                .map(|__s| __s.to_string_lossy().into_owned())
                .unwrap_or_default(),
        )
        .parent()
        .map(|__s| __s.to_string_lossy().into_owned())
        .unwrap_or_default();
        if !Vec::<String>::new().contains(&ROOT) {
            {
                let _ = 0;
                let _ = ROOT;
            };
        }
        let mut _AGO_DIR = std::path::PathBuf::from(g.__file__)
            .canonicalize()
            .unwrap_or_else(|_| std::path::PathBuf::from(g.__file__).clone())
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .join("assets")
            .join("miq_ago");
        let mut _AGO_PRESENT = _AGO_DIR.is_dir()
            && ((__xlate_glob(&_AGO_DIR, &"ago_*.png", false)
                .iter()
                .cloned()
                .collect::<Vec<_>>())
            .len() as i64)
                == 5;
        let mut _needs_ago_assets = todo!("UNIMPLEMENTED: unittest.skipUnless() is unsupported");
        {
            let __ut_opts = __xlate_parse_test_argv(None, None, None, None);
            let mut __ut_result = __XlateTestResult::new(&__ut_opts);
            for __ut_name in __ut_opts.names.clone() {
                if !__xlate_test_name_known(
                    &__ut_opts,
                    &__ut_name,
                    "tests.test_miq_formats",
                    &[
                        (
                            "MiqRendererTest",
                            &[
                                "test_line_renderer_dataclass_entry",
                                "test_line_renderer_four_entries",
                                "test_line_renderer_long_conversation_fits",
                                "test_line_renderer_single",
                                "test_line_renderer_two_authors_has_green_bubble",
                                "test_manga_renderer",
                                "test_manga_renderer_without_avatar",
                                "test_music_renderer",
                                "test_music_renderer_is_deterministic",
                            ],
                        ),
                        (
                            "MiqFormatPrefsTest",
                            &[
                                "test_default_format_is_random",
                                "test_each_format_roundtrips",
                                "test_format_roundtrip",
                                "test_formats_constant",
                                "test_invalid_format_falls_back_to_default",
                                "test_render_options_include_format",
                            ],
                        ),
                        (
                            "MiqResolveFormatTest",
                            &[
                                "test_concrete_formats_pass_through",
                                "test_invalid_falls_back_to_quote",
                                "test_random_from_prefs_dict",
                                "test_random_never_picks_line_or_random",
                                "test_random_pool_composition",
                            ],
                        ),
                        (
                            "MiqNewRendererTest",
                            &[
                                "test_news_renderer",
                                "test_news_renderer_without_avatar",
                                "test_rpg_renderer",
                                "test_rpg_renderer_without_avatar",
                                "test_xpost_renderer",
                                "test_xpost_renderer_is_deterministic",
                            ],
                        ),
                        (
                            "MiqExtraRendererTest",
                            &[
                                "test_blueprint_renderer",
                                "test_blueprint_renderer_without_avatar",
                                "test_card_renderer",
                                "test_card_renderer_without_avatar",
                                "test_dark_renderer",
                                "test_dark_renderer_without_avatar",
                                "test_date_str_converts_to_jst",
                                "test_neon_renderer",
                                "test_note_renderer",
                                "test_note_renderer_without_avatar",
                                "test_pastel_renderer",
                                "test_pixel_renderer",
                                "test_pixel_renderer_is_deterministic",
                                "test_pop_renderer",
                                "test_renderer_table_covers_all_single_formats",
                                "test_ticket_renderer",
                                "test_ticket_renderer_is_deterministic",
                            ],
                        ),
                        (
                            "MiqMoreFormatsTest",
                            &[
                                "test_fit_vertical_fits_width",
                                "test_glass_renderer",
                                "test_glass_renderer_long_text",
                                "test_glass_renderer_without_avatar",
                                "test_luxury_renderer",
                                "test_luxury_renderer_long_text",
                                "test_luxury_renderer_without_avatar",
                                "test_novel_renderer",
                                "test_novel_renderer_without_avatar",
                                "test_pair_renderer_empty_text_omits_bubble",
                                "test_pair_renderer_single_entry",
                                "test_pair_renderer_two_entries",
                                "test_pair_renderer_uses_latest_two_of_chain",
                                "test_pair_renderer_without_avatar",
                                "test_tate_renderer",
                                "test_tate_renderer_without_avatar",
                                "test_versus_renderer_empty_text_omits_bubble",
                                "test_versus_renderer_single_entry",
                                "test_versus_renderer_two_entries",
                                "test_versus_renderer_uses_latest_two_of_chain",
                                "test_versus_renderer_without_avatar",
                                "test_vertical_columns_newline_breaks_column",
                                "test_vertical_columns_split_into_columns",
                            ],
                        ),
                        (
                            "MiqHiddenVariationTest",
                            &[
                                "test_card_rarities_are_weighted_descending",
                                "test_ticket_palettes_are_weighted_with_standard_first",
                            ],
                        ),
                        (
                            "MiqAgoOverlayTest",
                            &[
                                "test_assets_are_five_transparent_pngs",
                                "test_force_overlay_changes_image",
                                "test_hit_ratio_roughly_matches_rate",
                                "test_no_hit_returns_input_unchanged",
                                "test_rare_rate_is_two_percent",
                            ],
                        ),
                        (
                            "MiqLineMediaTest",
                            &[
                                "test_custom_emoji_segment_renders_inline",
                                "test_has_media_detection",
                                "test_image_only_entry_renders",
                                "test_mixed_conversation_with_media",
                                "test_split_segments_with_and_without_image",
                                "test_sticker_entry_renders_without_bubble",
                                "test_sticker_renderable",
                                "test_unicode_emoji_probe",
                                "test_unicode_emoji_text_renders",
                            ],
                        ),
                        (
                            "MiqLineChainTest",
                            &[
                                "test_chain_cycle_does_not_loop",
                                "test_chain_full_when_short",
                                "test_chain_is_capped_at_four_and_chronological",
                                "test_chain_single_message_without_reference",
                                "test_chain_unresolved_reference_stops_quietly",
                            ],
                        ),
                        (
                            "MiqFontPathRegressionTest",
                            &[
                                "test_ago_dir_resolves_under_repo_assets",
                                "test_asset_fonts_dir_is_bundled_dir",
                                "test_emoji_font_path_prefers_bundled",
                                "test_miq_file_default_is_repo_data_dir",
                                "test_read_file_falls_back_to_stray",
                                "test_repo_font_points_at_existing_file",
                                "test_special_font_path_finds_bundled_dela",
                            ],
                        ),
                        (
                            "MiqBundledOnlyRenderTest",
                            &[
                                "test_available_fonts_are_bundled_and_cover_japanese",
                                "test_pop_renders_body_and_name",
                                "test_quote_renders_japanese",
                                "test_unit_chain_covers_japanese_text",
                            ],
                        ),
                        (
                            "MiqRegenerateDispatchTest",
                            &[
                                "test_chain_refusal_blocks_regeneration",
                                "test_line_dispatches_to_chain_builder",
                                "test_own_message_allowed_even_when_refusing",
                                "test_pair_dispatches_to_chain_builder",
                                "test_random_resolves_into_pool_each_time",
                                "test_refusing_author_blocks_regeneration",
                                "test_regenerate_rereads_requester_prefs",
                                "test_single_format_dispatches_to_build_file",
                                "test_textless_target_rejected_for_single_format",
                                "test_versus_dispatches_to_chain_builder",
                            ],
                        ),
                        (
                            "MiqOutputViewTest",
                            &[
                                "test_can_manage_helper",
                                "test_delete_by_requester",
                                "test_delete_by_target_author",
                                "test_delete_denied_for_third_party",
                                "test_format_change_denied_for_third_party",
                                "test_format_change_edits_message_with_new_file",
                                "test_format_change_failure_keeps_message",
                                "test_format_change_missing_target_keeps_message",
                                "test_select_options_cover_all_formats_within_limit",
                            ],
                        ),
                    ],
                ) {
                    __ut_result.failed_test(&__ut_name, "tests.test_miq_formats");
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqAgoOverlayTest",
                "test_assets_are_five_transparent_pngs",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqAgoOverlayTest",
                "test_force_overlay_changes_image",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqAgoOverlayTest",
                "test_hit_ratio_roughly_matches_rate",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqAgoOverlayTest",
                "test_no_hit_returns_input_unchanged",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqAgoOverlayTest",
                "test_rare_rate_is_two_percent",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqAgoOverlayTest",
                        "test_assets_are_five_transparent_pngs",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_assets_are_five_transparent_pngs (tests.test_miq_formats.MiqAgoOverlayTest.test_assets_are_five_transparent_pngs)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_assets_are_five_transparent_pngs (tests.test_miq_formats.MiqAgoOverlayTest.test_assets_are_five_transparent_pngs)", "tests.test_miq_formats.MiqAgoOverlayTest.test_assets_are_five_transparent_pngs", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqAgoOverlayTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqAgoOverlayTest.test_assets_are_five_transparent_pngs".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_assets_are_five_transparent_pngs();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_assets_are_five_transparent_pngs (tests.test_miq_formats.MiqAgoOverlayTest.test_assets_are_five_transparent_pngs)", "tests.test_miq_formats.MiqAgoOverlayTest.test_assets_are_five_transparent_pngs", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqAgoOverlayTest",
                        "test_force_overlay_changes_image",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_force_overlay_changes_image (tests.test_miq_formats.MiqAgoOverlayTest.test_force_overlay_changes_image)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_force_overlay_changes_image (tests.test_miq_formats.MiqAgoOverlayTest.test_force_overlay_changes_image)", "tests.test_miq_formats.MiqAgoOverlayTest.test_force_overlay_changes_image", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqAgoOverlayTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqAgoOverlayTest.test_force_overlay_changes_image".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_force_overlay_changes_image();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_force_overlay_changes_image (tests.test_miq_formats.MiqAgoOverlayTest.test_force_overlay_changes_image)", "tests.test_miq_formats.MiqAgoOverlayTest.test_force_overlay_changes_image", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqAgoOverlayTest",
                        "test_hit_ratio_roughly_matches_rate",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_hit_ratio_roughly_matches_rate (tests.test_miq_formats.MiqAgoOverlayTest.test_hit_ratio_roughly_matches_rate)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_hit_ratio_roughly_matches_rate (tests.test_miq_formats.MiqAgoOverlayTest.test_hit_ratio_roughly_matches_rate)", "tests.test_miq_formats.MiqAgoOverlayTest.test_hit_ratio_roughly_matches_rate", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqAgoOverlayTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqAgoOverlayTest.test_hit_ratio_roughly_matches_rate".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_hit_ratio_roughly_matches_rate();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_hit_ratio_roughly_matches_rate (tests.test_miq_formats.MiqAgoOverlayTest.test_hit_ratio_roughly_matches_rate)", "tests.test_miq_formats.MiqAgoOverlayTest.test_hit_ratio_roughly_matches_rate", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqAgoOverlayTest",
                        "test_no_hit_returns_input_unchanged",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_no_hit_returns_input_unchanged (tests.test_miq_formats.MiqAgoOverlayTest.test_no_hit_returns_input_unchanged)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_no_hit_returns_input_unchanged (tests.test_miq_formats.MiqAgoOverlayTest.test_no_hit_returns_input_unchanged)", "tests.test_miq_formats.MiqAgoOverlayTest.test_no_hit_returns_input_unchanged", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqAgoOverlayTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqAgoOverlayTest.test_no_hit_returns_input_unchanged".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_no_hit_returns_input_unchanged();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_no_hit_returns_input_unchanged (tests.test_miq_formats.MiqAgoOverlayTest.test_no_hit_returns_input_unchanged)", "tests.test_miq_formats.MiqAgoOverlayTest.test_no_hit_returns_input_unchanged", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqAgoOverlayTest",
                        "test_rare_rate_is_two_percent",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_rare_rate_is_two_percent (tests.test_miq_formats.MiqAgoOverlayTest.test_rare_rate_is_two_percent)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_rare_rate_is_two_percent (tests.test_miq_formats.MiqAgoOverlayTest.test_rare_rate_is_two_percent)", "tests.test_miq_formats.MiqAgoOverlayTest.test_rare_rate_is_two_percent", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqAgoOverlayTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqAgoOverlayTest.test_rare_rate_is_two_percent".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_rare_rate_is_two_percent();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_rare_rate_is_two_percent (tests.test_miq_formats.MiqAgoOverlayTest.test_rare_rate_is_two_percent)", "tests.test_miq_formats.MiqAgoOverlayTest.test_rare_rate_is_two_percent", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqBundledOnlyRenderTest",
                "test_available_fonts_are_bundled_and_cover_japanese",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqBundledOnlyRenderTest",
                "test_pop_renders_body_and_name",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqBundledOnlyRenderTest",
                "test_quote_renders_japanese",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqBundledOnlyRenderTest",
                "test_unit_chain_covers_japanese_text",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqBundledOnlyRenderTest",
                        "test_available_fonts_are_bundled_and_cover_japanese",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_available_fonts_are_bundled_and_cover_japanese (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_available_fonts_are_bundled_and_cover_japanese)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_available_fonts_are_bundled_and_cover_japanese (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_available_fonts_are_bundled_and_cover_japanese)", "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_available_fonts_are_bundled_and_cover_japanese", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqBundledOnlyRenderTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_available_fonts_are_bundled_and_cover_japanese".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_available_fonts_are_bundled_and_cover_japanese();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_available_fonts_are_bundled_and_cover_japanese (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_available_fonts_are_bundled_and_cover_japanese)", "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_available_fonts_are_bundled_and_cover_japanese", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqBundledOnlyRenderTest",
                        "test_pop_renders_body_and_name",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_pop_renders_body_and_name (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_pop_renders_body_and_name)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_pop_renders_body_and_name (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_pop_renders_body_and_name)", "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_pop_renders_body_and_name", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqBundledOnlyRenderTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_pop_renders_body_and_name".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_pop_renders_body_and_name();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_pop_renders_body_and_name (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_pop_renders_body_and_name)", "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_pop_renders_body_and_name", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqBundledOnlyRenderTest",
                        "test_quote_renders_japanese",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_quote_renders_japanese (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_quote_renders_japanese)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_quote_renders_japanese (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_quote_renders_japanese)", "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_quote_renders_japanese", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqBundledOnlyRenderTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_quote_renders_japanese".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_quote_renders_japanese();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_quote_renders_japanese (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_quote_renders_japanese)", "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_quote_renders_japanese", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqBundledOnlyRenderTest",
                        "test_unit_chain_covers_japanese_text",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_unit_chain_covers_japanese_text (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_unit_chain_covers_japanese_text)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_unit_chain_covers_japanese_text (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_unit_chain_covers_japanese_text)", "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_unit_chain_covers_japanese_text", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqBundledOnlyRenderTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_unit_chain_covers_japanese_text".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_unit_chain_covers_japanese_text();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_unit_chain_covers_japanese_text (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_unit_chain_covers_japanese_text)", "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_unit_chain_covers_japanese_text", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_blueprint_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_blueprint_renderer_without_avatar",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_card_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_card_renderer_without_avatar",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_dark_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_dark_renderer_without_avatar",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_date_str_converts_to_jst",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_neon_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_note_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_note_renderer_without_avatar",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_pastel_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_pixel_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_pixel_renderer_is_deterministic",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_pop_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_renderer_table_covers_all_single_formats",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_ticket_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_ticket_renderer_is_deterministic",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_blueprint_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_blueprint_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_blueprint_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_blueprint_renderer();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_blueprint_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_blueprint_renderer_without_avatar",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_blueprint_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer_without_avatar)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_blueprint_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer_without_avatar)", "tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer_without_avatar".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_blueprint_renderer_without_avatar();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_blueprint_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer_without_avatar)", "tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_card_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_card_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_card_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_card_renderer();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_card_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_card_renderer_without_avatar",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_card_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer_without_avatar)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_card_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer_without_avatar)", "tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer_without_avatar".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_card_renderer_without_avatar();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_card_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer_without_avatar)", "tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_dark_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_dark_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_dark_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_dark_renderer();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_dark_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_dark_renderer_without_avatar",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_dark_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer_without_avatar)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_dark_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer_without_avatar)", "tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer_without_avatar".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_dark_renderer_without_avatar();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_dark_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer_without_avatar)", "tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_date_str_converts_to_jst",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_date_str_converts_to_jst (tests.test_miq_formats.MiqExtraRendererTest.test_date_str_converts_to_jst)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_date_str_converts_to_jst (tests.test_miq_formats.MiqExtraRendererTest.test_date_str_converts_to_jst)", "tests.test_miq_formats.MiqExtraRendererTest.test_date_str_converts_to_jst", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_date_str_converts_to_jst".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_date_str_converts_to_jst();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_date_str_converts_to_jst (tests.test_miq_formats.MiqExtraRendererTest.test_date_str_converts_to_jst)", "tests.test_miq_formats.MiqExtraRendererTest.test_date_str_converts_to_jst", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_neon_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_neon_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_neon_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_neon_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_neon_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_neon_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqExtraRendererTest.test_neon_renderer"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_neon_renderer();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_neon_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_neon_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_neon_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_note_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_note_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_note_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_note_renderer();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_note_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_note_renderer_without_avatar",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_note_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer_without_avatar)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_note_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer_without_avatar)", "tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer_without_avatar".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_note_renderer_without_avatar();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_note_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer_without_avatar)", "tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_pastel_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_pastel_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_pastel_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_pastel_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_pastel_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_pastel_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqExtraRendererTest.test_pastel_renderer"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_pastel_renderer();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_pastel_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_pastel_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_pastel_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_pixel_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_pixel_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_pixel_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_pixel_renderer();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_pixel_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_pixel_renderer_is_deterministic",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_pixel_renderer_is_deterministic (tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer_is_deterministic)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_pixel_renderer_is_deterministic (tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer_is_deterministic)", "tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer_is_deterministic", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer_is_deterministic".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_pixel_renderer_is_deterministic();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_pixel_renderer_is_deterministic (tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer_is_deterministic)", "tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer_is_deterministic", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_pop_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_pop_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_pop_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_pop_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_pop_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_pop_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqExtraRendererTest.test_pop_renderer"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_pop_renderer();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_pop_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_pop_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_pop_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_renderer_table_covers_all_single_formats",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_renderer_table_covers_all_single_formats (tests.test_miq_formats.MiqExtraRendererTest.test_renderer_table_covers_all_single_formats)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_renderer_table_covers_all_single_formats (tests.test_miq_formats.MiqExtraRendererTest.test_renderer_table_covers_all_single_formats)", "tests.test_miq_formats.MiqExtraRendererTest.test_renderer_table_covers_all_single_formats", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_renderer_table_covers_all_single_formats".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_renderer_table_covers_all_single_formats();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_renderer_table_covers_all_single_formats (tests.test_miq_formats.MiqExtraRendererTest.test_renderer_table_covers_all_single_formats)", "tests.test_miq_formats.MiqExtraRendererTest.test_renderer_table_covers_all_single_formats", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_ticket_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_ticket_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_ticket_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_ticket_renderer();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_ticket_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_ticket_renderer_is_deterministic",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_ticket_renderer_is_deterministic (tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer_is_deterministic)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_ticket_renderer_is_deterministic (tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer_is_deterministic)", "tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer_is_deterministic", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer_is_deterministic".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_ticket_renderer_is_deterministic();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_ticket_renderer_is_deterministic (tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer_is_deterministic)", "tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer_is_deterministic", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqFontPathRegressionTest",
                "test_ago_dir_resolves_under_repo_assets",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqFontPathRegressionTest",
                "test_asset_fonts_dir_is_bundled_dir",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqFontPathRegressionTest",
                "test_emoji_font_path_prefers_bundled",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqFontPathRegressionTest",
                "test_miq_file_default_is_repo_data_dir",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqFontPathRegressionTest",
                "test_read_file_falls_back_to_stray",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqFontPathRegressionTest",
                "test_repo_font_points_at_existing_file",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqFontPathRegressionTest",
                "test_special_font_path_finds_bundled_dela",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqFontPathRegressionTest",
                        "test_ago_dir_resolves_under_repo_assets",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_ago_dir_resolves_under_repo_assets (tests.test_miq_formats.MiqFontPathRegressionTest.test_ago_dir_resolves_under_repo_assets)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_ago_dir_resolves_under_repo_assets (tests.test_miq_formats.MiqFontPathRegressionTest.test_ago_dir_resolves_under_repo_assets)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_ago_dir_resolves_under_repo_assets", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqFontPathRegressionTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqFontPathRegressionTest.test_ago_dir_resolves_under_repo_assets".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_ago_dir_resolves_under_repo_assets();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_ago_dir_resolves_under_repo_assets (tests.test_miq_formats.MiqFontPathRegressionTest.test_ago_dir_resolves_under_repo_assets)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_ago_dir_resolves_under_repo_assets", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqFontPathRegressionTest",
                        "test_asset_fonts_dir_is_bundled_dir",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_asset_fonts_dir_is_bundled_dir (tests.test_miq_formats.MiqFontPathRegressionTest.test_asset_fonts_dir_is_bundled_dir)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_asset_fonts_dir_is_bundled_dir (tests.test_miq_formats.MiqFontPathRegressionTest.test_asset_fonts_dir_is_bundled_dir)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_asset_fonts_dir_is_bundled_dir", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqFontPathRegressionTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqFontPathRegressionTest.test_asset_fonts_dir_is_bundled_dir".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_asset_fonts_dir_is_bundled_dir();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_asset_fonts_dir_is_bundled_dir (tests.test_miq_formats.MiqFontPathRegressionTest.test_asset_fonts_dir_is_bundled_dir)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_asset_fonts_dir_is_bundled_dir", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqFontPathRegressionTest",
                        "test_emoji_font_path_prefers_bundled",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_emoji_font_path_prefers_bundled (tests.test_miq_formats.MiqFontPathRegressionTest.test_emoji_font_path_prefers_bundled)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_emoji_font_path_prefers_bundled (tests.test_miq_formats.MiqFontPathRegressionTest.test_emoji_font_path_prefers_bundled)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_emoji_font_path_prefers_bundled", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqFontPathRegressionTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqFontPathRegressionTest.test_emoji_font_path_prefers_bundled".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_emoji_font_path_prefers_bundled();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_emoji_font_path_prefers_bundled (tests.test_miq_formats.MiqFontPathRegressionTest.test_emoji_font_path_prefers_bundled)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_emoji_font_path_prefers_bundled", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqFontPathRegressionTest",
                        "test_miq_file_default_is_repo_data_dir",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_miq_file_default_is_repo_data_dir (tests.test_miq_formats.MiqFontPathRegressionTest.test_miq_file_default_is_repo_data_dir)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_miq_file_default_is_repo_data_dir (tests.test_miq_formats.MiqFontPathRegressionTest.test_miq_file_default_is_repo_data_dir)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_miq_file_default_is_repo_data_dir", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqFontPathRegressionTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqFontPathRegressionTest.test_miq_file_default_is_repo_data_dir".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_miq_file_default_is_repo_data_dir();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_miq_file_default_is_repo_data_dir (tests.test_miq_formats.MiqFontPathRegressionTest.test_miq_file_default_is_repo_data_dir)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_miq_file_default_is_repo_data_dir", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqFontPathRegressionTest",
                        "test_read_file_falls_back_to_stray",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_read_file_falls_back_to_stray (tests.test_miq_formats.MiqFontPathRegressionTest.test_read_file_falls_back_to_stray)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_read_file_falls_back_to_stray (tests.test_miq_formats.MiqFontPathRegressionTest.test_read_file_falls_back_to_stray)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_read_file_falls_back_to_stray", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqFontPathRegressionTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqFontPathRegressionTest.test_read_file_falls_back_to_stray".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_read_file_falls_back_to_stray();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_read_file_falls_back_to_stray (tests.test_miq_formats.MiqFontPathRegressionTest.test_read_file_falls_back_to_stray)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_read_file_falls_back_to_stray", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqFontPathRegressionTest",
                        "test_repo_font_points_at_existing_file",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_repo_font_points_at_existing_file (tests.test_miq_formats.MiqFontPathRegressionTest.test_repo_font_points_at_existing_file)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_repo_font_points_at_existing_file (tests.test_miq_formats.MiqFontPathRegressionTest.test_repo_font_points_at_existing_file)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_repo_font_points_at_existing_file", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqFontPathRegressionTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqFontPathRegressionTest.test_repo_font_points_at_existing_file".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_repo_font_points_at_existing_file();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_repo_font_points_at_existing_file (tests.test_miq_formats.MiqFontPathRegressionTest.test_repo_font_points_at_existing_file)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_repo_font_points_at_existing_file", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqFontPathRegressionTest",
                        "test_special_font_path_finds_bundled_dela",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_special_font_path_finds_bundled_dela (tests.test_miq_formats.MiqFontPathRegressionTest.test_special_font_path_finds_bundled_dela)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_special_font_path_finds_bundled_dela (tests.test_miq_formats.MiqFontPathRegressionTest.test_special_font_path_finds_bundled_dela)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_special_font_path_finds_bundled_dela", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqFontPathRegressionTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqFontPathRegressionTest.test_special_font_path_finds_bundled_dela".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_special_font_path_finds_bundled_dela();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_special_font_path_finds_bundled_dela (tests.test_miq_formats.MiqFontPathRegressionTest.test_special_font_path_finds_bundled_dela)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_special_font_path_finds_bundled_dela", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqFormatPrefsTest",
                "test_default_format_is_random",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqFormatPrefsTest",
                "test_each_format_roundtrips",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqFormatPrefsTest",
                "test_format_roundtrip",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqFormatPrefsTest",
                "test_formats_constant",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqFormatPrefsTest",
                "test_invalid_format_falls_back_to_default",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqFormatPrefsTest",
                "test_render_options_include_format",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqFormatPrefsTest",
                        "test_default_format_is_random",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_default_format_is_random (tests.test_miq_formats.MiqFormatPrefsTest.test_default_format_is_random)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_default_format_is_random (tests.test_miq_formats.MiqFormatPrefsTest.test_default_format_is_random)", "tests.test_miq_formats.MiqFormatPrefsTest.test_default_format_is_random", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqFormatPrefsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqFormatPrefsTest.test_default_format_is_random".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_default_format_is_random();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_default_format_is_random (tests.test_miq_formats.MiqFormatPrefsTest.test_default_format_is_random)", "tests.test_miq_formats.MiqFormatPrefsTest.test_default_format_is_random", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqFormatPrefsTest",
                        "test_each_format_roundtrips",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_each_format_roundtrips (tests.test_miq_formats.MiqFormatPrefsTest.test_each_format_roundtrips)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_each_format_roundtrips (tests.test_miq_formats.MiqFormatPrefsTest.test_each_format_roundtrips)", "tests.test_miq_formats.MiqFormatPrefsTest.test_each_format_roundtrips", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqFormatPrefsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqFormatPrefsTest.test_each_format_roundtrips"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_each_format_roundtrips();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_each_format_roundtrips (tests.test_miq_formats.MiqFormatPrefsTest.test_each_format_roundtrips)", "tests.test_miq_formats.MiqFormatPrefsTest.test_each_format_roundtrips", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqFormatPrefsTest",
                        "test_format_roundtrip",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_format_roundtrip (tests.test_miq_formats.MiqFormatPrefsTest.test_format_roundtrip)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_format_roundtrip (tests.test_miq_formats.MiqFormatPrefsTest.test_format_roundtrip)", "tests.test_miq_formats.MiqFormatPrefsTest.test_format_roundtrip", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqFormatPrefsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqFormatPrefsTest.test_format_roundtrip"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_format_roundtrip();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_format_roundtrip (tests.test_miq_formats.MiqFormatPrefsTest.test_format_roundtrip)", "tests.test_miq_formats.MiqFormatPrefsTest.test_format_roundtrip", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqFormatPrefsTest",
                        "test_formats_constant",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_formats_constant (tests.test_miq_formats.MiqFormatPrefsTest.test_formats_constant)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_formats_constant (tests.test_miq_formats.MiqFormatPrefsTest.test_formats_constant)", "tests.test_miq_formats.MiqFormatPrefsTest.test_formats_constant", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqFormatPrefsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqFormatPrefsTest.test_formats_constant"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_formats_constant();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_formats_constant (tests.test_miq_formats.MiqFormatPrefsTest.test_formats_constant)", "tests.test_miq_formats.MiqFormatPrefsTest.test_formats_constant", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqFormatPrefsTest",
                        "test_invalid_format_falls_back_to_default",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_invalid_format_falls_back_to_default (tests.test_miq_formats.MiqFormatPrefsTest.test_invalid_format_falls_back_to_default)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_invalid_format_falls_back_to_default (tests.test_miq_formats.MiqFormatPrefsTest.test_invalid_format_falls_back_to_default)", "tests.test_miq_formats.MiqFormatPrefsTest.test_invalid_format_falls_back_to_default", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqFormatPrefsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqFormatPrefsTest.test_invalid_format_falls_back_to_default".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_invalid_format_falls_back_to_default();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_invalid_format_falls_back_to_default (tests.test_miq_formats.MiqFormatPrefsTest.test_invalid_format_falls_back_to_default)", "tests.test_miq_formats.MiqFormatPrefsTest.test_invalid_format_falls_back_to_default", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqFormatPrefsTest",
                        "test_render_options_include_format",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_render_options_include_format (tests.test_miq_formats.MiqFormatPrefsTest.test_render_options_include_format)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_render_options_include_format (tests.test_miq_formats.MiqFormatPrefsTest.test_render_options_include_format)", "tests.test_miq_formats.MiqFormatPrefsTest.test_render_options_include_format", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqFormatPrefsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqFormatPrefsTest.test_render_options_include_format".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_render_options_include_format();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_render_options_include_format (tests.test_miq_formats.MiqFormatPrefsTest.test_render_options_include_format)", "tests.test_miq_formats.MiqFormatPrefsTest.test_render_options_include_format", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqHiddenVariationTest",
                "test_card_rarities_are_weighted_descending",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqHiddenVariationTest",
                "test_ticket_palettes_are_weighted_with_standard_first",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqHiddenVariationTest",
                        "test_card_rarities_are_weighted_descending",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_card_rarities_are_weighted_descending (tests.test_miq_formats.MiqHiddenVariationTest.test_card_rarities_are_weighted_descending)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_card_rarities_are_weighted_descending (tests.test_miq_formats.MiqHiddenVariationTest.test_card_rarities_are_weighted_descending)", "tests.test_miq_formats.MiqHiddenVariationTest.test_card_rarities_are_weighted_descending", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqHiddenVariationTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqHiddenVariationTest.test_card_rarities_are_weighted_descending".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_card_rarities_are_weighted_descending();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_card_rarities_are_weighted_descending (tests.test_miq_formats.MiqHiddenVariationTest.test_card_rarities_are_weighted_descending)", "tests.test_miq_formats.MiqHiddenVariationTest.test_card_rarities_are_weighted_descending", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqHiddenVariationTest",
                        "test_ticket_palettes_are_weighted_with_standard_first",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_ticket_palettes_are_weighted_with_standard_first (tests.test_miq_formats.MiqHiddenVariationTest.test_ticket_palettes_are_weighted_with_standard_first)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_ticket_palettes_are_weighted_with_standard_first (tests.test_miq_formats.MiqHiddenVariationTest.test_ticket_palettes_are_weighted_with_standard_first)", "tests.test_miq_formats.MiqHiddenVariationTest.test_ticket_palettes_are_weighted_with_standard_first", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqHiddenVariationTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqHiddenVariationTest.test_ticket_palettes_are_weighted_with_standard_first".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_ticket_palettes_are_weighted_with_standard_first();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_ticket_palettes_are_weighted_with_standard_first (tests.test_miq_formats.MiqHiddenVariationTest.test_ticket_palettes_are_weighted_with_standard_first)", "tests.test_miq_formats.MiqHiddenVariationTest.test_ticket_palettes_are_weighted_with_standard_first", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqLineChainTest",
                "test_chain_cycle_does_not_loop",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqLineChainTest",
                "test_chain_full_when_short",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqLineChainTest",
                "test_chain_is_capped_at_four_and_chronological",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqLineChainTest",
                "test_chain_single_message_without_reference",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqLineChainTest",
                "test_chain_unresolved_reference_stops_quietly",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqLineChainTest",
                        "test_chain_cycle_does_not_loop",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_chain_cycle_does_not_loop (tests.test_miq_formats.MiqLineChainTest.test_chain_cycle_does_not_loop)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_chain_cycle_does_not_loop (tests.test_miq_formats.MiqLineChainTest.test_chain_cycle_does_not_loop)", "tests.test_miq_formats.MiqLineChainTest.test_chain_cycle_does_not_loop", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqLineChainTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqLineChainTest.test_chain_cycle_does_not_loop".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_chain_cycle_does_not_loop();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_chain_cycle_does_not_loop (tests.test_miq_formats.MiqLineChainTest.test_chain_cycle_does_not_loop)", "tests.test_miq_formats.MiqLineChainTest.test_chain_cycle_does_not_loop", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqLineChainTest",
                        "test_chain_full_when_short",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_chain_full_when_short (tests.test_miq_formats.MiqLineChainTest.test_chain_full_when_short)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_chain_full_when_short (tests.test_miq_formats.MiqLineChainTest.test_chain_full_when_short)", "tests.test_miq_formats.MiqLineChainTest.test_chain_full_when_short", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqLineChainTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqLineChainTest.test_chain_full_when_short"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_chain_full_when_short();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_chain_full_when_short (tests.test_miq_formats.MiqLineChainTest.test_chain_full_when_short)", "tests.test_miq_formats.MiqLineChainTest.test_chain_full_when_short", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqLineChainTest",
                        "test_chain_is_capped_at_four_and_chronological",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_chain_is_capped_at_four_and_chronological (tests.test_miq_formats.MiqLineChainTest.test_chain_is_capped_at_four_and_chronological)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_chain_is_capped_at_four_and_chronological (tests.test_miq_formats.MiqLineChainTest.test_chain_is_capped_at_four_and_chronological)", "tests.test_miq_formats.MiqLineChainTest.test_chain_is_capped_at_four_and_chronological", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqLineChainTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqLineChainTest.test_chain_is_capped_at_four_and_chronological".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_chain_is_capped_at_four_and_chronological();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_chain_is_capped_at_four_and_chronological (tests.test_miq_formats.MiqLineChainTest.test_chain_is_capped_at_four_and_chronological)", "tests.test_miq_formats.MiqLineChainTest.test_chain_is_capped_at_four_and_chronological", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqLineChainTest",
                        "test_chain_single_message_without_reference",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_chain_single_message_without_reference (tests.test_miq_formats.MiqLineChainTest.test_chain_single_message_without_reference)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_chain_single_message_without_reference (tests.test_miq_formats.MiqLineChainTest.test_chain_single_message_without_reference)", "tests.test_miq_formats.MiqLineChainTest.test_chain_single_message_without_reference", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqLineChainTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqLineChainTest.test_chain_single_message_without_reference".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_chain_single_message_without_reference();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_chain_single_message_without_reference (tests.test_miq_formats.MiqLineChainTest.test_chain_single_message_without_reference)", "tests.test_miq_formats.MiqLineChainTest.test_chain_single_message_without_reference", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqLineChainTest",
                        "test_chain_unresolved_reference_stops_quietly",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_chain_unresolved_reference_stops_quietly (tests.test_miq_formats.MiqLineChainTest.test_chain_unresolved_reference_stops_quietly)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_chain_unresolved_reference_stops_quietly (tests.test_miq_formats.MiqLineChainTest.test_chain_unresolved_reference_stops_quietly)", "tests.test_miq_formats.MiqLineChainTest.test_chain_unresolved_reference_stops_quietly", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqLineChainTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqLineChainTest.test_chain_unresolved_reference_stops_quietly".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_chain_unresolved_reference_stops_quietly();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_chain_unresolved_reference_stops_quietly (tests.test_miq_formats.MiqLineChainTest.test_chain_unresolved_reference_stops_quietly)", "tests.test_miq_formats.MiqLineChainTest.test_chain_unresolved_reference_stops_quietly", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqLineMediaTest",
                "test_custom_emoji_segment_renders_inline",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqLineMediaTest",
                "test_has_media_detection",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqLineMediaTest",
                "test_image_only_entry_renders",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqLineMediaTest",
                "test_mixed_conversation_with_media",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqLineMediaTest",
                "test_split_segments_with_and_without_image",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqLineMediaTest",
                "test_sticker_entry_renders_without_bubble",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqLineMediaTest",
                "test_sticker_renderable",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqLineMediaTest",
                "test_unicode_emoji_probe",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqLineMediaTest",
                "test_unicode_emoji_text_renders",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqLineMediaTest",
                        "test_custom_emoji_segment_renders_inline",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_custom_emoji_segment_renders_inline (tests.test_miq_formats.MiqLineMediaTest.test_custom_emoji_segment_renders_inline)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_custom_emoji_segment_renders_inline (tests.test_miq_formats.MiqLineMediaTest.test_custom_emoji_segment_renders_inline)", "tests.test_miq_formats.MiqLineMediaTest.test_custom_emoji_segment_renders_inline", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqLineMediaTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqLineMediaTest.test_custom_emoji_segment_renders_inline".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_custom_emoji_segment_renders_inline();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_custom_emoji_segment_renders_inline (tests.test_miq_formats.MiqLineMediaTest.test_custom_emoji_segment_renders_inline)", "tests.test_miq_formats.MiqLineMediaTest.test_custom_emoji_segment_renders_inline", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqLineMediaTest",
                        "test_has_media_detection",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_has_media_detection (tests.test_miq_formats.MiqLineMediaTest.test_has_media_detection)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_has_media_detection (tests.test_miq_formats.MiqLineMediaTest.test_has_media_detection)", "tests.test_miq_formats.MiqLineMediaTest.test_has_media_detection", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqLineMediaTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqLineMediaTest.test_has_media_detection"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_has_media_detection();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_has_media_detection (tests.test_miq_formats.MiqLineMediaTest.test_has_media_detection)", "tests.test_miq_formats.MiqLineMediaTest.test_has_media_detection", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqLineMediaTest",
                        "test_image_only_entry_renders",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_image_only_entry_renders (tests.test_miq_formats.MiqLineMediaTest.test_image_only_entry_renders)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_image_only_entry_renders (tests.test_miq_formats.MiqLineMediaTest.test_image_only_entry_renders)", "tests.test_miq_formats.MiqLineMediaTest.test_image_only_entry_renders", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqLineMediaTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqLineMediaTest.test_image_only_entry_renders"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_image_only_entry_renders();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_image_only_entry_renders (tests.test_miq_formats.MiqLineMediaTest.test_image_only_entry_renders)", "tests.test_miq_formats.MiqLineMediaTest.test_image_only_entry_renders", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqLineMediaTest",
                        "test_mixed_conversation_with_media",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_mixed_conversation_with_media (tests.test_miq_formats.MiqLineMediaTest.test_mixed_conversation_with_media)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_mixed_conversation_with_media (tests.test_miq_formats.MiqLineMediaTest.test_mixed_conversation_with_media)", "tests.test_miq_formats.MiqLineMediaTest.test_mixed_conversation_with_media", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqLineMediaTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqLineMediaTest.test_mixed_conversation_with_media".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_mixed_conversation_with_media();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_mixed_conversation_with_media (tests.test_miq_formats.MiqLineMediaTest.test_mixed_conversation_with_media)", "tests.test_miq_formats.MiqLineMediaTest.test_mixed_conversation_with_media", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqLineMediaTest",
                        "test_split_segments_with_and_without_image",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_split_segments_with_and_without_image (tests.test_miq_formats.MiqLineMediaTest.test_split_segments_with_and_without_image)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_split_segments_with_and_without_image (tests.test_miq_formats.MiqLineMediaTest.test_split_segments_with_and_without_image)", "tests.test_miq_formats.MiqLineMediaTest.test_split_segments_with_and_without_image", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqLineMediaTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqLineMediaTest.test_split_segments_with_and_without_image".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_split_segments_with_and_without_image();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_split_segments_with_and_without_image (tests.test_miq_formats.MiqLineMediaTest.test_split_segments_with_and_without_image)", "tests.test_miq_formats.MiqLineMediaTest.test_split_segments_with_and_without_image", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqLineMediaTest",
                        "test_sticker_entry_renders_without_bubble",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_sticker_entry_renders_without_bubble (tests.test_miq_formats.MiqLineMediaTest.test_sticker_entry_renders_without_bubble)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_sticker_entry_renders_without_bubble (tests.test_miq_formats.MiqLineMediaTest.test_sticker_entry_renders_without_bubble)", "tests.test_miq_formats.MiqLineMediaTest.test_sticker_entry_renders_without_bubble", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqLineMediaTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqLineMediaTest.test_sticker_entry_renders_without_bubble".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_sticker_entry_renders_without_bubble();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_sticker_entry_renders_without_bubble (tests.test_miq_formats.MiqLineMediaTest.test_sticker_entry_renders_without_bubble)", "tests.test_miq_formats.MiqLineMediaTest.test_sticker_entry_renders_without_bubble", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqLineMediaTest",
                        "test_sticker_renderable",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_sticker_renderable (tests.test_miq_formats.MiqLineMediaTest.test_sticker_renderable)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_sticker_renderable (tests.test_miq_formats.MiqLineMediaTest.test_sticker_renderable)", "tests.test_miq_formats.MiqLineMediaTest.test_sticker_renderable", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqLineMediaTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqLineMediaTest.test_sticker_renderable"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_sticker_renderable();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_sticker_renderable (tests.test_miq_formats.MiqLineMediaTest.test_sticker_renderable)", "tests.test_miq_formats.MiqLineMediaTest.test_sticker_renderable", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqLineMediaTest",
                        "test_unicode_emoji_probe",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_unicode_emoji_probe (tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_probe)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_unicode_emoji_probe (tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_probe)", "tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_probe", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqLineMediaTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_probe"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_unicode_emoji_probe();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_unicode_emoji_probe (tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_probe)", "tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_probe", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqLineMediaTest",
                        "test_unicode_emoji_text_renders",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_unicode_emoji_text_renders (tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_text_renders)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_unicode_emoji_text_renders (tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_text_renders)", "tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_text_renders", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqLineMediaTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_text_renders".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_unicode_emoji_text_renders();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_unicode_emoji_text_renders (tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_text_renders)", "tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_text_renders", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_fit_vertical_fits_width",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_glass_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_glass_renderer_long_text",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_glass_renderer_without_avatar",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_luxury_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_luxury_renderer_long_text",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_luxury_renderer_without_avatar",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_novel_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_novel_renderer_without_avatar",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_pair_renderer_empty_text_omits_bubble",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_pair_renderer_single_entry",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_pair_renderer_two_entries",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_pair_renderer_uses_latest_two_of_chain",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_pair_renderer_without_avatar",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_tate_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_tate_renderer_without_avatar",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_versus_renderer_empty_text_omits_bubble",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_versus_renderer_single_entry",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_versus_renderer_two_entries",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_versus_renderer_uses_latest_two_of_chain",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_versus_renderer_without_avatar",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_vertical_columns_newline_breaks_column",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_vertical_columns_split_into_columns",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_fit_vertical_fits_width",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_fit_vertical_fits_width (tests.test_miq_formats.MiqMoreFormatsTest.test_fit_vertical_fits_width)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_fit_vertical_fits_width (tests.test_miq_formats.MiqMoreFormatsTest.test_fit_vertical_fits_width)", "tests.test_miq_formats.MiqMoreFormatsTest.test_fit_vertical_fits_width", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_fit_vertical_fits_width".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_fit_vertical_fits_width();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_fit_vertical_fits_width (tests.test_miq_formats.MiqMoreFormatsTest.test_fit_vertical_fits_width)", "tests.test_miq_formats.MiqMoreFormatsTest.test_fit_vertical_fits_width", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_glass_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_glass_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_glass_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer)", "tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_glass_renderer();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_glass_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer)", "tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_glass_renderer_long_text",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_glass_renderer_long_text (tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_long_text)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_glass_renderer_long_text (tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_long_text)", "tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_long_text", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_long_text".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_glass_renderer_long_text();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_glass_renderer_long_text (tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_long_text)", "tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_long_text", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_glass_renderer_without_avatar",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_glass_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_without_avatar)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_glass_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_without_avatar".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_glass_renderer_without_avatar();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_glass_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_luxury_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_luxury_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_luxury_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer)", "tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_luxury_renderer();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_luxury_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer)", "tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_luxury_renderer_long_text",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_luxury_renderer_long_text (tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_long_text)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_luxury_renderer_long_text (tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_long_text)", "tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_long_text", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_long_text".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_luxury_renderer_long_text();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_luxury_renderer_long_text (tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_long_text)", "tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_long_text", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_luxury_renderer_without_avatar",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_luxury_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_without_avatar)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_luxury_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_without_avatar".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_luxury_renderer_without_avatar();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_luxury_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_novel_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_novel_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_novel_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer)", "tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_novel_renderer();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_novel_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer)", "tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_novel_renderer_without_avatar",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_novel_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer_without_avatar)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_novel_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer_without_avatar".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_novel_renderer_without_avatar();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_novel_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_pair_renderer_empty_text_omits_bubble",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_pair_renderer_empty_text_omits_bubble (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_empty_text_omits_bubble)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_pair_renderer_empty_text_omits_bubble (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_empty_text_omits_bubble)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_empty_text_omits_bubble", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_empty_text_omits_bubble".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_pair_renderer_empty_text_omits_bubble();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_pair_renderer_empty_text_omits_bubble (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_empty_text_omits_bubble)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_empty_text_omits_bubble", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_pair_renderer_single_entry",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_pair_renderer_single_entry (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_single_entry)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_pair_renderer_single_entry (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_single_entry)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_single_entry", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_single_entry".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_pair_renderer_single_entry();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_pair_renderer_single_entry (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_single_entry)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_single_entry", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_pair_renderer_two_entries",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_pair_renderer_two_entries (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_two_entries)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_pair_renderer_two_entries (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_two_entries)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_two_entries", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_two_entries".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_pair_renderer_two_entries();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_pair_renderer_two_entries (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_two_entries)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_two_entries", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_pair_renderer_uses_latest_two_of_chain",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_pair_renderer_uses_latest_two_of_chain (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_uses_latest_two_of_chain)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_pair_renderer_uses_latest_two_of_chain (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_uses_latest_two_of_chain)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_uses_latest_two_of_chain", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_uses_latest_two_of_chain".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_pair_renderer_uses_latest_two_of_chain();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_pair_renderer_uses_latest_two_of_chain (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_uses_latest_two_of_chain)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_uses_latest_two_of_chain", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_pair_renderer_without_avatar",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_pair_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_without_avatar)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_pair_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_without_avatar".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_pair_renderer_without_avatar();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_pair_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_tate_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_tate_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_tate_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer)", "tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_tate_renderer();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_tate_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer)", "tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_tate_renderer_without_avatar",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_tate_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer_without_avatar)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_tate_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer_without_avatar".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_tate_renderer_without_avatar();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_tate_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_versus_renderer_empty_text_omits_bubble",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_versus_renderer_empty_text_omits_bubble (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_empty_text_omits_bubble)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_versus_renderer_empty_text_omits_bubble (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_empty_text_omits_bubble)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_empty_text_omits_bubble", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_empty_text_omits_bubble".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_versus_renderer_empty_text_omits_bubble();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_versus_renderer_empty_text_omits_bubble (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_empty_text_omits_bubble)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_empty_text_omits_bubble", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_versus_renderer_single_entry",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_versus_renderer_single_entry (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_single_entry)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_versus_renderer_single_entry (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_single_entry)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_single_entry", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_single_entry".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_versus_renderer_single_entry();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_versus_renderer_single_entry (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_single_entry)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_single_entry", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_versus_renderer_two_entries",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_versus_renderer_two_entries (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_two_entries)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_versus_renderer_two_entries (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_two_entries)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_two_entries", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_two_entries".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_versus_renderer_two_entries();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_versus_renderer_two_entries (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_two_entries)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_two_entries", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_versus_renderer_uses_latest_two_of_chain",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_versus_renderer_uses_latest_two_of_chain (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_uses_latest_two_of_chain)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_versus_renderer_uses_latest_two_of_chain (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_uses_latest_two_of_chain)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_uses_latest_two_of_chain", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_uses_latest_two_of_chain".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_versus_renderer_uses_latest_two_of_chain();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_versus_renderer_uses_latest_two_of_chain (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_uses_latest_two_of_chain)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_uses_latest_two_of_chain", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_versus_renderer_without_avatar",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_versus_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_without_avatar)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_versus_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_without_avatar".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_versus_renderer_without_avatar();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_versus_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_vertical_columns_newline_breaks_column",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_vertical_columns_newline_breaks_column (tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_newline_breaks_column)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_vertical_columns_newline_breaks_column (tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_newline_breaks_column)", "tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_newline_breaks_column", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_newline_breaks_column".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_vertical_columns_newline_breaks_column();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_vertical_columns_newline_breaks_column (tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_newline_breaks_column)", "tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_newline_breaks_column", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_vertical_columns_split_into_columns",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_vertical_columns_split_into_columns (tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_split_into_columns)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_vertical_columns_split_into_columns (tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_split_into_columns)", "tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_split_into_columns", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_split_into_columns".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_vertical_columns_split_into_columns();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_vertical_columns_split_into_columns (tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_split_into_columns)", "tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_split_into_columns", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqNewRendererTest",
                "test_news_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqNewRendererTest",
                "test_news_renderer_without_avatar",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqNewRendererTest",
                "test_rpg_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqNewRendererTest",
                "test_rpg_renderer_without_avatar",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqNewRendererTest",
                "test_xpost_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqNewRendererTest",
                "test_xpost_renderer_is_deterministic",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqNewRendererTest",
                        "test_news_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_news_renderer (tests.test_miq_formats.MiqNewRendererTest.test_news_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_news_renderer (tests.test_miq_formats.MiqNewRendererTest.test_news_renderer)", "tests.test_miq_formats.MiqNewRendererTest.test_news_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqNewRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqNewRendererTest.test_news_renderer"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_news_renderer();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_news_renderer (tests.test_miq_formats.MiqNewRendererTest.test_news_renderer)", "tests.test_miq_formats.MiqNewRendererTest.test_news_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqNewRendererTest",
                        "test_news_renderer_without_avatar",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_news_renderer_without_avatar (tests.test_miq_formats.MiqNewRendererTest.test_news_renderer_without_avatar)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_news_renderer_without_avatar (tests.test_miq_formats.MiqNewRendererTest.test_news_renderer_without_avatar)", "tests.test_miq_formats.MiqNewRendererTest.test_news_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqNewRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqNewRendererTest.test_news_renderer_without_avatar".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_news_renderer_without_avatar();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_news_renderer_without_avatar (tests.test_miq_formats.MiqNewRendererTest.test_news_renderer_without_avatar)", "tests.test_miq_formats.MiqNewRendererTest.test_news_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqNewRendererTest",
                        "test_rpg_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_rpg_renderer (tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_rpg_renderer (tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer)", "tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqNewRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_rpg_renderer();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_rpg_renderer (tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer)", "tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqNewRendererTest",
                        "test_rpg_renderer_without_avatar",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_rpg_renderer_without_avatar (tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer_without_avatar)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_rpg_renderer_without_avatar (tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer_without_avatar)", "tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqNewRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer_without_avatar".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_rpg_renderer_without_avatar();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_rpg_renderer_without_avatar (tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer_without_avatar)", "tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqNewRendererTest",
                        "test_xpost_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_xpost_renderer (tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_xpost_renderer (tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer)", "tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqNewRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_xpost_renderer();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_xpost_renderer (tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer)", "tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqNewRendererTest",
                        "test_xpost_renderer_is_deterministic",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_xpost_renderer_is_deterministic (tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer_is_deterministic)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_xpost_renderer_is_deterministic (tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer_is_deterministic)", "tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer_is_deterministic", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqNewRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer_is_deterministic".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_xpost_renderer_is_deterministic();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_xpost_renderer_is_deterministic (tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer_is_deterministic)", "tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer_is_deterministic", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqOutputViewTest",
                "test_can_manage_helper",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqOutputViewTest",
                "test_delete_by_requester",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqOutputViewTest",
                "test_delete_by_target_author",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqOutputViewTest",
                "test_delete_denied_for_third_party",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqOutputViewTest",
                "test_format_change_denied_for_third_party",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqOutputViewTest",
                "test_format_change_edits_message_with_new_file",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqOutputViewTest",
                "test_format_change_failure_keeps_message",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqOutputViewTest",
                "test_format_change_missing_target_keeps_message",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqOutputViewTest",
                "test_select_options_cover_all_formats_within_limit",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqOutputViewTest",
                        "test_can_manage_helper",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_can_manage_helper (tests.test_miq_formats.MiqOutputViewTest.test_can_manage_helper)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_can_manage_helper (tests.test_miq_formats.MiqOutputViewTest.test_can_manage_helper)", "tests.test_miq_formats.MiqOutputViewTest.test_can_manage_helper", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqOutputViewTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqOutputViewTest.test_can_manage_helper"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_can_manage_helper();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_can_manage_helper (tests.test_miq_formats.MiqOutputViewTest.test_can_manage_helper)", "tests.test_miq_formats.MiqOutputViewTest.test_can_manage_helper", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqOutputViewTest",
                        "test_delete_by_requester",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_delete_by_requester (tests.test_miq_formats.MiqOutputViewTest.test_delete_by_requester)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_delete_by_requester (tests.test_miq_formats.MiqOutputViewTest.test_delete_by_requester)", "tests.test_miq_formats.MiqOutputViewTest.test_delete_by_requester", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqOutputViewTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqOutputViewTest.test_delete_by_requester"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_delete_by_requester();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_delete_by_requester (tests.test_miq_formats.MiqOutputViewTest.test_delete_by_requester)", "tests.test_miq_formats.MiqOutputViewTest.test_delete_by_requester", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqOutputViewTest",
                        "test_delete_by_target_author",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_delete_by_target_author (tests.test_miq_formats.MiqOutputViewTest.test_delete_by_target_author)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_delete_by_target_author (tests.test_miq_formats.MiqOutputViewTest.test_delete_by_target_author)", "tests.test_miq_formats.MiqOutputViewTest.test_delete_by_target_author", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqOutputViewTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqOutputViewTest.test_delete_by_target_author"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_delete_by_target_author();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_delete_by_target_author (tests.test_miq_formats.MiqOutputViewTest.test_delete_by_target_author)", "tests.test_miq_formats.MiqOutputViewTest.test_delete_by_target_author", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqOutputViewTest",
                        "test_delete_denied_for_third_party",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_delete_denied_for_third_party (tests.test_miq_formats.MiqOutputViewTest.test_delete_denied_for_third_party)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_delete_denied_for_third_party (tests.test_miq_formats.MiqOutputViewTest.test_delete_denied_for_third_party)", "tests.test_miq_formats.MiqOutputViewTest.test_delete_denied_for_third_party", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqOutputViewTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqOutputViewTest.test_delete_denied_for_third_party".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_delete_denied_for_third_party();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_delete_denied_for_third_party (tests.test_miq_formats.MiqOutputViewTest.test_delete_denied_for_third_party)", "tests.test_miq_formats.MiqOutputViewTest.test_delete_denied_for_third_party", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqOutputViewTest",
                        "test_format_change_denied_for_third_party",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_format_change_denied_for_third_party (tests.test_miq_formats.MiqOutputViewTest.test_format_change_denied_for_third_party)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_format_change_denied_for_third_party (tests.test_miq_formats.MiqOutputViewTest.test_format_change_denied_for_third_party)", "tests.test_miq_formats.MiqOutputViewTest.test_format_change_denied_for_third_party", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqOutputViewTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqOutputViewTest.test_format_change_denied_for_third_party".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_format_change_denied_for_third_party();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_format_change_denied_for_third_party (tests.test_miq_formats.MiqOutputViewTest.test_format_change_denied_for_third_party)", "tests.test_miq_formats.MiqOutputViewTest.test_format_change_denied_for_third_party", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqOutputViewTest",
                        "test_format_change_edits_message_with_new_file",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_format_change_edits_message_with_new_file (tests.test_miq_formats.MiqOutputViewTest.test_format_change_edits_message_with_new_file)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_format_change_edits_message_with_new_file (tests.test_miq_formats.MiqOutputViewTest.test_format_change_edits_message_with_new_file)", "tests.test_miq_formats.MiqOutputViewTest.test_format_change_edits_message_with_new_file", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqOutputViewTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqOutputViewTest.test_format_change_edits_message_with_new_file".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_format_change_edits_message_with_new_file();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_format_change_edits_message_with_new_file (tests.test_miq_formats.MiqOutputViewTest.test_format_change_edits_message_with_new_file)", "tests.test_miq_formats.MiqOutputViewTest.test_format_change_edits_message_with_new_file", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqOutputViewTest",
                        "test_format_change_failure_keeps_message",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_format_change_failure_keeps_message (tests.test_miq_formats.MiqOutputViewTest.test_format_change_failure_keeps_message)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_format_change_failure_keeps_message (tests.test_miq_formats.MiqOutputViewTest.test_format_change_failure_keeps_message)", "tests.test_miq_formats.MiqOutputViewTest.test_format_change_failure_keeps_message", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqOutputViewTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqOutputViewTest.test_format_change_failure_keeps_message".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_format_change_failure_keeps_message();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_format_change_failure_keeps_message (tests.test_miq_formats.MiqOutputViewTest.test_format_change_failure_keeps_message)", "tests.test_miq_formats.MiqOutputViewTest.test_format_change_failure_keeps_message", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqOutputViewTest",
                        "test_format_change_missing_target_keeps_message",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_format_change_missing_target_keeps_message (tests.test_miq_formats.MiqOutputViewTest.test_format_change_missing_target_keeps_message)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_format_change_missing_target_keeps_message (tests.test_miq_formats.MiqOutputViewTest.test_format_change_missing_target_keeps_message)", "tests.test_miq_formats.MiqOutputViewTest.test_format_change_missing_target_keeps_message", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqOutputViewTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqOutputViewTest.test_format_change_missing_target_keeps_message".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_format_change_missing_target_keeps_message();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_format_change_missing_target_keeps_message (tests.test_miq_formats.MiqOutputViewTest.test_format_change_missing_target_keeps_message)", "tests.test_miq_formats.MiqOutputViewTest.test_format_change_missing_target_keeps_message", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqOutputViewTest",
                        "test_select_options_cover_all_formats_within_limit",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_select_options_cover_all_formats_within_limit (tests.test_miq_formats.MiqOutputViewTest.test_select_options_cover_all_formats_within_limit)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_select_options_cover_all_formats_within_limit (tests.test_miq_formats.MiqOutputViewTest.test_select_options_cover_all_formats_within_limit)", "tests.test_miq_formats.MiqOutputViewTest.test_select_options_cover_all_formats_within_limit", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqOutputViewTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqOutputViewTest.test_select_options_cover_all_formats_within_limit".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_select_options_cover_all_formats_within_limit();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_select_options_cover_all_formats_within_limit (tests.test_miq_formats.MiqOutputViewTest.test_select_options_cover_all_formats_within_limit)", "tests.test_miq_formats.MiqOutputViewTest.test_select_options_cover_all_formats_within_limit", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRegenerateDispatchTest",
                "test_chain_refusal_blocks_regeneration",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRegenerateDispatchTest",
                "test_line_dispatches_to_chain_builder",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRegenerateDispatchTest",
                "test_own_message_allowed_even_when_refusing",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRegenerateDispatchTest",
                "test_pair_dispatches_to_chain_builder",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRegenerateDispatchTest",
                "test_random_resolves_into_pool_each_time",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRegenerateDispatchTest",
                "test_refusing_author_blocks_regeneration",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRegenerateDispatchTest",
                "test_regenerate_rereads_requester_prefs",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRegenerateDispatchTest",
                "test_single_format_dispatches_to_build_file",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRegenerateDispatchTest",
                "test_textless_target_rejected_for_single_format",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRegenerateDispatchTest",
                "test_versus_dispatches_to_chain_builder",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRegenerateDispatchTest",
                        "test_chain_refusal_blocks_regeneration",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_chain_refusal_blocks_regeneration (tests.test_miq_formats.MiqRegenerateDispatchTest.test_chain_refusal_blocks_regeneration)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_chain_refusal_blocks_regeneration (tests.test_miq_formats.MiqRegenerateDispatchTest.test_chain_refusal_blocks_regeneration)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_chain_refusal_blocks_regeneration", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRegenerateDispatchTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_chain_refusal_blocks_regeneration".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_chain_refusal_blocks_regeneration();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_chain_refusal_blocks_regeneration (tests.test_miq_formats.MiqRegenerateDispatchTest.test_chain_refusal_blocks_regeneration)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_chain_refusal_blocks_regeneration", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRegenerateDispatchTest",
                        "test_line_dispatches_to_chain_builder",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_line_dispatches_to_chain_builder (tests.test_miq_formats.MiqRegenerateDispatchTest.test_line_dispatches_to_chain_builder)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_line_dispatches_to_chain_builder (tests.test_miq_formats.MiqRegenerateDispatchTest.test_line_dispatches_to_chain_builder)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_line_dispatches_to_chain_builder", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRegenerateDispatchTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_line_dispatches_to_chain_builder".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_line_dispatches_to_chain_builder();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_line_dispatches_to_chain_builder (tests.test_miq_formats.MiqRegenerateDispatchTest.test_line_dispatches_to_chain_builder)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_line_dispatches_to_chain_builder", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRegenerateDispatchTest",
                        "test_own_message_allowed_even_when_refusing",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_own_message_allowed_even_when_refusing (tests.test_miq_formats.MiqRegenerateDispatchTest.test_own_message_allowed_even_when_refusing)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_own_message_allowed_even_when_refusing (tests.test_miq_formats.MiqRegenerateDispatchTest.test_own_message_allowed_even_when_refusing)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_own_message_allowed_even_when_refusing", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRegenerateDispatchTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_own_message_allowed_even_when_refusing".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_own_message_allowed_even_when_refusing();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_own_message_allowed_even_when_refusing (tests.test_miq_formats.MiqRegenerateDispatchTest.test_own_message_allowed_even_when_refusing)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_own_message_allowed_even_when_refusing", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRegenerateDispatchTest",
                        "test_pair_dispatches_to_chain_builder",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_pair_dispatches_to_chain_builder (tests.test_miq_formats.MiqRegenerateDispatchTest.test_pair_dispatches_to_chain_builder)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_pair_dispatches_to_chain_builder (tests.test_miq_formats.MiqRegenerateDispatchTest.test_pair_dispatches_to_chain_builder)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_pair_dispatches_to_chain_builder", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRegenerateDispatchTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_pair_dispatches_to_chain_builder".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_pair_dispatches_to_chain_builder();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_pair_dispatches_to_chain_builder (tests.test_miq_formats.MiqRegenerateDispatchTest.test_pair_dispatches_to_chain_builder)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_pair_dispatches_to_chain_builder", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRegenerateDispatchTest",
                        "test_random_resolves_into_pool_each_time",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_random_resolves_into_pool_each_time (tests.test_miq_formats.MiqRegenerateDispatchTest.test_random_resolves_into_pool_each_time)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_random_resolves_into_pool_each_time (tests.test_miq_formats.MiqRegenerateDispatchTest.test_random_resolves_into_pool_each_time)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_random_resolves_into_pool_each_time", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRegenerateDispatchTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_random_resolves_into_pool_each_time".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_random_resolves_into_pool_each_time();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_random_resolves_into_pool_each_time (tests.test_miq_formats.MiqRegenerateDispatchTest.test_random_resolves_into_pool_each_time)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_random_resolves_into_pool_each_time", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRegenerateDispatchTest",
                        "test_refusing_author_blocks_regeneration",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_refusing_author_blocks_regeneration (tests.test_miq_formats.MiqRegenerateDispatchTest.test_refusing_author_blocks_regeneration)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_refusing_author_blocks_regeneration (tests.test_miq_formats.MiqRegenerateDispatchTest.test_refusing_author_blocks_regeneration)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_refusing_author_blocks_regeneration", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRegenerateDispatchTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_refusing_author_blocks_regeneration".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_refusing_author_blocks_regeneration();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_refusing_author_blocks_regeneration (tests.test_miq_formats.MiqRegenerateDispatchTest.test_refusing_author_blocks_regeneration)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_refusing_author_blocks_regeneration", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRegenerateDispatchTest",
                        "test_regenerate_rereads_requester_prefs",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_regenerate_rereads_requester_prefs (tests.test_miq_formats.MiqRegenerateDispatchTest.test_regenerate_rereads_requester_prefs)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_regenerate_rereads_requester_prefs (tests.test_miq_formats.MiqRegenerateDispatchTest.test_regenerate_rereads_requester_prefs)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_regenerate_rereads_requester_prefs", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRegenerateDispatchTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_regenerate_rereads_requester_prefs".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_regenerate_rereads_requester_prefs();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_regenerate_rereads_requester_prefs (tests.test_miq_formats.MiqRegenerateDispatchTest.test_regenerate_rereads_requester_prefs)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_regenerate_rereads_requester_prefs", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRegenerateDispatchTest",
                        "test_single_format_dispatches_to_build_file",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_single_format_dispatches_to_build_file (tests.test_miq_formats.MiqRegenerateDispatchTest.test_single_format_dispatches_to_build_file)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_single_format_dispatches_to_build_file (tests.test_miq_formats.MiqRegenerateDispatchTest.test_single_format_dispatches_to_build_file)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_single_format_dispatches_to_build_file", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRegenerateDispatchTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_single_format_dispatches_to_build_file".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_single_format_dispatches_to_build_file();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_single_format_dispatches_to_build_file (tests.test_miq_formats.MiqRegenerateDispatchTest.test_single_format_dispatches_to_build_file)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_single_format_dispatches_to_build_file", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRegenerateDispatchTest",
                        "test_textless_target_rejected_for_single_format",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_textless_target_rejected_for_single_format (tests.test_miq_formats.MiqRegenerateDispatchTest.test_textless_target_rejected_for_single_format)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_textless_target_rejected_for_single_format (tests.test_miq_formats.MiqRegenerateDispatchTest.test_textless_target_rejected_for_single_format)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_textless_target_rejected_for_single_format", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRegenerateDispatchTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_textless_target_rejected_for_single_format".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_textless_target_rejected_for_single_format();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_textless_target_rejected_for_single_format (tests.test_miq_formats.MiqRegenerateDispatchTest.test_textless_target_rejected_for_single_format)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_textless_target_rejected_for_single_format", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRegenerateDispatchTest",
                        "test_versus_dispatches_to_chain_builder",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_versus_dispatches_to_chain_builder (tests.test_miq_formats.MiqRegenerateDispatchTest.test_versus_dispatches_to_chain_builder)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_versus_dispatches_to_chain_builder (tests.test_miq_formats.MiqRegenerateDispatchTest.test_versus_dispatches_to_chain_builder)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_versus_dispatches_to_chain_builder", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRegenerateDispatchTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_versus_dispatches_to_chain_builder".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_versus_dispatches_to_chain_builder();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_versus_dispatches_to_chain_builder (tests.test_miq_formats.MiqRegenerateDispatchTest.test_versus_dispatches_to_chain_builder)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_versus_dispatches_to_chain_builder", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRendererTest",
                "test_line_renderer_dataclass_entry",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRendererTest",
                "test_line_renderer_four_entries",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRendererTest",
                "test_line_renderer_long_conversation_fits",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRendererTest",
                "test_line_renderer_single",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRendererTest",
                "test_line_renderer_two_authors_has_green_bubble",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRendererTest",
                "test_manga_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRendererTest",
                "test_manga_renderer_without_avatar",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRendererTest",
                "test_music_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRendererTest",
                "test_music_renderer_is_deterministic",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRendererTest",
                        "test_line_renderer_dataclass_entry",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_line_renderer_dataclass_entry (tests.test_miq_formats.MiqRendererTest.test_line_renderer_dataclass_entry)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_line_renderer_dataclass_entry (tests.test_miq_formats.MiqRendererTest.test_line_renderer_dataclass_entry)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_dataclass_entry", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRendererTest.test_line_renderer_dataclass_entry".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_line_renderer_dataclass_entry();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_line_renderer_dataclass_entry (tests.test_miq_formats.MiqRendererTest.test_line_renderer_dataclass_entry)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_dataclass_entry", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRendererTest",
                        "test_line_renderer_four_entries",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_line_renderer_four_entries (tests.test_miq_formats.MiqRendererTest.test_line_renderer_four_entries)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_line_renderer_four_entries (tests.test_miq_formats.MiqRendererTest.test_line_renderer_four_entries)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_four_entries", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRendererTest.test_line_renderer_four_entries".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_line_renderer_four_entries();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_line_renderer_four_entries (tests.test_miq_formats.MiqRendererTest.test_line_renderer_four_entries)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_four_entries", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRendererTest",
                        "test_line_renderer_long_conversation_fits",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_line_renderer_long_conversation_fits (tests.test_miq_formats.MiqRendererTest.test_line_renderer_long_conversation_fits)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_line_renderer_long_conversation_fits (tests.test_miq_formats.MiqRendererTest.test_line_renderer_long_conversation_fits)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_long_conversation_fits", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRendererTest.test_line_renderer_long_conversation_fits".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_line_renderer_long_conversation_fits();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_line_renderer_long_conversation_fits (tests.test_miq_formats.MiqRendererTest.test_line_renderer_long_conversation_fits)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_long_conversation_fits", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRendererTest",
                        "test_line_renderer_single",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_line_renderer_single (tests.test_miq_formats.MiqRendererTest.test_line_renderer_single)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_line_renderer_single (tests.test_miq_formats.MiqRendererTest.test_line_renderer_single)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_single", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqRendererTest.test_line_renderer_single"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_line_renderer_single();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_line_renderer_single (tests.test_miq_formats.MiqRendererTest.test_line_renderer_single)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_single", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRendererTest",
                        "test_line_renderer_two_authors_has_green_bubble",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_line_renderer_two_authors_has_green_bubble (tests.test_miq_formats.MiqRendererTest.test_line_renderer_two_authors_has_green_bubble)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_line_renderer_two_authors_has_green_bubble (tests.test_miq_formats.MiqRendererTest.test_line_renderer_two_authors_has_green_bubble)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_two_authors_has_green_bubble", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRendererTest.test_line_renderer_two_authors_has_green_bubble".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_line_renderer_two_authors_has_green_bubble();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_line_renderer_two_authors_has_green_bubble (tests.test_miq_formats.MiqRendererTest.test_line_renderer_two_authors_has_green_bubble)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_two_authors_has_green_bubble", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRendererTest",
                        "test_manga_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_manga_renderer (tests.test_miq_formats.MiqRendererTest.test_manga_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_manga_renderer (tests.test_miq_formats.MiqRendererTest.test_manga_renderer)", "tests.test_miq_formats.MiqRendererTest.test_manga_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqRendererTest.test_manga_renderer"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_manga_renderer();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_manga_renderer (tests.test_miq_formats.MiqRendererTest.test_manga_renderer)", "tests.test_miq_formats.MiqRendererTest.test_manga_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRendererTest",
                        "test_manga_renderer_without_avatar",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_manga_renderer_without_avatar (tests.test_miq_formats.MiqRendererTest.test_manga_renderer_without_avatar)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_manga_renderer_without_avatar (tests.test_miq_formats.MiqRendererTest.test_manga_renderer_without_avatar)", "tests.test_miq_formats.MiqRendererTest.test_manga_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRendererTest.test_manga_renderer_without_avatar".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_manga_renderer_without_avatar();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_manga_renderer_without_avatar (tests.test_miq_formats.MiqRendererTest.test_manga_renderer_without_avatar)", "tests.test_miq_formats.MiqRendererTest.test_manga_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRendererTest",
                        "test_music_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_music_renderer (tests.test_miq_formats.MiqRendererTest.test_music_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_music_renderer (tests.test_miq_formats.MiqRendererTest.test_music_renderer)", "tests.test_miq_formats.MiqRendererTest.test_music_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqRendererTest.test_music_renderer"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_music_renderer();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_music_renderer (tests.test_miq_formats.MiqRendererTest.test_music_renderer)", "tests.test_miq_formats.MiqRendererTest.test_music_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRendererTest",
                        "test_music_renderer_is_deterministic",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_music_renderer_is_deterministic (tests.test_miq_formats.MiqRendererTest.test_music_renderer_is_deterministic)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_music_renderer_is_deterministic (tests.test_miq_formats.MiqRendererTest.test_music_renderer_is_deterministic)", "tests.test_miq_formats.MiqRendererTest.test_music_renderer_is_deterministic", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRendererTest.test_music_renderer_is_deterministic".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_music_renderer_is_deterministic();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_music_renderer_is_deterministic (tests.test_miq_formats.MiqRendererTest.test_music_renderer_is_deterministic)", "tests.test_miq_formats.MiqRendererTest.test_music_renderer_is_deterministic", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqResolveFormatTest",
                "test_concrete_formats_pass_through",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqResolveFormatTest",
                "test_invalid_falls_back_to_quote",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqResolveFormatTest",
                "test_random_from_prefs_dict",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqResolveFormatTest",
                "test_random_never_picks_line_or_random",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqResolveFormatTest",
                "test_random_pool_composition",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqResolveFormatTest",
                        "test_concrete_formats_pass_through",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_concrete_formats_pass_through (tests.test_miq_formats.MiqResolveFormatTest.test_concrete_formats_pass_through)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_concrete_formats_pass_through (tests.test_miq_formats.MiqResolveFormatTest.test_concrete_formats_pass_through)", "tests.test_miq_formats.MiqResolveFormatTest.test_concrete_formats_pass_through", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqResolveFormatTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqResolveFormatTest.test_concrete_formats_pass_through".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_concrete_formats_pass_through();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_concrete_formats_pass_through (tests.test_miq_formats.MiqResolveFormatTest.test_concrete_formats_pass_through)", "tests.test_miq_formats.MiqResolveFormatTest.test_concrete_formats_pass_through", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqResolveFormatTest",
                        "test_invalid_falls_back_to_quote",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_invalid_falls_back_to_quote (tests.test_miq_formats.MiqResolveFormatTest.test_invalid_falls_back_to_quote)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_invalid_falls_back_to_quote (tests.test_miq_formats.MiqResolveFormatTest.test_invalid_falls_back_to_quote)", "tests.test_miq_formats.MiqResolveFormatTest.test_invalid_falls_back_to_quote", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqResolveFormatTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqResolveFormatTest.test_invalid_falls_back_to_quote".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_invalid_falls_back_to_quote();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_invalid_falls_back_to_quote (tests.test_miq_formats.MiqResolveFormatTest.test_invalid_falls_back_to_quote)", "tests.test_miq_formats.MiqResolveFormatTest.test_invalid_falls_back_to_quote", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqResolveFormatTest",
                        "test_random_from_prefs_dict",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_random_from_prefs_dict (tests.test_miq_formats.MiqResolveFormatTest.test_random_from_prefs_dict)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_random_from_prefs_dict (tests.test_miq_formats.MiqResolveFormatTest.test_random_from_prefs_dict)", "tests.test_miq_formats.MiqResolveFormatTest.test_random_from_prefs_dict", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqResolveFormatTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqResolveFormatTest.test_random_from_prefs_dict".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_random_from_prefs_dict();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_random_from_prefs_dict (tests.test_miq_formats.MiqResolveFormatTest.test_random_from_prefs_dict)", "tests.test_miq_formats.MiqResolveFormatTest.test_random_from_prefs_dict", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqResolveFormatTest",
                        "test_random_never_picks_line_or_random",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_random_never_picks_line_or_random (tests.test_miq_formats.MiqResolveFormatTest.test_random_never_picks_line_or_random)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_random_never_picks_line_or_random (tests.test_miq_formats.MiqResolveFormatTest.test_random_never_picks_line_or_random)", "tests.test_miq_formats.MiqResolveFormatTest.test_random_never_picks_line_or_random", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqResolveFormatTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqResolveFormatTest.test_random_never_picks_line_or_random".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_random_never_picks_line_or_random();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_random_never_picks_line_or_random (tests.test_miq_formats.MiqResolveFormatTest.test_random_never_picks_line_or_random)", "tests.test_miq_formats.MiqResolveFormatTest.test_random_never_picks_line_or_random", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqResolveFormatTest",
                        "test_random_pool_composition",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_random_pool_composition (tests.test_miq_formats.MiqResolveFormatTest.test_random_pool_composition)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_random_pool_composition (tests.test_miq_formats.MiqResolveFormatTest.test_random_pool_composition)", "tests.test_miq_formats.MiqResolveFormatTest.test_random_pool_composition", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqResolveFormatTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqResolveFormatTest.test_random_pool_composition".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_random_pool_composition();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_random_pool_composition (tests.test_miq_formats.MiqResolveFormatTest.test_random_pool_composition)", "tests.test_miq_formats.MiqResolveFormatTest.test_random_pool_composition", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            let __ut_success = __ut_result.summary();
            if true {
                std::process::exit(
                    if __ut_result.tests_run == 0
                        && __ut_result.skipped == 0
                        && __ut_result.failures.is_empty()
                        && __ut_result.errors.is_empty()
                    {
                        5
                    } else if __ut_success {
                        0
                    } else {
                        1
                    },
                );
            }
            __XlateTestProgram {
                result: __XlateTestSummary {
                    success: __ut_success,
                    tests_run: __ut_result.tests_run,
                    failures: __ut_result.failures.len() as i64,
                    errors: __ut_result.errors.len() as i64,
                    skipped: __ut_result.skipped,
                },
            }
        };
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
