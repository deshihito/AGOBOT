//! 常設グローバルVCルームの「テーマ」（話の話題）のプールと日替わり決定。
//!
//! 常設ルームはテーマを定期的に変えられる。自動テーマのルームは JST の日付が
//! 変わるたびに、このプールからその日そのルームのテーマを決める。決定は
//! ルーム名と日付だけから決まる純粋関数なので、再起動しても同じ日は同じ
//! テーマになり、ルームごとに違うテーマが割り当たる。
//!
//! プールは言語ごとに用意し、並び順（＝回り順）は全言語でそろえてある。
//! そのため同じ日・同じルームなら、言語が違っても「同じ話題」が選ばれる。
//! ルームの言語は RoomConfig.language（作成サーバーの言語設定）を使う。

use std::collections::HashMap;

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
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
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
fn __xlate_sha256(__data: &[u8]) -> Vec<u8> {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = __data.to_vec();
    let bitlen = (__data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    h.iter().flat_map(|x| x.to_be_bytes()).collect()
}
fn __xlate_sha512(__data: &[u8]) -> Vec<u8> {
    const K: [u64; 80] = [
        0x428a2f98d728ae22,
        0x7137449123ef65cd,
        0xb5c0fbcfec4d3b2f,
        0xe9b5dba58189dbbc,
        0x3956c25bf348b538,
        0x59f111f1b605d019,
        0x923f82a4af194f9b,
        0xab1c5ed5da6d8118,
        0xd807aa98a3030242,
        0x12835b0145706fbe,
        0x243185be4ee4b28c,
        0x550c7dc3d5ffb4e2,
        0x72be5d74f27b896f,
        0x80deb1fe3b1696b1,
        0x9bdc06a725c71235,
        0xc19bf174cf692694,
        0xe49b69c19ef14ad2,
        0xefbe4786384f25e3,
        0x0fc19dc68b8cd5b5,
        0x240ca1cc77ac9c65,
        0x2de92c6f592b0275,
        0x4a7484aa6ea6e483,
        0x5cb0a9dcbd41fbd4,
        0x76f988da831153b5,
        0x983e5152ee66dfab,
        0xa831c66d2db43210,
        0xb00327c898fb213f,
        0xbf597fc7beef0ee4,
        0xc6e00bf33da88fc2,
        0xd5a79147930aa725,
        0x06ca6351e003826f,
        0x142929670a0e6e70,
        0x27b70a8546d22ffc,
        0x2e1b21385c26c926,
        0x4d2c6dfc5ac42aed,
        0x53380d139d95b3df,
        0x650a73548baf63de,
        0x766a0abb3c77b2a8,
        0x81c2c92e47edaee6,
        0x92722c851482353b,
        0xa2bfe8a14cf10364,
        0xa81a664bbc423001,
        0xc24b8b70d0f89791,
        0xc76c51a30654be30,
        0xd192e819d6ef5218,
        0xd69906245565a910,
        0xf40e35855771202a,
        0x106aa07032bbd1b8,
        0x19a4c116b8d2d0c8,
        0x1e376c085141ab53,
        0x2748774cdf8eeb99,
        0x34b0bcb5e19b48a8,
        0x391c0cb3c5c95a63,
        0x4ed8aa4ae3418acb,
        0x5b9cca4f7763e373,
        0x682e6ff3d6b2b8a3,
        0x748f82ee5defb2fc,
        0x78a5636f43172f60,
        0x84c87814a1f0ab72,
        0x8cc702081a6439ec,
        0x90befffa23631e28,
        0xa4506cebde82bde9,
        0xbef9a3f7b2c67915,
        0xc67178f2e372532b,
        0xca273eceea26619c,
        0xd186b8c721c0c207,
        0xeada7dd6cde0eb1e,
        0xf57d4f7fee6ed178,
        0x06f067aa72176fba,
        0x0a637dc5a2c898a6,
        0x113f9804bef90dae,
        0x1b710b35131c471b,
        0x28db77f523047d84,
        0x32caab7b40c72493,
        0x3c9ebe0a15c9bebc,
        0x431d67c49c100d4c,
        0x4cc5d4becb3e42b6,
        0x597f299cfc657e2a,
        0x5fcb6fab3ad6faec,
        0x6c44198c4a475817,
    ];
    let mut h: [u64; 8] = [
        0x6a09e667f3bcc908,
        0xbb67ae8584caa73b,
        0x3c6ef372fe94f82b,
        0xa54ff53a5f1d36f1,
        0x510e527fade682d1,
        0x9b05688c2b3e6c1f,
        0x1f83d9abfb41bd6b,
        0x5be0cd19137e2179,
    ];
    let mut msg = __data.to_vec();
    let bitlen = (__data.len() as u128) * 8;
    msg.push(0x80);
    while msg.len() % 128 != 112 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in msg.chunks_exact(128) {
        let mut w = [0u64; 80];
        for i in 0..16 {
            let mut b = [0u8; 8];
            b.copy_from_slice(&chunk[i * 8..i * 8 + 8]);
            w[i] = u64::from_be_bytes(b);
        }
        for i in 16..80 {
            let s0 = w[i - 15].rotate_right(1) ^ w[i - 15].rotate_right(8) ^ (w[i - 15] >> 7);
            let s1 = w[i - 2].rotate_right(19) ^ w[i - 2].rotate_right(61) ^ (w[i - 2] >> 6);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..80 {
            let s1 = e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    h.iter().flat_map(|x| x.to_be_bytes()).collect()
}
fn __xlate_sha1(__data: &[u8]) -> Vec<u8> {
    let mut h: [u32; 5] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0];
    let mut msg = __data.to_vec();
    let bitlen = (__data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for i in 0..80 {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5a827999u32),
                20..=39 => (b ^ c ^ d, 0x6ed9eba1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8f1bbcdc),
                _ => (b ^ c ^ d, 0xca62c1d6),
            };
            let tmp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(w[i]);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = tmp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }
    h.iter().flat_map(|x| x.to_be_bytes()).collect()
}
fn __xlate_md5(__data: &[u8]) -> Vec<u8> {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];
    let (mut a0, mut b0, mut c0, mut d0) =
        (0x67452301u32, 0xefcdab89u32, 0x98badcfeu32, 0x10325476u32);
    let mut msg = __data.to_vec();
    let bitlen = (__data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_le_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let tmp = d;
            d = c;
            c = b;
            b = b.wrapping_add(
                a.wrapping_add(f)
                    .wrapping_add(K[i])
                    .wrapping_add(m[g])
                    .rotate_left(S[i]),
            );
            a = tmp;
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    [a0, b0, c0, d0]
        .iter()
        .flat_map(|x| x.to_le_bytes())
        .collect()
}
fn __xlate_hash_digest(__algo: &str, __data: &[u8]) -> Vec<u8> {
    match __algo {
        "sha256" => __xlate_sha256(__data),
        "sha512" => __xlate_sha512(__data),
        "sha1" => __xlate_sha1(__data),
        "md5" => __xlate_md5(__data),
        _ => panic!("unsupported hash algorithm: {}", __algo),
    }
}
#[derive(Clone, Debug)]
struct __XlateHash {
    algo: String,
    data: Vec<u8>,
    precomputed: Option<Vec<u8>>,
}
impl __XlateHash {
    fn new(__algo: &str, __data: &[u8]) -> Self {
        Self {
            algo: __algo.to_string(),
            data: __data.to_vec(),
            precomputed: None,
        }
    }
    fn update(&mut self, __data: &[u8]) {
        self.data.extend_from_slice(__data);
    }
    fn digest(&self) -> Vec<u8> {
        if let Some(__d) = &self.precomputed {
            return __d.clone();
        }
        __xlate_hash_digest(&self.algo, &self.data)
    }
    fn hexdigest(&self) -> String {
        self.digest().iter().map(|b| format!("{:02x}", b)).collect()
    }
}
fn __xlate_hmac_digest(__algo: &str, __key: &[u8], __msg: &[u8]) -> Vec<u8> {
    let __block = if __algo == "sha512" { 128 } else { 64 };
    let mut __k = if __key.len() > __block {
        __xlate_hash_digest(__algo, __key)
    } else {
        __key.to_vec()
    };
    __k.resize(__block, 0);
    let __ipad: Vec<u8> = __k.iter().map(|b| b ^ 0x36).collect();
    let __opad: Vec<u8> = __k.iter().map(|b| b ^ 0x5c).collect();
    let mut __inner = __ipad;
    __inner.extend_from_slice(__msg);
    let __inner_hash = __xlate_hash_digest(__algo, &__inner);
    let mut __outer = __opad;
    __outer.extend_from_slice(&__inner_hash);
    __xlate_hash_digest(__algo, &__outer)
}
fn __xlate_b64encode(__data: &[u8], __urlsafe: bool) -> Vec<u8> {
    const STD: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    const URL: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let __table = if __urlsafe { URL } else { STD };
    let mut __out = Vec::new();
    for __chunk in __data.chunks(3) {
        let __b = [
            __chunk[0] as u32,
            *__chunk.get(1).unwrap_or(&0) as u32,
            *__chunk.get(2).unwrap_or(&0) as u32,
        ];
        let __n = (__b[0] << 16) | (__b[1] << 8) | __b[2];
        __out.push(__table[(__n >> 18) as usize & 63]);
        __out.push(__table[(__n >> 12) as usize & 63]);
        __out.push(if __chunk.len() > 1 {
            __table[(__n >> 6) as usize & 63]
        } else {
            b'='
        });
        __out.push(if __chunk.len() > 2 {
            __table[__n as usize & 63]
        } else {
            b'='
        });
    }
    __out
}
fn __xlate_b64decode(__data: &[u8], __urlsafe: bool) -> Vec<u8> {
    let __val = |__c: u8| -> Option<u32> {
        match __c {
            b'A'..=b'Z' => Some((__c - b'A') as u32),
            b'a'..=b'z' => Some((__c - b'a' + 26) as u32),
            b'0'..=b'9' => Some((__c - b'0' + 52) as u32),
            b'+' | b'-' => Some(62),
            b'/' | b'_' => Some(63),
            _ => None,
        }
    };
    let _ = __urlsafe;
    let __clean: Vec<u8> = __data
        .iter()
        .copied()
        .filter(|c| !c.is_ascii_whitespace())
        .collect();
    let mut __out = Vec::new();
    for __chunk in __clean.chunks(4) {
        let mut __vals = [0u32; 4];
        let mut __pad = 0usize;
        for (i, c) in __chunk.iter().enumerate() {
            if *c == b'=' {
                __pad += 1;
            } else {
                __vals[i] = __val(*c).unwrap_or(0);
            }
        }
        let __n = (__vals[0] << 18) | (__vals[1] << 12) | (__vals[2] << 6) | __vals[3];
        __out.push((__n >> 16) as u8);
        if __pad < 2 {
            __out.push((__n >> 8) as u8);
        }
        if __pad < 1 {
            __out.push(__n as u8);
        }
    }
    __out
}
fn __xlate_random_bytes(__n: usize) -> Vec<u8> {
    use std::io::Read;
    let mut __buf = vec![0u8; __n];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut __buf))
        .expect("failed to read /dev/urandom");
    __buf
}
fn __xlate_uuid4() -> String {
    let mut __b = __xlate_random_bytes(16);
    __b[6] = (__b[6] & 0x0f) | 0x40;
    __b[8] = (__b[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        __b[0], __b[1], __b[2], __b[3], __b[4], __b[5], __b[6], __b[7], __b[8], __b[9], __b[10],
        __b[11], __b[12], __b[13], __b[14], __b[15]
    )
}

// from __future__ import annotations (compile-time only)

// import datetime (mapped)

// import hashlib (mapped)

pub fn __data_THEME_POOL() -> &'static Vec<String> {
    static DATA: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            "好きな食べ物".to_string(),
            "最近ハマっていること".to_string(),
            "旅行の思い出".to_string(),
            "子供の頃の夢".to_string(),
            "おすすめの映画・ドラマ".to_string(),
            "休日の過ごし方".to_string(),
            "最近買ってよかったもの".to_string(),
            "好きな音楽".to_string(),
            "地元自慢".to_string(),
            "今週の小さな幸せ".to_string(),
            "もし宝くじが当たったら".to_string(),
            "好きなゲーム".to_string(),
            "最近気になったニュース".to_string(),
            "得意料理・好きな料理".to_string(),
            "会ってみたい有名人".to_string(),
            "今年の目標".to_string(),
            "好きな季節とその理由".to_string(),
            "懐かしい遊び".to_string(),
            "最近笑ったこと".to_string(),
            "おすすめの本・漫画".to_string(),
            "好きな動物・ペットの話".to_string(),
            "行ってみたい場所".to_string(),
            "学生時代の思い出".to_string(),
            "最近見た夢".to_string(),
            "好きなアニメ".to_string(),
            "無人島に持っていくなら".to_string(),
            "最近挑戦したこと".to_string(),
            "好きな飲み物".to_string(),
            "自分へのご褒美".to_string(),
            "懐かしい番組・アニメ".to_string(),
            "好きな匂い・音".to_string(),
            "タイムマシンで行きたい時代".to_string(),
            "好きなスポーツ".to_string(),
            "よく見る動画・配信".to_string(),
            "給食の思い出".to_string(),
            "最近のやらかし".to_string(),
            "おすすめのお店".to_string(),
            "好きな色・ファッション".to_string(),
            "宝物・大事なもの".to_string(),
            "もし一日だけ何でもできたら".to_string(),
        )
    })
}

