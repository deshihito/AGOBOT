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
    std::panic::panic_any(__XlateExc { kind: kind.to_string(), msg })
}
fn __xlate_exc_parent(kind: &str) -> Option<&'static str> {
    match kind {
        "ZeroDivisionError" | "OverflowError" | "FloatingPointError" => Some("ArithmeticError"),
        "IndexError" | "KeyError" => Some("LookupError"),
        "ModuleNotFoundError" => Some("ImportError"),
        "UnboundLocalError" => Some("NameError"),
        "NotImplementedError" | "RecursionError" => Some("RuntimeError"),
        "UnicodeDecodeError" | "UnicodeEncodeError" | "UnicodeTranslateError" => Some("UnicodeError"),
        "UnicodeError" | "JSONDecodeError" => Some("ValueError"),
        "ArgumentError" | "ArgumentTypeError" => Some("Exception"),
        "Forbidden" | "NotFound" => Some("HTTPException"),
        "HTTPException" | "RateLimited" | "GatewayNotFound" => Some("DiscordException"),
        "ClientException" | "CommandError" | "ExtensionError" => Some("DiscordException"),
        "InteractionResponded" | "LoginFailure" | "ConnectionClosed" | "PrivilegedIntentsRequired" | "InvalidData" => Some("ClientException"),
        "ExtensionFailed" | "ExtensionNotFound" | "NoEntryPointError" | "ExtensionAlreadyLoaded" | "ExtensionNotLoaded" => Some("ExtensionError"),
        "DiscordException" => Some("Exception"),
        "ClientError" => Some("Exception"),
        "ClientResponseError" | "ClientConnectionError" | "ClientPayloadError" => Some("ClientError"),
        "CancelledError" => Some("BaseException"),
        "ParseError" => Some("SyntaxError"),
        "gaierror" => Some("OSError"),
        "HTTPError" => Some("URLError"),
        "URLError" => Some("OSError"),
        "ZoneInfoNotFoundError" => Some("KeyError"),
        "PackageNotFoundError" => Some("ModuleNotFoundError"),
        "IndentationError" => Some("SyntaxError"),
        "TabError" => Some("IndentationError"),
        "BrokenPipeError" | "ConnectionAbortedError" | "ConnectionRefusedError" | "ConnectionResetError" => Some("ConnectionError"),
        "BlockingIOError" | "ChildProcessError" | "ConnectionError" | "FileExistsError"
        | "FileNotFoundError" | "InterruptedError" | "IsADirectoryError" | "NotADirectoryError"
        | "PermissionError" | "ProcessLookupError" | "TimeoutError" => Some("OSError"),
        "IOError" | "EnvironmentError" => Some("OSError"),
        "CalledProcessError" | "TimeoutExpired" => Some("SubprocessError"),
        "SubprocessError" => Some("Exception"),
        "ArithmeticError" | "AssertionError" | "AttributeError" | "BufferError" | "EOFError"
        | "ImportError" | "LookupError" | "MemoryError" | "NameError" | "OSError"
        | "ReferenceError" | "RuntimeError" | "StopIteration" | "StopAsyncIteration"
        | "SyntaxError" | "SystemError" | "TypeError" | "ValueError" | "Warning"
        | "Error" => Some("Exception"),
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
        let target_norm = if target == "IOError" || target == "EnvironmentError" { "OSError" } else { target };
        let mut cur: &str = exc.kind.split('|').next().unwrap_or(&exc.kind);
        loop {
            let cur_norm = if cur == "IOError" || cur == "EnvironmentError" { "OSError" } else { cur };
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
async fn __xlate_catch_future<T, F: std::future::Future<Output = T>>(__f: F) -> Result<T, Box<dyn std::any::Any + Send>> {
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
fn __xlate_slice_indices(__len: i64, __lo: Option<i64>, __hi: Option<i64>, __step: Option<i64>) -> Vec<usize> {
    let __step = __step.unwrap_or(1);
    if __step == 0 { __xlate_raise("ValueError", "slice step cannot be zero".to_string()); }
    let (__lower, __upper) = if __step > 0 { (0i64, __len) } else { (-1i64, __len - 1) };
    let mut __start = match __lo { None => if __step > 0 { __lower } else { __upper }, Some(mut __v) => { if __v < 0 { __v += __len; if __v < __lower { __v = __lower; } } else if __v > __upper { __v = __upper; } __v } };
    let __stop = match __hi { None => if __step > 0 { __upper } else { __lower }, Some(mut __v) => { if __v < 0 { __v += __len; if __v < __lower { __v = __lower; } } else if __v > __upper { __v = __upper; } __v } };
    let mut __out = Vec::new();
    if __step > 0 { while __start < __stop { __out.push(__start as usize); __start += __step; } } else { while __start > __stop { __out.push(__start as usize); __start += __step; } }
    __out
}
fn __xlate_slice_vec<T: Clone>(__xs: &[T], __lo: Option<i64>, __hi: Option<i64>, __step: Option<i64>) -> Vec<T> {
    __xlate_slice_indices(__xs.len() as i64, __lo, __hi, __step).into_iter().map(|__i| __xs[__i].clone()).collect()
}
fn __xlate_slice_str(__s: impl AsRef<str>, __lo: Option<i64>, __hi: Option<i64>, __step: Option<i64>) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    __xlate_slice_indices(__chars.len() as i64, __lo, __hi, __step).into_iter().map(|__i| __chars[__i]).collect()
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub struct __XlateTimedelta { pub total_us: i128 }
impl __XlateTimedelta {
    pub fn new(days: i64, seconds: i64, microseconds: i64) -> Self {
        Self { total_us: (days as i128) * 86_400_000_000 + (seconds as i128) * 1_000_000 + (microseconds as i128) }
    }
    pub fn from_parts(days: i64, seconds: i64, microseconds: i64, milliseconds: i64, minutes: i64, hours: i64, weeks: i64) -> Self {
        Self { total_us: (weeks as i128) * 604_800_000_000 + (days as i128) * 86_400_000_000 + (hours as i128) * 3_600_000_000 + (minutes as i128) * 60_000_000 + (seconds as i128) * 1_000_000 + (milliseconds as i128) * 1_000 + (microseconds as i128) }
    }
    pub fn from_parts_f64(days: f64, seconds: f64, microseconds: f64, milliseconds: f64, minutes: f64, hours: f64, weeks: f64) -> Self {
        let total_us = weeks * 604_800_000_000.0 + days * 86_400_000_000.0 + hours * 3_600_000_000.0 + minutes * 60_000_000.0 + seconds * 1_000_000.0 + milliseconds * 1_000.0 + microseconds;
        if !total_us.is_finite() || total_us.abs() > 86_400_000_000_000_000.0 { __xlate_raise("OverflowError", "days=999999999; seconds=0; microseconds=0".to_string()); }
        Self { total_us: total_us.round_ties_even() as i128 }
    }
    pub fn total_seconds(&self) -> f64 { (self.total_us as f64) / 1_000_000.0 }
    pub fn days(&self) -> i64 { self.total_us.div_euclid(86_400_000_000) as i64 }
    pub fn seconds(&self) -> i64 { (self.total_us.rem_euclid(86_400_000_000) / 1_000_000) as i64 }
    pub fn microseconds(&self) -> i64 { (self.total_us.rem_euclid(1_000_000)) as i64 }
}
impl std::ops::Add for __XlateTimedelta {
    type Output = Self;
    fn add(self, rhs: Self) -> Self { Self { total_us: self.total_us + rhs.total_us } }
}
impl std::ops::Sub for __XlateTimedelta {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self { Self { total_us: self.total_us - rhs.total_us } }
}
impl std::ops::Neg for __XlateTimedelta {
    type Output = Self;
    fn neg(self) -> Self { Self { total_us: -self.total_us } }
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
            if us != 0 { write!(f, "{} {}, {}:{:02}:{:02}.{:06}", d, unit, hh, mm, ss, us) }
            else { write!(f, "{} {}, {}:{:02}:{:02}", d, unit, hh, mm, ss) }
        } else if us != 0 {
            write!(f, "{}:{:02}:{:02}.{:06}", hh, mm, ss, us)
        } else {
            write!(f, "{}:{:02}:{:02}", hh, mm, ss)
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub struct __XlateDate { pub year: i64, pub month: i64, pub day: i64 }
impl __XlateDate {
    pub fn new(year: i64, month: i64, day: i64) -> Self {
        if year < 1 || year > 9999 || month < 1 || month > 12 { __xlate_raise("ValueError", "date out of range".to_string()); }
        let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
        let dim = match month { 1|3|5|7|8|10|12 => 31, 4|6|9|11 => 30, 2 => if leap { 29 } else { 28 }, _ => 0 };
        if day < 1 || day > dim { __xlate_raise("ValueError", "day is out of range for month".to_string()); }
        Self { year, month, day }
    }
    pub fn isoformat(&self) -> String { format!("{:04}-{:02}-{:02}", self.year, self.month, self.day) }
    pub fn strftime(&self, fmt: &str) -> String { __XlateDatetime::new(self.year, self.month, self.day, 0, 0, 0, 0, None).strftime(fmt) }
    pub fn to_ordinal(&self) -> i64 {
        let y = self.year - if self.month <= 2 { 1 } else { 0 };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * (self.month + if self.month > 2 { -3 } else { 9 }) + 2) / 5 + self.day - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146097 + doe - 305
    }
    pub fn from_ordinal(ord: i64) -> Self {
        if ord < 1 || ord > 3652059 { __xlate_raise("OverflowError", "date value out of range".to_string()); }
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
        Self { year: y, month: m, day: d }
    }
}
impl std::ops::Sub<__XlateDate> for __XlateDate {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: __XlateDate) -> __XlateTimedelta { __XlateTimedelta::new(self.to_ordinal() - rhs.to_ordinal(), 0, 0) }
}
impl std::ops::Add<__XlateTimedelta> for __XlateDate {
    type Output = __XlateDate;
    fn add(self, rhs: __XlateTimedelta) -> __XlateDate { __XlateDate::from_ordinal(self.to_ordinal() + rhs.days()) }
}
impl std::ops::Sub<__XlateTimedelta> for __XlateDate {
    type Output = __XlateDate;
    fn sub(self, rhs: __XlateTimedelta) -> __XlateDate { __XlateDate::from_ordinal(self.to_ordinal() - rhs.days()) }
}
impl std::fmt::Display for __XlateDate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day) }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct __XlateTimezone { pub offset_min: i64 }
impl __XlateTimezone {
    pub fn utc() -> Self { Self { offset_min: 0 } }
    pub fn from_timedelta(td: __XlateTimedelta) -> Self {
        let mins = (td.total_us / 60_000_000) as i64;
        if mins <= -1440 || mins >= 1440 {
            __xlate_raise("ValueError", "offset must be a timedelta strictly between -timedelta(hours=24) and timedelta(hours=24)".to_string());
        }
        Self { offset_min: mins }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub struct __XlateDatetime {
    pub date: __XlateDate,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
    pub microsecond: i64,
    pub offset_min: Option<i64>,
}
impl __XlateDatetime {
    pub fn new(year: i64, month: i64, day: i64, hour: i64, minute: i64, second: i64, microsecond: i64, tz: Option<__XlateTimezone>) -> Self {
        if !(0..24).contains(&hour) || !(0..60).contains(&minute) || !(0..60).contains(&second) || !(0..1_000_000).contains(&microsecond) {
            __xlate_raise("ValueError", "datetime component out of range".to_string());
        }
        Self {
            date: __XlateDate::new(year, month, day),
            hour, minute, second, microsecond,
            offset_min: tz.map(|t| t.offset_min),
        }
    }
    pub fn isoformat(&self) -> String {
        let base = format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", self.date.year, self.date.month, self.date.day, self.hour, self.minute, self.second);
        let base = if self.microsecond != 0 {
            format!("{}.{:06}", base, self.microsecond)
        } else { base };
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

            "milliseconds" => format!("{:02}:{:02}:{:02}.{:03}", self.hour, self.minute, self.second, self.microsecond / 1000),

            "microseconds" => format!("{:02}:{:02}:{:02}.{:06}", self.hour, self.minute, self.second, self.microsecond),

            "auto" => {

                if self.microsecond != 0 {

                    format!("{:02}:{:02}:{:02}.{:06}", self.hour, self.minute, self.second, self.microsecond)

                } else {

                    format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second)

                }

            }

            _ => __xlate_raise("ValueError", format!("Unknown timespec value: {}", timespec)),

        };

        let base = format!("{:04}-{:02}-{:02}{}{}", self.date.year, self.date.month, self.date.day, sep, time);

        match self.offset_min {

            Some(off) => {

                let sign = if off < 0 { '-' } else { '+' };

                let a = off.abs();

                format!("{}{}{:02}:{:02}", base, sign, a / 60, a % 60)

            }

            None => base,

        }

    }