pub fn __data_THEME_POOLS() -> &'static HashMap<String, Vec<String>> {
    static DATA: std::sync::OnceLock<HashMap<String, Vec<String>>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        HashMap::from([
            ("ja".to_string(), __data_THEME_POOL()),
            (
                "en".to_string(),
                (
                    ("Favorite foods").to_string(),
                    ("What you're into lately").to_string(),
                    ("Travel memories").to_string(),
                    ("Childhood dreams").to_string(),
                    ("Movie & show recommendations").to_string(),
                    ("How you spend your days off").to_string(),
                    ("Best recent purchases").to_string(),
                    ("Favorite music").to_string(),
                    ("Brag about your hometown").to_string(),
                    ("A small happiness from this week").to_string(),
                    ("If you won the lottery").to_string(),
                    ("Favorite games").to_string(),
                    ("News that caught your eye").to_string(),
                    ("Your signature dish / favorite food to cook").to_string(),
                    ("A celebrity you'd like to meet").to_string(),
                    ("Your goals for this year").to_string(),
                    ("Favorite season, and why").to_string(),
                    ("Nostalgic games from childhood").to_string(),
                    ("Something that made you laugh recently").to_string(),
                    ("Book & manga recommendations").to_string(),
                    ("Favorite animals / pet stories").to_string(),
                    ("Places you'd love to visit").to_string(),
                    ("School-day memories").to_string(),
                    ("A dream you had recently").to_string(),
                    ("Favorite anime").to_string(),
                    ("What you'd take to a deserted island").to_string(),
                    ("Something you tried recently").to_string(),
                    ("Favorite drinks").to_string(),
                    ("Treats you give yourself").to_string(),
                    ("Nostalgic TV shows & anime").to_string(),
                    ("Favorite smells & sounds").to_string(),
                    ("Which era you'd visit with a time machine").to_string(),
                    ("Favorite sports").to_string(),
                    ("Videos & streams you watch a lot").to_string(),
                    ("School lunch memories").to_string(),
                    ("A recent blunder").to_string(),
                    ("Shop & restaurant recommendations").to_string(),
                    ("Favorite colors & fashion").to_string(),
                    ("Treasures & things you cherish").to_string(),
                    ("If you could do anything for one day").to_string(),
                ),
            ),
            (
                "zh".to_string(),
                (
                    "喜欢的食物".to_string(),
                    "最近沉迷的事情".to_string(),
                    "旅行的回忆".to_string(),
                    "小时候的梦想".to_string(),
                    "推荐的电影·电视剧".to_string(),
                    "休息日怎么过".to_string(),
                    "最近买了很满意的东西".to_string(),
                    "喜欢的音乐".to_string(),
                    "家乡自豪".to_string(),
                    "本周的小幸福".to_string(),
                    "如果中了彩票".to_string(),
                    "喜欢的游戏".to_string(),
                    "最近在意的新闻".to_string(),
                    "拿手菜·喜欢的料理".to_string(),
                    "想见的名人".to_string(),
                    "今年的目标".to_string(),
                    "喜欢的季节和理由".to_string(),
                    "怀念的童年游戏".to_string(),
                    "最近笑过的事情".to_string(),
                    "推荐的书·漫画".to_string(),
                    "喜欢的动物·宠物的话题".to_string(),
                    "想去的地方".to_string(),
                    "学生时代的回忆".to_string(),
                    "最近做过的梦".to_string(),
                    "喜欢的动画".to_string(),
                    "去无人岛要带的东西".to_string(),
                    "最近挑战的事情".to_string(),
                    "喜欢的饮品".to_string(),
                    "给自己的奖励".to_string(),
                    "怀念的节目·动画".to_string(),
                    "喜欢的气味·声音".to_string(),
                    "坐时光机想去的时代".to_string(),
                    "喜欢的运动".to_string(),
                    "常看的视频·直播".to_string(),
                    "学校午餐的回忆".to_string(),
                    "最近的糗事".to_string(),
                    "推荐的店铺".to_string(),
                    "喜欢的颜色·时尚".to_string(),
                    "宝贝·珍视的东西".to_string(),
                    "如果有一天可以做任何事".to_string(),
                ),
            ),
            (
                "ko".to_string(),
                (
                    ("좋아하는 음식").to_string(),
                    ("요즘 빠져 있는 것").to_string(),
                    ("여행 추억").to_string(),
                    ("어릴 적 꿈").to_string(),
                    ("추천 영화·드라마").to_string(),
                    ("휴일 보내는 법").to_string(),
                    ("최근 잘 산 물건").to_string(),
                    ("좋아하는 음악").to_string(),
                    ("우리 동네 자랑").to_string(),
                    ("이번 주의 작은 행복").to_string(),
                    ("복권에 당첨된다면").to_string(),
                    ("좋아하는 게임").to_string(),
                    ("최근 눈에 띈 뉴스").to_string(),
                    ("자신 있는 요리·좋아하는 요리").to_string(),
                    ("만나고 싶은 유명인").to_string(),
                    ("올해의 목표").to_string(),
                    ("좋아하는 계절과 그 이유").to_string(),
                    ("그리운 어린 시절 놀이").to_string(),
                    ("최근 웃었던 일").to_string(),
                    ("추천 책·만화").to_string(),
                    ("좋아하는 동물·반려동물 이야기").to_string(),
                    ("가보고 싶은 곳").to_string(),
                    ("학창 시절 추억").to_string(),
                    ("최근 꾼 꿈").to_string(),
                    ("좋아하는 애니메이션").to_string(),
                    ("무인도에 가져갈 것").to_string(),
                    ("최근 도전한 것").to_string(),
                    ("좋아하는 음료").to_string(),
                    ("나를 위한 선물").to_string(),
                    ("그리운 방송·애니메이션").to_string(),
                    ("좋아하는 향기·소리").to_string(),
                    ("타임머신으로 가고 싶은 시대").to_string(),
                    ("좋아하는 스포츠").to_string(),
                    ("자주 보는 영상·방송").to_string(),
                    ("급식 추억").to_string(),
                    ("최근의 실수").to_string(),
                    ("추천 가게").to_string(),
                    ("좋아하는 색·패션").to_string(),
                    ("보물·소중한 것").to_string(),
                    ("하루만 뭐든 할 수 있다면").to_string(),
                ),
            ),
            (
                "id".to_string(),
                (
                    ("Makanan favorit").to_string(),
                    ("Yang lagi kamu tekuni akhir-akhir ini").to_string(),
                    ("Kenangan perjalanan").to_string(),
                    ("Impian masa kecil").to_string(),
                    ("Rekomendasi film & drama").to_string(),
                    ("Cara menghabiskan hari libur").to_string(),
                    ("Barang terbaik yang dibeli belakangan ini").to_string(),
                    ("Musik favorit").to_string(),
                    ("Banggakan kampung halamanmu").to_string(),
                    ("Kebahagiaan kecil minggu ini").to_string(),
                    ("Kalau menang lotre").to_string(),
                    ("Game favorit").to_string(),
                    ("Berita yang menarik perhatianmu belakangan ini").to_string(),
                    ("Masakan andalan / masakan favorit").to_string(),
                    ("Selebriti yang ingin kamu temui").to_string(),
                    ("Target tahun ini").to_string(),
                    ("Musim favorit dan alasannya").to_string(),
                    ("Permainan masa kecil yang bikin nostalgia").to_string(),
                    ("Hal yang membuatmu tertawa belakangan ini").to_string(),
                    ("Rekomendasi buku & manga").to_string(),
                    ("Hewan favorit / cerita hewan peliharaan").to_string(),
                    ("Tempat yang ingin dikunjungi").to_string(),
                    ("Kenangan masa sekolah").to_string(),
                    ("Mimpi yang kamu alami belakangan ini").to_string(),
                    ("Anime favorit").to_string(),
                    ("Barang yang akan dibawa ke pulau terpencil").to_string(),
                    ("Hal baru yang kamu coba belakangan ini").to_string(),
                    ("Minuman favorit").to_string(),
                    ("Hadiah untuk diri sendiri").to_string(),
                    ("Acara TV & anime nostalgia").to_string(),
                    ("Aroma & suara favorit").to_string(),
                    ("Era yang ingin dikunjungi dengan mesin waktu").to_string(),
                    ("Olahraga favorit").to_string(),
                    ("Video & siaran yang sering kamu tonton").to_string(),
                    ("Kenangan makan siang di sekolah").to_string(),
                    ("Kecerobohan belakangan ini").to_string(),
                    ("Rekomendasi toko & restoran").to_string(),
                    ("Warna & fashion favorit").to_string(),
                    ("Harta berharga / barang kesayangan").to_string(),
                    ("Kalau bisa melakukan apa saja selama sehari").to_string(),
                ),
            ),
            (
                "th".to_string(),
                (
                    "อาหารที่ชอบ".to_string(),
                    "สิ่งที่กำลังอินในช่วงนี้".to_string(),
                    "ความทรงจำการท่องเที่ยว".to_string(),
                    "ความฝันตอนเด็ก".to_string(),
                    "หนัง·ซีรีส์แนะนำ".to_string(),
                    "วิธีใช้วันหยุด".to_string(),
                    "ของที่ซื้อแล้วประทับใจช่วงนี้".to_string(),
                    "เพลงที่ชอบ".to_string(),
                    "อวดบ้านเกิด".to_string(),
                    ("ความสุขเล็ก ๆ ในสัปดาห์นี้").to_string(),
                    "ถ้าถูกลอตเตอรี่".to_string(),
                    "เกมที่ชอบ".to_string(),
                    "ข่าวที่สนใจช่วงนี้".to_string(),
                    "เมนูถนัด·อาหารที่ชอบ".to_string(),
                    "คนดังที่อยากเจอ".to_string(),
                    "เป้าหมายปีนี้".to_string(),
                    "ฤดูที่ชอบและเหตุผล".to_string(),
                    "การละเล่นในความทรงจำ".to_string(),
                    "เรื่องที่ทำให้หัวเราะช่วงนี้".to_string(),
                    "หนังสือ·มังงะแนะนำ".to_string(),
                    "สัตว์ที่ชอบ·เรื่องสัตว์เลี้ยง".to_string(),
                    "สถานที่ที่อยากไป".to_string(),
                    "ความทรงจำสมัยเรียน".to_string(),
                    "ฝันที่เห็นช่วงนี้".to_string(),
                    "อนิเมะที่ชอบ".to_string(),
                    "ของที่จะพาไปเกาะร้าง".to_string(),
                    "สิ่งที่ท้าทายช่วงนี้".to_string(),
                    "เครื่องดื่มที่ชอบ".to_string(),
                    "รางวัลให้ตัวเอง".to_string(),
                    "รายการ·อนิเมะในความทรงจำ".to_string(),
                    "กลิ่น·เสียงที่ชอบ".to_string(),
                    "ยุคที่อยากไปด้วยไทม์แมชชีน".to_string(),
                    "กีฬาที่ชอบ".to_string(),
                    "วิดีโอ·ไลฟ์ที่ดูบ่อย".to_string(),
                    "ความทรงจำอาหารกลางวันโรงเรียน".to_string(),
                    ("เรื่องพลาด ๆ ช่วงนี้").to_string(),
                    "ร้านแนะนำ".to_string(),
                    "สี·แฟชั่นที่ชอบ".to_string(),
                    "สมบัติ·ของสำคัญ".to_string(),
                    "ถ้ามีหนึ่งวันทำอะไรก็ได้".to_string(),
                ),
            ),
            (
                "ar".to_string(),
                (
                    ("الأطعمة المفضلة").to_string(),
                    ("ما أنت مهتم به مؤخرًا").to_string(),
                    ("ذكريات السفر").to_string(),
                    ("أحلام الطفولة").to_string(),
                    ("أفلام ومسلسلات موصى بها").to_string(),
                    ("كيف تقضي أيام العطلة").to_string(),
                    ("أفضل ما اشتريته مؤخرًا").to_string(),
                    ("الموسيقى المفضلة").to_string(),
                    ("افتخر بمسقط رأسك").to_string(),
                    ("سعادة صغيرة من هذا الأسبوع").to_string(),
                    ("لو فزت باليانصيب").to_string(),
                    ("الألعاب المفضلة").to_string(),
                    ("أخبار لفتت انتباهك مؤخرًا").to_string(),
                    ("طبقك المميز / طعامك المفضل").to_string(),
                    ("مشهور تود مقابلته").to_string(),
                    ("أهدافك لهذا العام").to_string(),
                    ("فصلك المفضل ولماذا").to_string(),
                    ("ألعاب طفولة تبعث الحنين").to_string(),
                    ("شيء أضحكك مؤخرًا").to_string(),
                    ("كتب ومانغا موصى بها").to_string(),
                    ("حيواناتك المفضلة / قصص الحيوانات الأليفة").to_string(),
                    ("أماكن تود زيارتها").to_string(),
                    ("ذكريات أيام الدراسة").to_string(),
                    ("حلم رأيته مؤخرًا").to_string(),
                    ("الأنمي المفضل").to_string(),
                    ("ما ستأخذه إلى جزيرة مهجورة").to_string(),
                    ("شيء جربته مؤخرًا").to_string(),
                    ("المشروبات المفضلة").to_string(),
                    ("مكافآت تمنحها لنفسك").to_string(),
                    ("برامج وأنمي من الماضي").to_string(),
                    ("روائح وأصوات مفضلة").to_string(),
                    ("العصر الذي ستزوره بآلة الزمن").to_string(),
                    ("الرياضات المفضلة").to_string(),
                    ("فيديوهات وبثوث تشاهدها كثيرًا").to_string(),
                    ("ذكريات غداء المدرسة").to_string(),
                    ("خطأ وقعت فيه مؤخرًا").to_string(),
                    ("متاجر ومطاعم موصى بها").to_string(),
                    ("ألوان وأزياء مفضلة").to_string(),
                    ("كنوزك وأغراضك العزيزة").to_string(),
                    ("لو استطعت فعل أي شيء ليوم واحد").to_string(),
                ),
            ),
            (
                "hi".to_string(),
                (
                    ("पसंदीदा खाना").to_string(),
                    ("आजकल आप किसमें डूबे हैं").to_string(),
                    ("यात्रा की यादें").to_string(),
                    ("बचपन के सपने").to_string(),
                    ("सुझावित फ़िल्में और शो").to_string(),
                    ("छुट्टी कैसे बिताते हैं").to_string(),
                    ("हाल की सबसे अच्छी खरीदारी").to_string(),
                    ("पसंदीदा संगीत").to_string(),
                    ("अपने गृहनगर की शान").to_string(),
                    ("इस हफ़्ते की छोटी-सी ख़ुशी").to_string(),
                    ("अगर लॉटरी लग जाए तो").to_string(),
                    ("पसंदीदा गेम").to_string(),
                    ("हाल की सुर्खियाँ जो ध्यान खींच गईं").to_string(),
                    ("आपकी खास डिश / पसंदीदा खाना").to_string(),
                    ("जिस सेलिब्रिटी से मिलना चाहेंगे").to_string(),
                    ("इस साल के लक्ष्य").to_string(),
                    ("पसंदीदा मौसम और उसकी वजह").to_string(),
                    ("बचपन के पुराने खेल").to_string(),
                    ("हाल में हँसी दिलाने वाली बात").to_string(),
                    ("सुझावित किताबें और मांगा").to_string(),
                    ("पसंदीदा जानवर / पालतू की कहानियाँ").to_string(),
                    ("जगहें जहाँ जाना चाहेंगे").to_string(),
                    ("स्कूल के दिनों की यादें").to_string(),
                    ("हाल में देखा सपना").to_string(),
                    ("पसंदीदा एनीमे").to_string(),
                    ("वीरान द्वीप पर क्या ले जाएँगे").to_string(),
                    ("हाल में आज़माई नई चीज़").to_string(),
                    ("पसंदीदा पेय").to_string(),
                    ("खुद को दिया गया इनाम").to_string(),
                    ("पुराने टीवी शो और एनीमे").to_string(),
                    ("पसंदीदा खुशबू और आवाज़ें").to_string(),
                    ("टाइम मशीन से किस युग में जाएँगे").to_string(),
                    ("पसंदीदा खेल").to_string(),
                    ("अक्सर देखे जाने वाले वीडियो और स्ट्रीम").to_string(),
                    ("स्कूल के लंच की यादें").to_string(),
                    ("हाल की कोई गड़बड़").to_string(),
                    ("सुझावित दुकानें और रेस्तराँ").to_string(),
                    ("पसंदीदा रंग और फ़ैशन").to_string(),
                    ("ख़ज़ाना और प्रिय चीज़ें").to_string(),
                    ("अगर एक दिन कुछ भी कर सकें तो").to_string(),
                ),
            ),
        ])
    })
}

pub fn __data_JST() -> __XlateTimezone {
    static DATA: std::sync::OnceLock<__XlateTimezone> = std::sync::OnceLock::new();
    *DATA.get_or_init(|| {
        __XlateTimezone::from_timedelta(__XlateTimedelta::from_parts(0, 0, 0, 0, 0, 9, 0))
    })
}

pub fn pool_for(lang: Option<String>) -> Vec<String> {
    __data_THEME_POOLS()
        .get(&{
            let __v = (lang).clone();
            if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                __v.unwrap()
            } else {
                "ja".to_string()
            }
        })
        .cloned()
        .unwrap_or(__data_THEME_POOL())
}

pub fn theme_day(mut now: Option<__XlateDatetime>) -> __XlateDate {
    now = (now).as_ref().is_some_and(|__x| true) || datetime.datetime.now(__data_JST());
    if now.tzinfo.is_none() {
        now = now.replace();
    }
    now.astimezone(__data_JST()).date()
}

pub fn _room_offset(room_name: String) -> i64 {
    let mut digest = __XlateHash::new("md5", &room_name.as_bytes().to_vec()).digest();
    int.from_bytes(
        __xlate_slice_vec(&digest, None, Some(4 as i64), None),
        "big",
    )
}

pub fn theme_for(
    room_name: String,
    day: __XlateDate,
    lang: Option<String>,
    mut pool: Option<Vec<String>>,
) -> String {
    pool = if pool.is_some() {
        pool.clone().unwrap()
    } else {
        pool_for(lang)
    };
    if !((pool).as_ref().is_some_and(|__x| !__x.is_empty())) {
        return "".to_string();
    }
    let mut index = __pymod(
        day.toordinal() + _room_offset(room_name),
        ((pool.clone().unwrap()).len() as i64),
    );
    __xlate_index(&pool.clone().unwrap(), index as i64)
}

fn main() {}