    pub fn date(&self) -> __XlateDate { self.date }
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
        Self { date, hour, minute, second, microsecond, offset_min: tz.map(|t| t.offset_min) }
    }
    pub fn now(tz: Option<__XlateTimezone>) -> Self {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        Self::from_timestamp(ts, tz.or(Some(__XlateTimezone::utc())))
    }
    pub fn fromisoformat(s: &str) -> Self {
        let bad = || -> ! { __xlate_raise("ValueError", format!("Invalid isoformat string: '{}'", s)) };
        let t = s.trim();
        let (date_part, rest) = match t.split_once(|c| c == 'T' || c == ' ') {
            Some((d, r)) => (d, Some(r)),
            None => (t, None),
        };
        let dp: Vec<&str> = date_part.split('-').collect();
        if dp.len() != 3 { bad(); }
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
                    let om: i64 = if parts.len() > 1 { parts[1].parse().unwrap_or_else(|_| bad()) } else { 0 };
                    offset_min = Some(sign * (oh * 60 + om));
                    time_part = tp;
                }
            }
            let tp: Vec<&str> = time_part.split(':').collect();
            if tp.len() < 2 || tp.len() > 3 { bad(); }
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
                    while f.len() < 6 { f.push('0'); }
                    microsecond = f[..6].parse().unwrap_or_else(|_| bad());
                }
            }
        }
        Self {
            date: __XlateDate::new(year, month, day),
            hour, minute, second, microsecond, offset_min,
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
        Self::from_timestamp(ts, self.offset_min.map(|o| __XlateTimezone { offset_min: o }))
    }
}
impl std::ops::Sub<__XlateTimedelta> for __XlateDatetime {
    type Output = Self;
    fn sub(self, rhs: __XlateTimedelta) -> Self {
        let ts = self.timestamp() - rhs.total_seconds();
        Self::from_timestamp(ts, self.offset_min.map(|o| __XlateTimezone { offset_min: o }))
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
    fn add(self, rhs: __XlateTimedelta) -> __XlateDatetime { *self + rhs }
}
impl std::ops::Sub<__XlateTimedelta> for &__XlateDatetime {
    type Output = __XlateDatetime;
    fn sub(self, rhs: __XlateTimedelta) -> __XlateDatetime { *self - rhs }
}
impl std::ops::Sub<__XlateDatetime> for &__XlateDatetime {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: __XlateDatetime) -> __XlateTimedelta { *self - rhs }
}
impl std::ops::Sub<&__XlateDatetime> for __XlateDatetime {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: &__XlateDatetime) -> __XlateTimedelta { self - *rhs }
}
impl std::ops::Sub<&__XlateDatetime> for &__XlateDatetime {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: &__XlateDatetime) -> __XlateTimedelta { *self - *rhs }
}
impl std::fmt::Display for __XlateDatetime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.isoformat().replace('T', " "))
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
    fn new(meta: serde_json::Value) -> Self { Self { meta } }
    fn placeholder() -> Self { Self { meta: serde_json::Value::Null } }
    fn get_qualified_name(&self) -> String {
        self.meta.get("qualified_name").and_then(|__v| __v.as_str()).unwrap_or_default().to_string()
    }
    fn get_description(&self) -> String {
        self.meta.get("description").and_then(|__v| __v.as_str()).unwrap_or_default().to_string()
    }
}
impl PartialEq for __XlateCog {
    fn eq(&self, __other: &Self) -> bool { self.meta == __other.meta }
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
                let __name = __item.get("name").and_then(|__v| __v.as_str()).unwrap_or_default();
                if let Some(__pos) = __out.iter().position(|__e| {
                    __e.get("name").and_then(|__v| __v.as_str()).unwrap_or_default() == __name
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
        __own.get("qualified_name").cloned().unwrap_or(serde_json::Value::Null),
    );
    __m.insert(
        "description".to_string(),
        __own.get("description").cloned().unwrap_or(serde_json::Value::Null),
    );
    __m.insert("commands".to_string(), __merge_named("commands"));
    __m.insert("app_commands".to_string(), __merge_named("app_commands"));
    __m.insert("listeners".to_string(), serde_json::Value::Array(__listeners));
    serde_json::Value::Object(__m)
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateCommandTree(
    std::rc::Rc<std::cell::RefCell<Vec<serde_json::Value>>>,
);
#[allow(dead_code)]
impl __XlateCommandTree {
    fn add_command(&self, __meta: serde_json::Value) {
        let __name = __meta.get("name").and_then(|__v| __v.as_str()).unwrap_or_default().to_string();
        let mut __cmds = self.0.borrow_mut();
        if __cmds.iter().any(|__c| {
            __c.get("name").and_then(|__v| __v.as_str()).unwrap_or_default() == __name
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
            __c.get("name").and_then(|__v| __v.as_str()).unwrap_or_default() == __name
        }) {
            Some(__cmds.remove(__pos))
        } else {
            None
        }
    }
    fn get_commands(&self) -> Vec<serde_json::Value> { self.0.borrow().clone() }
}
impl PartialEq for __XlateCommandTree {
    fn eq(&self, __other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.0, &__other.0) }
}
impl std::fmt::Debug for __XlateCommandTree {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(__f, "{}", self) }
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
            __m.insert(
                "help".to_string(),
                serde_json::json!("Shows this message"),
            );
            __m.insert("brief".to_string(), serde_json::Value::Null);
            __m.insert("description".to_string(), serde_json::json!(""));
            __m.insert("usage".to_string(), serde_json::Value::Null);
            __m.insert("hidden".to_string(), serde_json::json!(false));
            __m.insert("enabled".to_string(), serde_json::json!(true));
            __m.insert("params".to_string(), serde_json::json!([{
                "name": "command",
                "annotation": "Optional[str]",
                "required": false,
                "has_default": true,
                "default": null,
            }]));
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
    fn placeholder() -> Self { Self::new(serde_json::Value::Null, false) }
    fn add_cog(&self, __meta: serde_json::Value) {
        let __name = __meta
            .get("qualified_name")
            .and_then(|__v| __v.as_str())
            .unwrap_or_default()
            .to_string();
        let mut __b = self.0.borrow_mut();
        if __b.cogs.iter().any(|__c| {
            __c.get("qualified_name").and_then(|__v| __v.as_str()).unwrap_or_default()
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
            __c.get("qualified_name").and_then(|__v| __v.as_str()).unwrap_or_default()
                == __name
        })?;
        let __meta = __b.cogs.remove(__pos);
        if let Some(__arr) = __meta.get("commands").and_then(|__v| __v.as_array()) {
            let __names: Vec<String> = __arr
                .iter()
                .filter_map(|__c| {
                    __c.get("name").and_then(|__v| __v.as_str()).map(|__s| __s.to_string())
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
                    __c.get("name").and_then(|__v| __v.as_str()).map(|__s| __s.to_string())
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
            __l.get("cog").and_then(|__v| __v.as_str()).unwrap_or_default() != __name
        });
        Some(__meta)
    }
    fn get_cog_meta(&self, __name: &str) -> Option<serde_json::Value> {
        self.0
            .borrow()
            .cogs
            .iter()
            .find(|__c| {
                __c.get("qualified_name").and_then(|__v| __v.as_str()).unwrap_or_default()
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
                        __c.get("qualified_name").cloned().unwrap_or(serde_json::Value::Null)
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
    fn eq(&self, __other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.0, &__other.0) }
}
impl std::fmt::Debug for __XlateBot {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(__f, "{}", self) }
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


// import datetime (mapped)

// import os (mapped)

// UNIMPLEMENTED: import `platform` has no Rust mapping (core/support/allstats/cog.py:3:0)

// import subprocess (mapped)

// import pathlib (mapped)

// import discord (subset mapped)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/support/allstats/cog.py:7:0)

// UNIMPLEMENTED: import `psutil` has no Rust mapping (core/support/allstats/cog.py:8:0)

pub const FIELD_VALUE_LIMIT: i64 = 1024;

// project import `core.support.terminal.cog` resolved via crate::

pub async fn is_all_stats_allowed(ctx: __XlateContext) -> bool {
    crate::core::support::terminal::cog::__data_ALLOWED_USER_IDS().contains(&todo!("UNIMPLEMENTED: discord transport attribute .author is unsupported").id)
}

pub fn _limit_field_value(value: String, limit: i64) -> String {
    if ((value).chars().count() as i64) <= limit {
        return value;
    }
    format!("{}{}", __xlate_slice_str(&value, None, Some(limit - 1 as i64), None), "…")
}

#[derive(Clone)]
pub struct SystemStatsCog {
    pub __base: __XlateCog,
    pub bot: __XlateBot,
    pub start_time: __XlateDatetime,
}
impl SystemStatsCog {
    pub fn __xlate_placeholder() -> Self { Self { __base: __XlateCog::new({ let mut __m = serde_json::Map::new(); __m.insert("qualified_name".to_string(), serde_json::Value::String("SystemStatsCog".to_string())); __m.insert("description".to_string(), serde_json::Value::String("".to_string())); __m.insert("commands".to_string(), serde_json::Value::Array(vec![{ let mut __c = serde_json::Map::new(); __c.insert("name".to_string(), serde_json::Value::String("all_stats".to_string())); __c.insert("aliases".to_string(), serde_json::Value::Array(vec![serde_json::Value::String("stats".to_string()), serde_json::Value::String("spec".to_string())])); __c.insert("help".to_string(), serde_json::Value::Null); __c.insert("brief".to_string(), serde_json::Value::Null); __c.insert("description".to_string(), serde_json::Value::String("".to_string())); __c.insert("usage".to_string(), serde_json::Value::Null); __c.insert("hidden".to_string(), serde_json::json!(false)); __c.insert("enabled".to_string(), serde_json::json!(true)); __c.insert("params".to_string(), serde_json::Value::Array(vec![])); serde_json::Value::Object(__c) }])); __m.insert("app_commands".to_string(), serde_json::Value::Array(vec![])); __m.insert("listeners".to_string(), serde_json::Value::Array(vec![])); serde_json::Value::Object(__m) }), bot: __XlateBot::placeholder(), start_time: __XlateDatetime::from_timestamp(0.0, None) } }
    pub fn new(bot: __XlateBot) -> Self {
        let mut __this = Self::__xlate_placeholder();
        __this.bot = bot.clone();
        __this.start_time = __XlateDatetime::now(Some(datetime.timezone.utc));
        __this
    }
    pub fn __xlate_cog_meta(&self) -> serde_json::Value { self.__base.meta.clone() }
    pub fn get_qualified_name(&self) -> String { "SystemStatsCog".to_string() }
    pub fn get_description(&self) -> String { "".to_string() }
    pub fn _get_git_info(&self) -> String {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<String> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<String> {
                let mut commit_hash = subprocess.check_output(vec!["git".to_string(), "rev-parse".to_string(), "--short".to_string(), "HEAD".to_string()]).decode("utf-8").strip();
                let mut commit_msg = subprocess.check_output(vec!["git".to_string(), "log".to_string(), "-1".to_string(), "--pretty=%s".to_string()]).decode("utf-8").strip();
                return Some(format!("`{}`: {}", commit_hash, commit_msg));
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
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<String> {
                                return Some("Git情報が取得できませんでした".to_string());
                                None
                            }));
                            match __h_res_3 {
                                Ok(__hr) => { __try_ret_1 = __hr; }
                                Err(__hp) => { __try_pend_2 = Some(__hp); }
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
    // UNIMPLEMENTED: function `_get_py_file_tree` has unannotated parameter(s): ignore_dirs (core/support/allstats/cog.py:47:4)
    // UNIMPLEMENTED: decorator `@commands.check(is_all_stats_allowed)` is unsupported by default (core/support/allstats/cog.py:89:4)
    pub async fn all_stats(&self, ctx: __XlateContext) {
        // UNIMPLEMENTED: statement AsyncWith is not supported in v1 (core/support/allstats/cog.py:90:8)
    }
    // UNIMPLEMENTED: decorator `@all_stats.error` is unsupported by default (core/support/allstats/cog.py:222:4)
    pub async fn all_stats_error(&self, ctx: __XlateContext, error: CommandError) {
        if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
            {
                __xlate_install_exc_hook();
                let mut __try_ret_5: Option<()> = None;
                let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_4 = __xlate_catch_future((async || -> Option<()> {
                    (todo!("UNIMPLEMENTED: discord transport method .send() is unsupported")).await;
                    None
                })()).await;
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
                            if __xlate_exc_matches(&__exc, "Exception") {
                                let __h_res_7 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                                    None
                                }));
                                match __h_res_7 {
                                    Ok(__hr) => { __try_ret_5 = __hr; }
                                    Err(__hp) => { __try_pend_6 = Some(__hp); }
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
                    return;
                }
            }
            return;
        }
        {
            __xlate_install_exc_hook();
            let mut __try_ret_9: Option<()> = None;
            let mut __try_pend_10: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_8 = __xlate_catch_future((async || -> Option<()> {
                (todo!("UNIMPLEMENTED: discord transport method .send() is unsupported")).await;
                None
            })()).await;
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
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_11 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                                None
                            }));
                            match __h_res_11 {
                                Ok(__hr) => { __try_ret_9 = __hr; }
                                Err(__hp) => { __try_pend_10 = Some(__hp); }
                            }
                        } else {
                            __try_pend_10 = Some(__payload);
                        }
                    } else {
                        __try_pend_10 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_10 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_9 {
                return;
            }
        }
    }
}

pub async fn setup(bot: __XlateBot) {
    { let __bot = bot.clone(); __bot.add_cog(SystemStatsCog::new(bot).__xlate_cog_meta()) };
}

fn main() {}
