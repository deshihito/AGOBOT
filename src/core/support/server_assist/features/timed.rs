//! Scheduled announcements and one-shot reminders posted by the server-assist hub.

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
fn __xlate_parse_int(s: &str) -> i64 {
    match s.trim().parse::<i64>() {
        Ok(v) => v,
        Err(_) => __xlate_raise("ValueError", format!("invalid literal for int(): '{}'", s)),
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct __XlateColor {
    value: i64,
}
impl __XlateColor {
    fn new(value: i64) -> Self {
        Self { value }
    }
    fn from_rgb(r: i64, g: i64, b: i64) -> Self {
        Self {
            value: (r << 16) + (g << 8) + b,
        }
    }
    fn teal() -> Self {
        Self::new(0x1abc9c)
    }
    fn dark_teal() -> Self {
        Self::new(0x11806a)
    }
    fn green() -> Self {
        Self::new(0x2ecc71)
    }
    fn dark_green() -> Self {
        Self::new(0x1f8b4c)
    }
    fn blue() -> Self {
        Self::new(0x3498db)
    }
    fn dark_blue() -> Self {
        Self::new(0x206694)
    }
    fn purple() -> Self {
        Self::new(0x9b59b6)
    }
    fn dark_purple() -> Self {
        Self::new(0x71368a)
    }
    fn magenta() -> Self {
        Self::new(0xe91e63)
    }
    fn dark_magenta() -> Self {
        Self::new(0xad1457)
    }
    fn gold() -> Self {
        Self::new(0xf1c40f)
    }
    fn dark_gold() -> Self {
        Self::new(0xc27c0e)
    }
    fn orange() -> Self {
        Self::new(0xe67e22)
    }
    fn dark_orange() -> Self {
        Self::new(0xa84300)
    }
    fn red() -> Self {
        Self::new(0xe74c3c)
    }
    fn dark_red() -> Self {
        Self::new(0x992d22)
    }
    fn lighter_grey() -> Self {
        Self::new(0x95a5a6)
    }
    fn dark_grey() -> Self {
        Self::new(0x607d8b)
    }
    fn light_grey() -> Self {
        Self::new(0x979c9f)
    }
    fn darker_grey() -> Self {
        Self::new(0x546e7a)
    }
    fn og_blurple() -> Self {
        Self::new(0x7289da)
    }
    fn blurple() -> Self {
        Self::new(0x5865f2)
    }
    fn greyple() -> Self {
        Self::new(0x99aab5)
    }
    fn dark_theme() -> Self {
        Self::new(0x1a1a1e)
    }
    fn fuchsia() -> Self {
        Self::new(0xeb459e)
    }
    fn yellow() -> Self {
        Self::new(0xfee75c)
    }
    fn brand_green() -> Self {
        Self::new(0x57f287)
    }
    fn brand_red() -> Self {
        Self::new(0xed4245)
    }
    fn pink() -> Self {
        Self::new(0xeb459e)
    }
    fn default() -> Self {
        Self::new(0)
    }
    fn random() -> Self {
        Self::new(0)
    }
}
impl std::fmt::Display for __XlateColor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{:06x}", self.value)
    }
}
#[derive(Clone, Debug, PartialEq)]
struct __XlateEmbed {
    title: Option<String>,
    description: Option<String>,
    url: Option<String>,
    color: Option<i64>,
    timestamp: Option<String>,
    footer: Option<serde_json::Value>,
    image: Option<serde_json::Value>,
    thumbnail: Option<serde_json::Value>,
    author: Option<serde_json::Value>,
    fields: Vec<serde_json::Value>,
}
impl __XlateEmbed {
    fn new(
        title: Option<String>,
        description: Option<String>,
        url: Option<String>,
        color: Option<i64>,
        timestamp: Option<String>,
    ) -> Self {
        Self {
            title,
            description,
            url,
            color,
            timestamp,
            footer: None,
            image: None,
            thumbnail: None,
            author: None,
            fields: Vec::new(),
        }
    }
    fn add_field(&mut self, name: String, value: String, inline: bool) -> Self {
        self.fields
            .push(serde_json::json!({ "inline": inline, "name": name, "value": value }));
        self.clone()
    }
    fn insert_field_at(&mut self, index: i64, name: String, value: String, inline: bool) -> Self {
        let i = if index < 0 {
            (self.fields.len() as i64 + index).max(0) as usize
        } else {
            (index as usize).min(self.fields.len())
        };
        self.fields.insert(
            i,
            serde_json::json!({ "inline": inline, "name": name, "value": value }),
        );
        self.clone()
    }
    fn set_field_at(&mut self, index: i64, name: String, value: String, inline: bool) -> Self {
        let i = if index < 0 {
            (self.fields.len() as i64 + index) as usize
        } else {
            index as usize
        };
        self.fields[i] = serde_json::json!({ "inline": inline, "name": name, "value": value });
        self.clone()
    }
    fn remove_field(&mut self, index: i64) -> Self {
        let i = if index < 0 {
            (self.fields.len() as i64 + index) as usize
        } else {
            index as usize
        };
        if i < self.fields.len() {
            self.fields.remove(i);
        }
        self.clone()
    }
    fn clear_fields(&mut self) -> Self {
        self.fields.clear();
        self.clone()
    }
    fn set_footer(&mut self, text: Option<String>, icon_url: Option<String>) -> Self {
        let mut m = serde_json::Map::new();
        if let Some(t) = text {
            m.insert("text".to_string(), serde_json::Value::String(t));
        }
        if let Some(u) = icon_url {
            m.insert("icon_url".to_string(), serde_json::Value::String(u));
        }
        self.footer = Some(serde_json::Value::Object(m));
        self.clone()
    }
    fn set_image(&mut self, url: String) -> Self {
        self.image = Some(serde_json::json!({ "url": url }));
        self.clone()
    }
    fn set_thumbnail(&mut self, url: String) -> Self {
        self.thumbnail = Some(serde_json::json!({ "url": url }));
        self.clone()
    }
    fn set_author(&mut self, name: String, url: Option<String>, icon_url: Option<String>) -> Self {
        let mut m = serde_json::Map::new();
        m.insert("name".to_string(), serde_json::Value::String(name));
        if let Some(u) = url {
            m.insert("url".to_string(), serde_json::Value::String(u));
        }
        if let Some(u) = icon_url {
            m.insert("icon_url".to_string(), serde_json::Value::String(u));
        }
        self.author = Some(serde_json::Value::Object(m));
        self.clone()
    }
    fn to_dict(&self) -> serde_json::Value {
        let mut m = serde_json::Map::new();
        if let Some(v) = &self.footer {
            m.insert("footer".to_string(), v.clone());
        }
        if let Some(v) = &self.image {
            m.insert("image".to_string(), v.clone());
        }
        if let Some(v) = &self.thumbnail {
            m.insert("thumbnail".to_string(), v.clone());
        }
        if let Some(v) = &self.author {
            m.insert("author".to_string(), v.clone());
        }
        if !self.fields.is_empty() {
            m.insert(
                "fields".to_string(),
                serde_json::Value::Array(self.fields.clone()),
            );
        }
        m.insert("flags".to_string(), serde_json::json!(0));
        if let Some(c) = self.color {
            m.insert("color".to_string(), serde_json::json!(c));
        }
        if let Some(t) = &self.timestamp {
            m.insert(
                "timestamp".to_string(),
                serde_json::Value::String(t.clone()),
            );
        }
        m.insert(
            "type".to_string(),
            serde_json::Value::String("rich".to_string()),
        );
        if let Some(d) = &self.description {
            if !d.is_empty() {
                m.insert(
                    "description".to_string(),
                    serde_json::Value::String(d.clone()),
                );
            }
        }
        if let Some(u) = &self.url {
            if !u.is_empty() {
                m.insert("url".to_string(), serde_json::Value::String(u.clone()));
            }
        }
        if let Some(t) = &self.title {
            if !t.is_empty() {
                m.insert("title".to_string(), serde_json::Value::String(t.clone()));
            }
        }
        serde_json::Value::Object(m)
    }
}
#[derive(Clone, Debug, PartialEq)]
struct __XlateSelectOption {
    label: String,
    value: String,
    description: Option<String>,
    emoji: Option<serde_json::Value>,
    default: bool,
}
impl __XlateSelectOption {
    fn new(
        label: String,
        value: String,
        description: Option<String>,
        emoji: Option<serde_json::Value>,
        default: bool,
    ) -> Self {
        Self {
            label,
            value,
            description,
            emoji,
            default,
        }
    }
    fn to_dict(&self) -> serde_json::Value {
        let mut m = serde_json::Map::new();
        m.insert(
            "label".to_string(),
            serde_json::Value::String(self.label.clone()),
        );
        m.insert(
            "value".to_string(),
            serde_json::Value::String(self.value.clone()),
        );
        m.insert("default".to_string(), serde_json::json!(self.default));
        if let Some(d) = &self.description {
            m.insert(
                "description".to_string(),
                serde_json::Value::String(d.clone()),
            );
        }
        if let Some(e) = &self.emoji {
            m.insert("emoji".to_string(), e.clone());
        }
        serde_json::Value::Object(m)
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
#[derive(Clone, Debug)]
struct __XlateMatch {
    groups: Vec<Option<String>>,
    start: i64,
    end: i64,
}
impl __XlateMatch {
    fn group(&self, __i: i64) -> String {
        self.groups
            .get(__i as usize)
            .cloned()
            .flatten()
            .unwrap_or_default()
    }
    fn groups(&self) -> Vec<String> {
        self.groups
            .iter()
            .skip(1)
            .map(|__g| __g.clone().unwrap_or_default())
            .collect()
    }
    fn start(&self) -> i64 {
        self.start
    }
    fn end(&self) -> i64 {
        self.end
    }
    fn span(&self) -> (i64, i64) {
        (self.start, self.end)
    }
}
#[derive(Clone)]
struct __XlatePattern {
    re: regex::Regex,
}
impl __XlatePattern {
    fn new(__pat: &str) -> Self {
        let __translated = __pat.replace("(?P<", "(?<");
        Self {
            re: regex::Regex::new(&__translated).unwrap_or_else(|__e| panic!("re.error: {}", __e)),
        }
    }
    fn __captures(&self, __text: &str, __anchored: bool, __full: bool) -> Option<__XlateMatch> {
        let __caps = if __full {
            let __re = regex::Regex::new(&format!("^(?:{})$", self.re.as_str())).ok()?;
            __re.captures(__text)?
        } else if __anchored {
            let __re = regex::Regex::new(&format!("^(?:{})", self.re.as_str())).ok()?;
            __re.captures(__text)?
        } else {
            self.re.captures(__text)?
        };
        let __whole = __caps.get(0)?;
        let __groups: Vec<Option<String>> = (0..__caps.len())
            .map(|__i| __caps.get(__i).map(|__m| __m.as_str().to_string()))
            .collect();
        Some(__XlateMatch {
            groups: __groups,
            start: __text[..__whole.start()].chars().count() as i64,
            end: __text[..__whole.end()].chars().count() as i64,
        })
    }
    fn search(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, false, false)
    }
    fn match_(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, true, false)
    }
    fn fullmatch(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, false, true)
    }
    fn findall(&self, __text: &str) -> Vec<String> {
        if self.re.captures_len() > 1 {
            self.re
                .captures_iter(__text)
                .map(|__c| {
                    __c.get(1)
                        .map(|__m| __m.as_str().to_string())
                        .unwrap_or_default()
                })
                .collect()
        } else {
            self.re
                .find_iter(__text)
                .map(|__m| __m.as_str().to_string())
                .collect()
        }
    }
    fn findall_groups(&self, __text: &str) -> Vec<Vec<String>> {
        self.re
            .captures_iter(__text)
            .map(|__c| {
                (1..__c.len())
                    .map(|__i| {
                        __c.get(__i)
                            .map(|__m| __m.as_str().to_string())
                            .unwrap_or_default()
                    })
                    .collect()
            })
            .collect()
    }
    fn sub(&self, __repl: &str, __text: &str) -> String {
        let mut __translated = String::new();
        let mut __chars = __repl.chars().peekable();
        while let Some(__c) = __chars.next() {
            if __c == '\\' {
                match __chars.peek() {
                    Some(__d) if __d.is_ascii_digit() => {
                        __translated.push('$');
                        __translated.push(__chars.next().unwrap());
                    }
                    Some('g') => {
                        __chars.next();
                        if __chars.peek() == Some(&'<') {
                            __chars.next();
                            __translated.push('$');
                            while let Some(__n) = __chars.next() {
                                if __n == '>' {
                                    break;
                                }
                                __translated.push(__n);
                            }
                        } else {
                            __translated.push_str("$$g");
                        }
                    }
                    Some('\\') => {
                        __chars.next();
                        __translated.push_str("$$");
                    }
                    _ => __translated.push_str("$$"),
                }
            } else if __c == '$' {
                __translated.push_str("$$");
            } else {
                __translated.push(__c);
            }
        }
        self.re
            .replace_all(__text, __translated.as_str())
            .into_owned()
    }
    fn split(&self, __text: &str) -> Vec<String> {
        self.re.split(__text).map(|__s| __s.to_string()).collect()
    }
}

// ===== discord.py UI runtime (2.7.1 payload semantics) =====
fn __xlate_discord_auto_id() -> String {
    use std::io::Read;
    let mut __b = [0u8; 16];
    let __ok = std::fs::File::open("/dev/urandom")
        .and_then(|mut __f| __f.read_exact(&mut __b))
        .is_ok();
    if !__ok {
        let __ns = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|__d| __d.as_nanos())
            .unwrap_or(0);
        __b[..16].copy_from_slice(&__ns.to_le_bytes());
    }
    __b.iter().map(|__x| format!("{:02x}", __x)).collect()
}
fn __xlate_discord_check_row(__row: Option<i64>) {
    if let Some(__r) = __row {
        if !(0..5).contains(&__r) {
            __xlate_raise(
                "ValueError",
                "row cannot be negative or greater than or equal to 5".to_string(),
            );
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
struct __XlatePartialEmoji {
    name: String,
    id: Option<i64>,
    animated: bool,
}
#[allow(dead_code)]
impl __XlatePartialEmoji {
    fn new(name: String, animated: bool, id: Option<i64>) -> Self {
        Self { name, id, animated }
    }
    fn from_str(__s: String) -> Self {
        // PartialEmoji.from_str does not parse <:name:id> in 2.7.1;
        // the whole string becomes the name (oracle-measured).
        Self {
            name: __s,
            id: None,
            animated: false,
        }
    }
    fn to_dict(&self) -> serde_json::Value {
        let mut __m = serde_json::Map::new();
        __m.insert(
            "id".to_string(),
            match self.id {
                Some(__i) => serde_json::json!(__i),
                None => serde_json::Value::Null,
            },
        );
        __m.insert(
            "name".to_string(),
            serde_json::Value::String(self.name.clone()),
        );
        if self.animated {
            __m.insert("animated".to_string(), serde_json::json!(true));
        }
        serde_json::Value::Object(__m)
    }
    fn get_name(&self) -> String {
        self.name.clone()
    }
    fn set_name(&mut self, __v: String) {
        self.name = __v;
    }
    fn get_id(&self) -> Option<i64> {
        self.id
    }
    fn set_id(&mut self, __v: Option<i64>) {
        self.id = __v;
    }
    fn get_animated(&self) -> bool {
        self.animated
    }
    fn set_animated(&mut self, __v: bool) {
        self.animated = __v;
    }
}
impl std::fmt::Display for __XlatePartialEmoji {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.id {
            Some(__i) => {
                if self.animated {
                    write!(__f, "<a:{}:{}>", self.name, __i)
                } else {
                    write!(__f, "<:{}:{}>", self.name, __i)
                }
            }
            None => write!(__f, "{}", self.name),
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
struct __XlateSelectDefaultValue {
    id: i64,
    kind: String,
}
#[allow(dead_code)]
impl __XlateSelectDefaultValue {
    fn new(id: i64, kind: String) -> Self {
        Self { id, kind }
    }
    fn to_dict(&self) -> serde_json::Value {
        let mut __m = serde_json::Map::new();
        __m.insert("id".to_string(), serde_json::json!(self.id));
        __m.insert(
            "type".to_string(),
            serde_json::Value::String(self.kind.clone()),
        );
        serde_json::Value::Object(__m)
    }
    fn get_id(&self) -> i64 {
        self.id
    }
    fn set_id(&mut self, __v: i64) {
        self.id = __v;
    }
    fn get_type(&self) -> String {
        self.kind.clone()
    }
    fn set_type(&mut self, __v: String) {
        self.kind = __v;
    }
}

// ---- Button ----
#[allow(dead_code)]
struct __XlateButtonInner {
    style: i64,
    label: Option<String>,
    disabled: bool,
    custom_id: Option<String>,
    url: Option<String>,
    emoji: Option<__XlatePartialEmoji>,
    row: Option<i64>,
    rendered_row: Option<i64>,
    sku_id: Option<i64>,
    id: Option<i64>,
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateButton(std::rc::Rc<std::cell::RefCell<__XlateButtonInner>>);
#[allow(dead_code)]
impl __XlateButton {
    fn new(
        mut style: i64,
        label: Option<String>,
        disabled: bool,
        mut custom_id: Option<String>,
        url: Option<String>,
        emoji: Option<__XlatePartialEmoji>,
        row: Option<i64>,
        sku_id: Option<i64>,
        id: Option<i64>,
    ) -> Self {
        if custom_id.is_some() && (url.is_some() || sku_id.is_some()) {
            __xlate_raise(
                "TypeError",
                "cannot mix both url or sku_id and custom_id with Button".to_string(),
            );
        }
        if url.is_some() && sku_id.is_some() {
            __xlate_raise("TypeError", "cannot mix both url and sku_id".to_string());
        }
        if url.is_none() && sku_id.is_none() && custom_id.is_none() {
            custom_id = Some(__xlate_discord_auto_id());
        }
        if url.is_some() {
            style = 5;
        }
        if sku_id.is_some() {
            style = 6;
        }
        __xlate_discord_check_row(row);
        Self(std::rc::Rc::new(std::cell::RefCell::new(
            __XlateButtonInner {
                style,
                label,
                disabled,
                custom_id,
                url,
                emoji,
                row,
                rendered_row: None,
                sku_id,
                id,
            },
        )))
    }
    fn to_component_dict(&self) -> serde_json::Value {
        let __b = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(2));
        __m.insert("style".to_string(), serde_json::json!(__b.style));
        __m.insert("disabled".to_string(), serde_json::json!(__b.disabled));
        if let Some(__id) = __b.id {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        if let Some(__sku) = __b.sku_id {
            if __sku != 0 {
                __m.insert(
                    "sku_id".to_string(),
                    serde_json::Value::String(__sku.to_string()),
                );
            }
        }
        if let Some(__label) = &__b.label {
            if !__label.is_empty() {
                __m.insert(
                    "label".to_string(),
                    serde_json::Value::String(__label.clone()),
                );
            }
        }
        if let Some(__cid) = &__b.custom_id {
            if !__cid.is_empty() {
                __m.insert(
                    "custom_id".to_string(),
                    serde_json::Value::String(__cid.clone()),
                );
            }
        }
        if let Some(__url) = &__b.url {
            if !__url.is_empty() {
                __m.insert("url".to_string(), serde_json::Value::String(__url.clone()));
            }
        }
        if let Some(__emoji) = &__b.emoji {
            __m.insert("emoji".to_string(), __emoji.to_dict());
        }
        serde_json::Value::Object(__m)
    }
    fn get_style(&self) -> i64 {
        self.0.borrow().style
    }
    fn set_style(&self, __v: i64) {
        self.0.borrow_mut().style = __v;
    }
    fn get_label(&self) -> Option<String> {
        self.0.borrow().label.clone()
    }
    fn set_label(&self, __v: Option<String>) {
        self.0.borrow_mut().label = __v;
    }
    fn get_disabled(&self) -> bool {
        self.0.borrow().disabled
    }
    fn set_disabled(&self, __v: bool) {
        self.0.borrow_mut().disabled = __v;
    }
    fn get_custom_id(&self) -> Option<String> {
        self.0.borrow().custom_id.clone()
    }
    fn set_custom_id(&self, __v: Option<String>) {
        self.0.borrow_mut().custom_id = __v;
    }
    fn get_url(&self) -> Option<String> {
        self.0.borrow().url.clone()
    }
    fn set_url(&self, __v: Option<String>) {
        self.0.borrow_mut().url = __v;
    }
    fn get_emoji(&self) -> Option<__XlatePartialEmoji> {
        self.0.borrow().emoji.clone()
    }
    fn set_emoji(&self, __v: Option<__XlatePartialEmoji>) {
        self.0.borrow_mut().emoji = __v;
    }
    fn get_row(&self) -> Option<i64> {
        self.0.borrow().row
    }
    fn set_row(&self, __v: Option<i64>) {
        __xlate_discord_check_row(__v);
        self.0.borrow_mut().row = __v;
    }
    fn get_sku_id(&self) -> Option<i64> {
        self.0.borrow().sku_id
    }
    fn set_sku_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().sku_id = __v;
    }
    fn get_id(&self) -> Option<i64> {
        self.0.borrow().id
    }
    fn set_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().id = __v;
    }
    fn width(&self) -> i64 {
        1
    }
    fn get_width(&self) -> i64 {
        1
    }
    fn into_item(self) -> __XlateUiItem {
        __XlateUiItem::Button(self)
    }
}
impl PartialEq for __XlateButton {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateButton {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateButton {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __b = self.0.borrow();
        write!(
            __f,
            "<Button style={} url={:?} disabled={} label={:?} emoji={:?} row={:?} sku_id={:?} id={:?}>",
            __b.style,
            __b.url,
            if __b.disabled { "True" } else { "False" },
            __b.label,
            __b.emoji.as_ref().map(|__e| __e.to_string()),
            __b.row,
            __b.sku_id,
            __b.id
        )
    }
}

// ---- Select (string / user / role / mentionable / channel) ----
#[allow(dead_code)]
struct __XlateSelectInner {
    type_value: i64,
    custom_id: String,
    placeholder: Option<String>,
    min_values: i64,
    max_values: i64,
    disabled: bool,
    required: bool,
    options: Vec<__XlateSelectOption>,
    channel_types: Vec<i64>,
    default_values: Vec<__XlateSelectDefaultValue>,
    row: Option<i64>,
    rendered_row: Option<i64>,
    values: Vec<String>,
    id: Option<i64>,
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateSelect(std::rc::Rc<std::cell::RefCell<__XlateSelectInner>>);
#[allow(dead_code)]
impl __XlateSelect {
    fn new(
        type_value: i64,
        custom_id: Option<String>,
        placeholder: Option<String>,
        min_values: i64,
        max_values: i64,
        disabled: bool,
        required: bool,
        options: Vec<__XlateSelectOption>,
        channel_types: Vec<i64>,
        default_values: Vec<__XlateSelectDefaultValue>,
        row: Option<i64>,
        id: Option<i64>,
    ) -> Self {
        // discord.py Select stores row in a __slots__ attribute,
        // bypassing the Item.row validation (oracle-measured:
        // row=5 / row=-1 construct fine, add_item then errors).
        Self(std::rc::Rc::new(std::cell::RefCell::new(
            __XlateSelectInner {
                type_value,
                custom_id: custom_id.unwrap_or_else(__xlate_discord_auto_id),
                placeholder,
                min_values,
                max_values,
                disabled,
                required,
                options,
                channel_types,
                default_values,
                row,
                rendered_row: None,
                values: Vec::new(),
                id,
            },
        )))
    }
    fn to_component_dict(&self) -> serde_json::Value {
        let __s = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(__s.type_value));
        __m.insert(
            "custom_id".to_string(),
            serde_json::Value::String(__s.custom_id.clone()),
        );
        __m.insert("min_values".to_string(), serde_json::json!(__s.min_values));
        __m.insert("max_values".to_string(), serde_json::json!(__s.max_values));
        __m.insert("disabled".to_string(), serde_json::json!(__s.disabled));
        __m.insert("required".to_string(), serde_json::json!(__s.required));
        if let Some(__id) = __s.id {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        if let Some(__ph) = &__s.placeholder {
            if !__ph.is_empty() {
                __m.insert(
                    "placeholder".to_string(),
                    serde_json::Value::String(__ph.clone()),
                );
            }
        }
        if !__s.options.is_empty() {
            __m.insert(
                "options".to_string(),
                serde_json::Value::Array(__s.options.iter().map(|__o| __o.to_dict()).collect()),
            );
        }
        if !__s.channel_types.is_empty() {
            __m.insert(
                "channel_types".to_string(),
                serde_json::Value::Array(
                    __s.channel_types
                        .iter()
                        .map(|__t| serde_json::json!(__t))
                        .collect(),
                ),
            );
        }
        if !__s.default_values.is_empty() {
            __m.insert(
                "default_values".to_string(),
                serde_json::Value::Array(
                    __s.default_values.iter().map(|__v| __v.to_dict()).collect(),
                ),
            );
        }
        serde_json::Value::Object(__m)
    }
    fn append_option(&self, __option: __XlateSelectOption) {
        let mut __s = self.0.borrow_mut();
        if __s.options.len() >= 25 {
            __xlate_raise(
                "ValueError",
                "maximum number of options already provided (25)".to_string(),
            );
        }
        __s.options.push(__option);
    }
    fn get_custom_id(&self) -> String {
        self.0.borrow().custom_id.clone()
    }
    fn set_custom_id(&self, __v: String) {
        self.0.borrow_mut().custom_id = __v;
    }
    fn get_placeholder(&self) -> Option<String> {
        self.0.borrow().placeholder.clone()
    }
    fn set_placeholder(&self, __v: Option<String>) {
        self.0.borrow_mut().placeholder = __v;
    }
    fn get_min_values(&self) -> i64 {
        self.0.borrow().min_values
    }
    fn set_min_values(&self, __v: i64) {
        self.0.borrow_mut().min_values = __v;
    }
    fn get_max_values(&self) -> i64 {
        self.0.borrow().max_values
    }
    fn set_max_values(&self, __v: i64) {
        self.0.borrow_mut().max_values = __v;
    }
    fn get_disabled(&self) -> bool {
        self.0.borrow().disabled
    }
    fn set_disabled(&self, __v: bool) {
        self.0.borrow_mut().disabled = __v;
    }
    fn get_required(&self) -> bool {
        self.0.borrow().required
    }
    fn set_required(&self, __v: bool) {
        self.0.borrow_mut().required = __v;
    }
    fn get_options(&self) -> Vec<__XlateSelectOption> {
        self.0.borrow().options.clone()
    }
    fn set_options(&self, __v: Vec<__XlateSelectOption>) {
        self.0.borrow_mut().options = __v;
    }
    fn get_channel_types(&self) -> Vec<i64> {
        self.0.borrow().channel_types.clone()
    }
    fn set_channel_types(&self, __v: Vec<i64>) {
        self.0.borrow_mut().channel_types = __v;
    }
    fn get_default_values(&self) -> Vec<__XlateSelectDefaultValue> {
        self.0.borrow().default_values.clone()
    }
    fn set_default_values(&self, __v: Vec<__XlateSelectDefaultValue>) {
        self.0.borrow_mut().default_values = __v;
    }
    fn get_values(&self) -> Vec<String> {
        self.0.borrow().values.clone()
    }
    fn get_row(&self) -> Option<i64> {
        self.0.borrow().row
    }
    fn set_row(&self, __v: Option<i64>) {
        self.0.borrow_mut().row = __v;
    }
    fn get_id(&self) -> Option<i64> {
        self.0.borrow().id
    }
    fn set_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().id = __v;
    }
    fn width(&self) -> i64 {
        5
    }
    fn get_width(&self) -> i64 {
        5
    }
    fn into_item(self) -> __XlateUiItem {
        __XlateUiItem::Select(self)
    }
}
impl PartialEq for __XlateSelect {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateSelect {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateSelect {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __s = self.0.borrow();
        write!(
            __f,
            "<Select placeholder={:?} min_values={} max_values={} disabled={} id={:?}>",
            __s.placeholder,
            __s.min_values,
            __s.max_values,
            if __s.disabled { "True" } else { "False" },
            __s.id
        )
    }
}

// ---- TextInput ----
#[allow(dead_code)]
struct __XlateTextInputInner {
    style: i64,
    label: Option<String>,
    custom_id: String,
    placeholder: Option<String>,
    value: Option<String>,
    required: bool,
    min_length: Option<i64>,
    max_length: Option<i64>,
    row: Option<i64>,
    rendered_row: Option<i64>,
    id: Option<i64>,
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateTextInput(std::rc::Rc<std::cell::RefCell<__XlateTextInputInner>>);
#[allow(dead_code)]
impl __XlateTextInput {
    fn new(
        label: Option<String>,
        style: i64,
        custom_id: Option<String>,
        placeholder: Option<String>,
        default: Option<String>,
        required: bool,
        min_length: Option<i64>,
        max_length: Option<i64>,
        row: Option<i64>,
        id: Option<i64>,
    ) -> Self {
        __xlate_discord_check_row(row);
        Self(std::rc::Rc::new(std::cell::RefCell::new(
            __XlateTextInputInner {
                style,
                label,
                custom_id: custom_id.unwrap_or_else(__xlate_discord_auto_id),
                placeholder,
                value: default,
                required,
                min_length,
                max_length,
                row,
                rendered_row: None,
                id,
            },
        )))
    }
    fn to_component_dict(&self) -> serde_json::Value {
        let __t = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(4));
        __m.insert("style".to_string(), serde_json::json!(__t.style));
        __m.insert(
            "label".to_string(),
            match &__t.label {
                Some(__l) => serde_json::Value::String(__l.clone()),
                None => serde_json::Value::Null,
            },
        );
        __m.insert(
            "custom_id".to_string(),
            serde_json::Value::String(__t.custom_id.clone()),
        );
        __m.insert("required".to_string(), serde_json::json!(__t.required));
        if let Some(__id) = __t.id {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        if let Some(__ph) = &__t.placeholder {
            if !__ph.is_empty() {
                __m.insert(
                    "placeholder".to_string(),
                    serde_json::Value::String(__ph.clone()),
                );
            }
        }
        if let Some(__v) = &__t.value {
            if !__v.is_empty() {
                __m.insert("value".to_string(), serde_json::Value::String(__v.clone()));
            }
        }
        if let Some(__min) = __t.min_length {
            if __min != 0 {
                __m.insert("min_length".to_string(), serde_json::json!(__min));
            }
        }
        if let Some(__max) = __t.max_length {
            if __max != 0 {
                __m.insert("max_length".to_string(), serde_json::json!(__max));
            }
        }
        serde_json::Value::Object(__m)
    }
    fn get_label(&self) -> Option<String> {
        self.0.borrow().label.clone()
    }
    fn set_label(&self, __v: Option<String>) {
        self.0.borrow_mut().label = __v;
    }
    fn get_style(&self) -> i64 {
        self.0.borrow().style
    }
    fn set_style(&self, __v: i64) {
        self.0.borrow_mut().style = __v;
    }
    fn get_custom_id(&self) -> String {
        self.0.borrow().custom_id.clone()
    }
    fn set_custom_id(&self, __v: String) {
        self.0.borrow_mut().custom_id = __v;
    }
    fn get_placeholder(&self) -> Option<String> {
        self.0.borrow().placeholder.clone()
    }
    fn set_placeholder(&self, __v: Option<String>) {
        self.0.borrow_mut().placeholder = __v;
    }
    fn get_default(&self) -> Option<String> {
        self.0.borrow().value.clone()
    }
    fn set_default(&self, __v: Option<String>) {
        self.0.borrow_mut().value = __v;
    }
    fn get_value(&self) -> Option<String> {
        self.0.borrow().value.clone()
    }
    fn get_required(&self) -> bool {
        self.0.borrow().required
    }
    fn set_required(&self, __v: bool) {
        self.0.borrow_mut().required = __v;
    }
    fn get_min_length(&self) -> Option<i64> {
        self.0.borrow().min_length
    }
    fn set_min_length(&self, __v: Option<i64>) {
        self.0.borrow_mut().min_length = __v;
    }
    fn get_max_length(&self) -> Option<i64> {
        self.0.borrow().max_length
    }
    fn set_max_length(&self, __v: Option<i64>) {
        self.0.borrow_mut().max_length = __v;
    }
    fn get_row(&self) -> Option<i64> {
        self.0.borrow().row
    }
    fn set_row(&self, __v: Option<i64>) {
        __xlate_discord_check_row(__v);
        self.0.borrow_mut().row = __v;
    }
    fn get_id(&self) -> Option<i64> {
        self.0.borrow().id
    }
    fn set_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().id = __v;
    }
    fn width(&self) -> i64 {
        5
    }
    fn get_width(&self) -> i64 {
        5
    }
    fn into_item(self) -> __XlateUiItem {
        __XlateUiItem::TextInput(self)
    }
}
impl PartialEq for __XlateTextInput {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateTextInput {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateTextInput {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __t = self.0.borrow();
        write!(
            __f,
            "<TextInput label={:?} placeholder={:?} required={} id={:?}>",
            __t.label,
            __t.placeholder,
            if __t.required { "True" } else { "False" },
            __t.id
        )
    }
}

// ---- Item union (View / Modal children) ----
#[derive(Clone)]
#[allow(dead_code)]
enum __XlateUiItem {
    Button(__XlateButton),
    Select(__XlateSelect),
    TextInput(__XlateTextInput),
}
#[allow(dead_code)]
impl __XlateUiItem {
    fn width(&self) -> i64 {
        match self {
            __XlateUiItem::Button(__b) => __b.width(),
            __XlateUiItem::Select(__s) => __s.width(),
            __XlateUiItem::TextInput(__t) => __t.width(),
        }
    }
    fn row(&self) -> Option<i64> {
        match self {
            __XlateUiItem::Button(__b) => __b.get_row(),
            __XlateUiItem::Select(__s) => __s.get_row(),
            __XlateUiItem::TextInput(__t) => __t.get_row(),
        }
    }
    fn rendered_row(&self) -> Option<i64> {
        match self {
            __XlateUiItem::Button(__b) => __b.0.borrow().rendered_row,
            __XlateUiItem::Select(__s) => __s.0.borrow().rendered_row,
            __XlateUiItem::TextInput(__t) => __t.0.borrow().rendered_row,
        }
    }
    fn set_rendered_row(&self, __v: Option<i64>) {
        match self {
            __XlateUiItem::Button(__b) => __b.0.borrow_mut().rendered_row = __v,
            __XlateUiItem::Select(__s) => __s.0.borrow_mut().rendered_row = __v,
            __XlateUiItem::TextInput(__t) => __t.0.borrow_mut().rendered_row = __v,
        }
    }
    fn to_component_dict(&self) -> serde_json::Value {
        match self {
            __XlateUiItem::Button(__b) => __b.to_component_dict(),
            __XlateUiItem::Select(__s) => __s.to_component_dict(),
            __XlateUiItem::TextInput(__t) => __t.to_component_dict(),
        }
    }
    fn get_custom_id(&self) -> Option<String> {
        match self {
            __XlateUiItem::Button(__b) => __b.get_custom_id(),
            __XlateUiItem::Select(__s) => Some(__s.get_custom_id()),
            __XlateUiItem::TextInput(__t) => Some(__t.get_custom_id()),
        }
    }
    fn get_label(&self) -> Option<String> {
        match self {
            __XlateUiItem::Button(__b) => __b.get_label(),
            __XlateUiItem::Select(_) => None,
            __XlateUiItem::TextInput(__t) => __t.get_label(),
        }
    }
    fn get_disabled(&self) -> bool {
        match self {
            __XlateUiItem::Button(__b) => __b.get_disabled(),
            __XlateUiItem::Select(__s) => __s.get_disabled(),
            __XlateUiItem::TextInput(_) => false,
        }
    }
    fn set_disabled(&self, __v: bool) {
        match self {
            __XlateUiItem::Button(__b) => __b.set_disabled(__v),
            __XlateUiItem::Select(__s) => __s.set_disabled(__v),
            __XlateUiItem::TextInput(_) => {}
        }
    }
    fn get_row(&self) -> Option<i64> {
        self.row()
    }
    fn get_width(&self) -> i64 {
        self.width()
    }
    fn get_value(&self) -> Option<String> {
        match self {
            __XlateUiItem::TextInput(__t) => __t.get_value(),
            _ => None,
        }
    }
    fn get_default(&self) -> Option<String> {
        self.get_value()
    }
    fn get_placeholder(&self) -> Option<String> {
        match self {
            __XlateUiItem::Select(__s) => __s.get_placeholder(),
            __XlateUiItem::TextInput(__t) => __t.get_placeholder(),
            __XlateUiItem::Button(_) => None,
        }
    }
    fn into_item(self) -> __XlateUiItem {
        self
    }
}
impl PartialEq for __XlateUiItem {
    fn eq(&self, __other: &Self) -> bool {
        match (self, __other) {
            (__XlateUiItem::Button(__a), __XlateUiItem::Button(__b)) => __a == __b,
            (__XlateUiItem::Select(__a), __XlateUiItem::Select(__b)) => __a == __b,
            (__XlateUiItem::TextInput(__a), __XlateUiItem::TextInput(__b)) => __a == __b,
            _ => false,
        }
    }
}
impl std::fmt::Debug for __XlateUiItem {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateUiItem {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            __XlateUiItem::Button(__b) => write!(__f, "{}", __b),
            __XlateUiItem::Select(__s) => write!(__f, "{}", __s),
            __XlateUiItem::TextInput(__t) => write!(__f, "{}", __t),
        }
    }
}

// ---- View / LayoutView ----
#[allow(dead_code)]
struct __XlateViewInner {
    timeout: Option<f64>,
    children: Vec<__XlateUiItem>,
    weights: [i64; 5],
    layout: bool,
    stopped: Option<bool>,
    wait_started: bool,
    id: String,
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateView(std::rc::Rc<std::cell::RefCell<__XlateViewInner>>);
#[allow(dead_code)]
impl __XlateView {
    fn new(timeout: Option<f64>) -> Self {
        Self::with_layout(timeout, false)
    }
    fn new_layout(timeout: Option<f64>) -> Self {
        Self::with_layout(timeout, true)
    }
    fn with_layout(timeout: Option<f64>, layout: bool) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new(
            __XlateViewInner {
                timeout,
                children: Vec::new(),
                weights: [0; 5],
                layout,
                stopped: None,
                wait_started: false,
                id: __xlate_discord_auto_id(),
            },
        )))
    }
    // Initial (decorator / class-attribute) children: discord.py
    // computes row weights over children sorted by row (None last,
    // stable), while children order stays definition order.
    fn init_children(&self, __items: Vec<__XlateUiItem>) {
        {
            let mut __v = self.0.borrow_mut();
            if !__v.layout && __items.len() > 25 {
                __xlate_raise(
                    "TypeError",
                    "View cannot have more than 25 children".to_string(),
                );
            }
            if __v.layout && __items.len() > 40 {
                __xlate_raise(
                    "ValueError",
                    "maximum number of children exceeded (40)".to_string(),
                );
            }
            __v.children = __items;
        }
        if !self.0.borrow().layout {
            let mut __sorted: Vec<__XlateUiItem> = self.0.borrow().children.clone();
            __sorted.sort_by_key(|__i| __i.row().unwrap_or(i64::MAX));
            for __item in &__sorted {
                self.weights_add(__item);
            }
        }
    }
    fn weights_add(&self, __item: &__XlateUiItem) {
        let mut __v = self.0.borrow_mut();
        match __item.row() {
            Some(__r) => {
                // Python list indexing: negative wraps, >=5 IndexError
                // (reachable via Select row, which skips validation).
                let __idx = if __r < 0 { __r + 5 } else { __r };
                if !(0..5).contains(&__idx) {
                    drop(__v);
                    __xlate_raise("IndexError", "list index out of range".to_string());
                }
                let __total = __v.weights[__idx as usize] + __item.width();
                if __total > 5 {
                    drop(__v);
                    __xlate_raise(
                        "ValueError",
                        format!("item would not fit at row {} ({} > 5 width)", __r, __total),
                    );
                }
                __v.weights[__idx as usize] = __total;
                drop(__v);
                __item.set_rendered_row(Some(__r));
            }
            None => {
                let mut __found: Option<usize> = None;
                for (__i, __w) in __v.weights.iter().enumerate() {
                    if __w + __item.width() <= 5 {
                        __found = Some(__i);
                        break;
                    }
                }
                match __found {
                    Some(__i) => {
                        __v.weights[__i] += __item.width();
                        drop(__v);
                        __item.set_rendered_row(Some(__i as i64));
                    }
                    None => {
                        drop(__v);
                        __xlate_raise(
                            "ValueError",
                            "could not find open space for item".to_string(),
                        );
                    }
                }
            }
        }
    }
    fn add_item(&self, __item: __XlateUiItem) -> Self {
        {
            let __v = self.0.borrow();
            if __v.layout {
                if __v.children.len() >= 40 {
                    drop(__v);
                    __xlate_raise(
                        "ValueError",
                        "maximum number of children exceeded (40)".to_string(),
                    );
                }
            } else if __v.children.len() >= 25 {
                drop(__v);
                __xlate_raise(
                    "ValueError",
                    "maximum number of children exceeded".to_string(),
                );
            }
        }
        self.0.borrow_mut().children.push(__item.clone());
        if !self.0.borrow().layout {
            // On weights error discord.py removes the item again.
            let __result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                self.weights_add(&__item)
            }));
            if let Err(__e) = __result {
                let mut __v = self.0.borrow_mut();
                if let Some(__pos) = __v.children.iter().position(|__c| __c == &__item) {
                    __v.children.remove(__pos);
                }
                drop(__v);
                std::panic::resume_unwind(__e);
            }
        }
        self.clone()
    }
    fn remove_item(&self, __item: &__XlateUiItem) -> Self {
        let __removed = {
            let mut __v = self.0.borrow_mut();
            match __v.children.iter().position(|__c| __c == __item) {
                Some(__pos) => {
                    __v.children.remove(__pos);
                    true
                }
                None => false,
            }
        };
        if __removed && !self.0.borrow().layout {
            if let Some(__r) = __item.rendered_row() {
                let __idx = if __r < 0 { __r + 5 } else { __r };
                if (0..5).contains(&__idx) {
                    self.0.borrow_mut().weights[__idx as usize] -= __item.width();
                }
                __item.set_rendered_row(None);
            }
        }
        self.clone()
    }
    fn clear_items(&self) -> Self {
        let mut __v = self.0.borrow_mut();
        __v.children.clear();
        __v.weights = [0; 5];
        drop(__v);
        self.clone()
    }
    fn get_children(&self) -> Vec<__XlateUiItem> {
        self.0.borrow().children.clone()
    }
    fn get_timeout(&self) -> Option<f64> {
        self.0.borrow().timeout
    }
    fn set_timeout(&self, __v: Option<f64>) {
        self.0.borrow_mut().timeout = __v;
    }
    fn get_id(&self) -> String {
        self.0.borrow().id.clone()
    }
    fn to_components(&self) -> serde_json::Value {
        let __v = self.0.borrow();
        if __v.layout {
            return serde_json::Value::Array(
                __v.children
                    .iter()
                    .map(|__c| __c.to_component_dict())
                    .collect(),
            );
        }
        let mut __children: Vec<__XlateUiItem> = __v.children.clone();
        drop(__v);
        __children.sort_by_key(|__c| __c.rendered_row().filter(|__r| *__r != 0).unwrap_or(0));
        let mut __out: Vec<serde_json::Value> = Vec::new();
        let mut __cur_row: Option<i64> = None;
        let mut __cur: Vec<serde_json::Value> = Vec::new();
        for __child in &__children {
            let __row = __child.rendered_row().filter(|__r| *__r != 0).unwrap_or(0);
            if __cur_row != Some(__row) {
                if !__cur.is_empty() {
                    let mut __m = serde_json::Map::new();
                    __m.insert("type".to_string(), serde_json::json!(1));
                    __m.insert(
                        "components".to_string(),
                        serde_json::Value::Array(std::mem::take(&mut __cur)),
                    );
                    __out.push(serde_json::Value::Object(__m));
                }
                __cur_row = Some(__row);
            }
            __cur.push(__child.to_component_dict());
        }
        if !__cur.is_empty() {
            let mut __m = serde_json::Map::new();
            __m.insert("type".to_string(), serde_json::json!(1));
            __m.insert("components".to_string(), serde_json::Value::Array(__cur));
            __out.push(serde_json::Value::Object(__m));
        }
        serde_json::Value::Array(__out)
    }
    fn stop(&self) {
        let mut __v = self.0.borrow_mut();
        if __v.wait_started && __v.stopped.is_none() {
            __v.stopped = Some(false);
        }
    }
    fn is_finished(&self) -> bool {
        self.0.borrow().stopped.is_some()
    }
    fn wait(&self) -> bool {
        // Partial: no transport, so the timeout task discord.py
        // starts on send is modelled by sleeping here. stop() before
        // wait() has no effect, matching discord.py without a
        // running loop future (oracle-measured).
        {
            let mut __v = self.0.borrow_mut();
            if let Some(__done) = __v.stopped {
                return __done;
            }
            __v.wait_started = true;
        }
        match self.0.borrow().timeout {
            Some(__t) => {
                if __t > 0.0 {
                    std::thread::sleep(std::time::Duration::from_secs_f64(__t));
                }
                let mut __v = self.0.borrow_mut();
                if __v.stopped.is_none() {
                    __v.stopped = Some(true);
                }
                __v.stopped.unwrap_or(true)
            }
            None => loop {
                std::thread::sleep(std::time::Duration::from_secs(3600));
            },
        }
    }
}
impl PartialEq for __XlateView {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateView {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateView {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __v = self.0.borrow();
        write!(
            __f,
            "<{} timeout={} children={}>",
            if __v.layout { "LayoutView" } else { "View" },
            match __v.timeout {
                Some(__t) => format!("{}", __t),
                None => "None".to_string(),
            },
            __v.children.len()
        )
    }
}

// ---- Modal ----
#[allow(dead_code)]
struct __XlateModalInner {
    title: String,
    custom_id: String,
    timeout: Option<f64>,
    children: Vec<__XlateUiItem>,
    stopped: Option<bool>,
    wait_started: bool,
    id: String,
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateModal(std::rc::Rc<std::cell::RefCell<__XlateModalInner>>);
#[allow(dead_code)]
impl __XlateModal {
    fn new(title: Option<String>, timeout: Option<f64>, custom_id: Option<String>) -> Self {
        let title = match title {
            Some(__t) => __t,
            None => __xlate_raise("ValueError", "Modal must have a title".to_string()),
        };
        Self(std::rc::Rc::new(std::cell::RefCell::new(
            __XlateModalInner {
                title,
                custom_id: custom_id.unwrap_or_else(__xlate_discord_auto_id),
                timeout,
                children: Vec::new(),
                stopped: None,
                wait_started: false,
                id: __xlate_discord_auto_id(),
            },
        )))
    }
    fn init_children(&self, __items: Vec<__XlateUiItem>) {
        self.0.borrow_mut().children = __items;
    }
    fn add_item(&self, __item: __XlateUiItem) -> Self {
        {
            let __m = self.0.borrow();
            if __m.children.len() >= 5 {
                drop(__m);
                __xlate_raise(
                    "ValueError",
                    "maximum number of children exceeded (5)".to_string(),
                );
            }
        }
        self.0.borrow_mut().children.push(__item);
        self.clone()
    }
    fn remove_item(&self, __item: &__XlateUiItem) -> Self {
        let mut __m = self.0.borrow_mut();
        if let Some(__pos) = __m.children.iter().position(|__c| __c == __item) {
            __m.children.remove(__pos);
        }
        drop(__m);
        self.clone()
    }
    fn clear_items(&self) -> Self {
        self.0.borrow_mut().children.clear();
        self.clone()
    }
    fn get_children(&self) -> Vec<__XlateUiItem> {
        self.0.borrow().children.clone()
    }
    fn get_title(&self) -> String {
        self.0.borrow().title.clone()
    }
    fn set_title(&self, __v: String) {
        self.0.borrow_mut().title = __v;
    }
    fn get_custom_id(&self) -> String {
        self.0.borrow().custom_id.clone()
    }
    fn set_custom_id(&self, __v: String) {
        self.0.borrow_mut().custom_id = __v;
    }
    fn get_timeout(&self) -> Option<f64> {
        self.0.borrow().timeout
    }
    fn set_timeout(&self, __v: Option<f64>) {
        self.0.borrow_mut().timeout = __v;
    }
    fn get_id(&self) -> String {
        self.0.borrow().id.clone()
    }
    fn to_components(&self) -> serde_json::Value {
        let mut __children: Vec<__XlateUiItem> = self.0.borrow().children.clone();
        // key: item._rendered_row or item.row or 0 (stable sort)
        __children.sort_by_key(|__c| {
            __c.rendered_row()
                .filter(|__r| *__r != 0)
                .or_else(|| __c.row())
                .unwrap_or(0)
        });
        let mut __out: Vec<serde_json::Value> = Vec::new();
        for __child in &__children {
            match __child {
                __XlateUiItem::Select(_) | __XlateUiItem::TextInput(_) => {
                    let mut __m = serde_json::Map::new();
                    __m.insert("type".to_string(), serde_json::json!(1));
                    __m.insert(
                        "components".to_string(),
                        serde_json::Value::Array(vec![__child.to_component_dict()]),
                    );
                    __out.push(serde_json::Value::Object(__m));
                }
                __XlateUiItem::Button(_) => {
                    __out.push(__child.to_component_dict());
                }
            }
        }
        serde_json::Value::Array(__out)
    }
    fn to_dict(&self) -> serde_json::Value {
        let (__cid, __title) = {
            let __m = self.0.borrow();
            (__m.custom_id.clone(), __m.title.clone())
        };
        let mut __out = serde_json::Map::new();
        __out.insert("custom_id".to_string(), serde_json::Value::String(__cid));
        __out.insert("title".to_string(), serde_json::Value::String(__title));
        __out.insert("components".to_string(), self.to_components());
        serde_json::Value::Object(__out)
    }
    fn stop(&self) {
        let mut __m = self.0.borrow_mut();
        if __m.wait_started && __m.stopped.is_none() {
            __m.stopped = Some(false);
        }
    }
    fn is_finished(&self) -> bool {
        self.0.borrow().stopped.is_some()
    }
    fn wait(&self) -> bool {
        {
            let mut __m = self.0.borrow_mut();
            if let Some(__done) = __m.stopped {
                return __done;
            }
            __m.wait_started = true;
        }
        match self.0.borrow().timeout {
            Some(__t) => {
                if __t > 0.0 {
                    std::thread::sleep(std::time::Duration::from_secs_f64(__t));
                }
                let mut __m = self.0.borrow_mut();
                if __m.stopped.is_none() {
                    __m.stopped = Some(true);
                }
                __m.stopped.unwrap_or(true)
            }
            None => loop {
                std::thread::sleep(std::time::Duration::from_secs(3600));
            },
        }
    }
}
impl PartialEq for __XlateModal {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateModal {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateModal {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __m = self.0.borrow();
        write!(
            __f,
            "<Modal timeout={} children={}>",
            match __m.timeout {
                Some(__t) => format!("{}", __t),
                None => "None".to_string(),
            },
            __m.children.len()
        )
    }
}

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import logging (mapped)

// import os (mapped)

// import re (mapped)

// import uuid (mapped)

// import datetime (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `zoneinfo` has no Rust mapping (core/support/server_assist/features/timed.py:11:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/server_assist/features/timed.py:13:0)

pub use crate::core::support::panel_v2::as_panel_v2;
// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): edit_panel_v2 (core/support/server_assist/features/timed.py:15:0)

pub use crate::core::support::server_assist::Feature;
// UNIMPLEMENTED: project import `core.support.server_assist` has unresolved symbol(s): get_settings, update_settings (core/support/server_assist/features/timed.py:16:0)

pub use crate::core::support::server_assist::ui::notice_line;
// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistFeatureView, channel_label (core/support/server_assist/features/timed.py:17:0)

// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistChannelSelect, AssistToggleButton, channel_permission_check, required_field (core/support/server_assist/features/timed.py:18:0)

pub use crate::core::support::messages::ASSIST_MANAGE_REQUIRED;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.server_assist.features.timed"))
}

pub const KEY: &str = "timed";

pub const MAX_SCHEDULES: i64 = 10;

pub const MAX_REMINDERS: i64 = 25;

pub fn __data_TIME_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"^([01]?\\d|2[0-3]):([0-5]\\d)$"))
}

pub fn __data_RELATIVE_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"^(\\d+)\\s*(秒|s|分|m|時間|h|日|d)?$"))
}

pub const REMINDER_MIN_SECONDS: i64 = 30;

pub fn __data_REMINDER_MAX_SECONDS() -> &'static i64 {
    static DATA: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    DATA.get_or_init(|| 30 * 24 * 3600)
}

pub const REMINDER_STALE_DAYS: i64 = 7;

pub const CATCHUP_MINUTES: i64 = 2;

pub fn parse_time(value: String) -> Option<(i64, i64)> {
    let mut r#match = __data_TIME_RE().fullmatch(
        &{
            let __v = (value).clone();
            if !__v.is_empty() {
                __v
            } else {
                ""
            }
        }
        .strip(),
    );
    if !((r#match).is_some()) {
        return None;
    }
    Some((
        __xlate_parse_int(&r#match.as_ref().unwrap().group(1)),
        __xlate_parse_int(&r#match.as_ref().unwrap().group(2)),
    ))
}

// UNIMPLEMENTED: function `_normalize` has unannotated parameter(s): raw (core/support/server_assist/features/timed.py:53:0)

pub fn parse_relative_time(value: String) -> Option<__XlateTimedelta> {
    let mut r#match = __data_RELATIVE_RE().fullmatch(
        &{
            let __v = (value).clone();
            if !__v.is_empty() {
                __v
            } else {
                ""
            }
        }
        .strip(),
    );
    if !((r#match).is_some()) {
        return None;
    }
    let mut amount = __xlate_parse_int(&r#match.as_ref().unwrap().group(1));
    let mut unit = {
        let __v = (r#match.as_ref().unwrap().group(2)).clone();
        if !__v.is_empty() {
            __v
        } else {
            "分"
        }
    };
    let mut seconds = amount
        * HashMap::from([
            ("秒".to_string(), 1),
            ("s".to_string(), 1),
            ("分".to_string(), 60),
            ("m".to_string(), 60),
            ("時間".to_string(), 3600),
            ("h".to_string(), 3600),
            ("日".to_string(), 86400),
            ("d".to_string(), 86400),
        ])
        .get(unit as usize)
        .unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string()))
        .clone();
    if !({
        let __cmp_0 = seconds;
        (REMINDER_MIN_SECONDS <= __cmp_0) && (__cmp_0 <= __data_REMINDER_MAX_SECONDS())
    }) {
        return None;
    }
    Some(__XlateTimedelta::from_parts(0, seconds, 0, 0, 0, 0, 0))
}

// UNIMPLEMENTED: function `_parse_due_at` has unannotated parameter(s): value (core/support/server_assist/features/timed.py:83:0)

// UNIMPLEMENTED: function `_normalize_reminder` has unannotated parameter(s): raw (core/support/server_assist/features/timed.py:93:0)

// UNIMPLEMENTED: function settings: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/timed.py:110:0)

// UNIMPLEMENTED: function `_save` has unannotated parameter(s): schedules (core/support/server_assist/features/timed.py:140:0)

// UNIMPLEMENTED: function `_save_reminders` has unannotated parameter(s): reminders (core/support/server_assist/features/timed.py:144:0)

// UNIMPLEMENTED: function `due_schedules` has unannotated parameter(s): current (core/support/server_assist/features/timed.py:148:0)

// UNIMPLEMENTED: function `send_due` has unannotated parameter(s): guild, current (core/support/server_assist/features/timed.py:162:0)

// UNIMPLEMENTED: function `due_reminders` has unannotated parameter(s): current (core/support/server_assist/features/timed.py:197:0)

// UNIMPLEMENTED: function `send_due_reminders` has unannotated parameter(s): guild, current (core/support/server_assist/features/timed.py:206:0)

// UNIMPLEMENTED: function `_runner` has unannotated parameter(s): cog (core/support/server_assist/features/timed.py:250:0)

// UNIMPLEMENTED: function `start_tasks` has unannotated parameter(s): cog (core/support/server_assist/features/timed.py:263:0)

// UNIMPLEMENTED: class TimedScheduleSelect: inheritance from discord.ui.Select is not supported in v1 (core/support/server_assist/features/timed.py:268:0)

#[derive(Clone)]
pub struct TimedAddButton {
    pub __base: __XlateButton,
}
impl TimedAddButton {
    pub fn new() -> Self {
        let __base: __XlateButton =
            __XlateButton::new(2i64, None, false, None, None, None, None, None, None);
        let mut __this = Self { __base };
        __this.__base = {
            let __ui_1 = Some("告知を追加".to_string());
            let __ui_2 = 3i64;
            let __ui_3 = Some(2);
            __XlateButton::new(__ui_2, __ui_1, false, None, None, None, __ui_3, None, None)
        };
        __this
    }
    pub fn to_component_dict(&self) -> serde_json::Value {
        self.__base.to_component_dict()
    }
    pub fn into_item(&self) -> __XlateUiItem {
        self.__base.clone().into_item()
    }
    pub fn get_label(&self) -> Option<String> {
        self.__base.get_label()
    }
    pub fn set_label(&self, __v: Option<String>) {
        self.__base.set_label(__v)
    }
    pub fn get_custom_id(&self) -> Option<String> {
        self.__base.get_custom_id()
    }
    pub fn set_custom_id(&self, __v: Option<String>) {
        self.__base.set_custom_id(__v)
    }
    pub fn get_url(&self) -> Option<String> {
        self.__base.get_url()
    }
    pub fn set_url(&self, __v: Option<String>) {
        self.__base.set_url(__v)
    }
    pub fn get_style(&self) -> i64 {
        self.__base.get_style()
    }
    pub fn set_style(&self, __v: i64) {
        self.__base.set_style(__v)
    }
    pub fn get_disabled(&self) -> bool {
        self.__base.get_disabled()
    }
    pub fn set_disabled(&self, __v: bool) {
        self.__base.set_disabled(__v)
    }
    pub fn get_emoji(&self) -> Option<__XlatePartialEmoji> {
        self.__base.get_emoji()
    }
    pub fn set_emoji(&self, __v: Option<__XlatePartialEmoji>) {
        self.__base.set_emoji(__v)
    }
    pub fn get_row(&self) -> Option<i64> {
        self.__base.get_row()
    }
    pub fn set_row(&self, __v: Option<i64>) {
        self.__base.set_row(__v)
    }
    pub fn get_sku_id(&self) -> Option<i64> {
        self.__base.get_sku_id()
    }
    pub fn set_sku_id(&self, __v: Option<i64>) {
        self.__base.set_sku_id(__v)
    }
    pub fn get_id(&self) -> Option<i64> {
        self.__base.get_id()
    }
    pub fn set_id(&self, __v: Option<i64>) {
        self.__base.set_id(__v)
    }
    pub fn get_width(&self) -> i64 {
        self.__base.get_width()
    }
    // UNIMPLEMENTED: function `callback` has unannotated parameter(s): interaction (core/support/server_assist/features/timed.py:295:4)
}

#[derive(Clone)]
pub struct TimedEditButton {
    pub __base: __XlateButton,
}
impl TimedEditButton {
    pub fn new() -> Self {
        let __base: __XlateButton =
            __XlateButton::new(2i64, None, false, None, None, None, None, None, None);
        let mut __this = Self { __base };
        __this.__base = {
            let __ui_4 = Some("編集".to_string());
            let __ui_5 = 1i64;
            let __ui_6 = Some(2);
            __XlateButton::new(__ui_5, __ui_4, false, None, None, None, __ui_6, None, None)
        };
        __this
    }
    pub fn to_component_dict(&self) -> serde_json::Value {
        self.__base.to_component_dict()
    }
    pub fn into_item(&self) -> __XlateUiItem {
        self.__base.clone().into_item()
    }
    pub fn get_label(&self) -> Option<String> {
        self.__base.get_label()
    }
    pub fn set_label(&self, __v: Option<String>) {
        self.__base.set_label(__v)
    }
    pub fn get_custom_id(&self) -> Option<String> {
        self.__base.get_custom_id()
    }
    pub fn set_custom_id(&self, __v: Option<String>) {
        self.__base.set_custom_id(__v)
    }
    pub fn get_url(&self) -> Option<String> {
        self.__base.get_url()
    }
    pub fn set_url(&self, __v: Option<String>) {
        self.__base.set_url(__v)
    }
    pub fn get_style(&self) -> i64 {
        self.__base.get_style()
    }
    pub fn set_style(&self, __v: i64) {
        self.__base.set_style(__v)
    }
    pub fn get_disabled(&self) -> bool {
        self.__base.get_disabled()
    }
    pub fn set_disabled(&self, __v: bool) {
        self.__base.set_disabled(__v)
    }
    pub fn get_emoji(&self) -> Option<__XlatePartialEmoji> {
        self.__base.get_emoji()
    }
    pub fn set_emoji(&self, __v: Option<__XlatePartialEmoji>) {
        self.__base.set_emoji(__v)
    }
    pub fn get_row(&self) -> Option<i64> {
        self.__base.get_row()
    }
    pub fn set_row(&self, __v: Option<i64>) {
        self.__base.set_row(__v)
    }
    pub fn get_sku_id(&self) -> Option<i64> {
        self.__base.get_sku_id()
    }
    pub fn set_sku_id(&self, __v: Option<i64>) {
        self.__base.set_sku_id(__v)
    }
    pub fn get_id(&self) -> Option<i64> {
        self.__base.get_id()
    }
    pub fn set_id(&self, __v: Option<i64>) {
        self.__base.set_id(__v)
    }
    pub fn get_width(&self) -> i64 {
        self.__base.get_width()
    }
    // UNIMPLEMENTED: function `callback` has unannotated parameter(s): interaction (core/support/server_assist/features/timed.py:312:4)
}

#[derive(Clone)]
pub struct TimedDeleteButton {
    pub __base: __XlateButton,
}
impl TimedDeleteButton {
    pub fn new() -> Self {
        let __base: __XlateButton =
            __XlateButton::new(2i64, None, false, None, None, None, None, None, None);
        let mut __this = Self { __base };
        __this.__base = {
            let __ui_7 = Some("削除".to_string());
            let __ui_8 = 4i64;
            let __ui_9 = Some(2);
            __XlateButton::new(__ui_8, __ui_7, false, None, None, None, __ui_9, None, None)
        };
        __this
    }
    pub fn to_component_dict(&self) -> serde_json::Value {
        self.__base.to_component_dict()
    }
    pub fn into_item(&self) -> __XlateUiItem {
        self.__base.clone().into_item()
    }
    pub fn get_label(&self) -> Option<String> {
        self.__base.get_label()
    }
    pub fn set_label(&self, __v: Option<String>) {
        self.__base.set_label(__v)
    }
    pub fn get_custom_id(&self) -> Option<String> {
        self.__base.get_custom_id()
    }
    pub fn set_custom_id(&self, __v: Option<String>) {
        self.__base.set_custom_id(__v)
    }
    pub fn get_url(&self) -> Option<String> {
        self.__base.get_url()
    }
    pub fn set_url(&self, __v: Option<String>) {
        self.__base.set_url(__v)
    }
    pub fn get_style(&self) -> i64 {
        self.__base.get_style()
    }
    pub fn set_style(&self, __v: i64) {
        self.__base.set_style(__v)
    }
    pub fn get_disabled(&self) -> bool {
        self.__base.get_disabled()
    }
    pub fn set_disabled(&self, __v: bool) {
        self.__base.set_disabled(__v)
    }
    pub fn get_emoji(&self) -> Option<__XlatePartialEmoji> {
        self.__base.get_emoji()
    }
    pub fn set_emoji(&self, __v: Option<__XlatePartialEmoji>) {
        self.__base.set_emoji(__v)
    }
    pub fn get_row(&self) -> Option<i64> {
        self.__base.get_row()
    }
    pub fn set_row(&self, __v: Option<i64>) {
        self.__base.set_row(__v)
    }
    pub fn get_sku_id(&self) -> Option<i64> {
        self.__base.get_sku_id()
    }
    pub fn set_sku_id(&self, __v: Option<i64>) {
        self.__base.set_sku_id(__v)
    }
    pub fn get_id(&self) -> Option<i64> {
        self.__base.get_id()
    }
    pub fn set_id(&self, __v: Option<i64>) {
        self.__base.set_id(__v)
    }
    pub fn get_width(&self) -> i64 {
        self.__base.get_width()
    }
    // UNIMPLEMENTED: function `callback` has unannotated parameter(s): interaction (core/support/server_assist/features/timed.py:328:4)
}

// UNIMPLEMENTED: class TimedModal: inheritance from discord.ui.Modal is not supported in v1 (core/support/server_assist/features/timed.py:345:0)

// UNIMPLEMENTED: class ReminderModal: inheritance from discord.ui.Modal is not supported in v1 (core/support/server_assist/features/timed.py:409:0)

#[derive(Clone)]
pub struct ReminderAddButton {
    pub __base: __XlateButton,
}
impl ReminderAddButton {
    pub fn new() -> Self {
        let __base: __XlateButton =
            __XlateButton::new(2i64, None, false, None, None, None, None, None, None);
        let mut __this = Self { __base };
        __this.__base = {
            let __ui_10 = Some("リマインダーを追加".to_string());
            let __ui_11 = 3i64;
            let __ui_12 = Some(3);
            __XlateButton::new(
                __ui_11, __ui_10, false, None, None, None, __ui_12, None, None,
            )
        };
        __this
    }
    pub fn to_component_dict(&self) -> serde_json::Value {
        self.__base.to_component_dict()
    }
    pub fn into_item(&self) -> __XlateUiItem {
        self.__base.clone().into_item()
    }
    pub fn get_label(&self) -> Option<String> {
        self.__base.get_label()
    }
    pub fn set_label(&self, __v: Option<String>) {
        self.__base.set_label(__v)
    }
    pub fn get_custom_id(&self) -> Option<String> {
        self.__base.get_custom_id()
    }
    pub fn set_custom_id(&self, __v: Option<String>) {
        self.__base.set_custom_id(__v)
    }
    pub fn get_url(&self) -> Option<String> {
        self.__base.get_url()
    }
    pub fn set_url(&self, __v: Option<String>) {
        self.__base.set_url(__v)
    }
    pub fn get_style(&self) -> i64 {
        self.__base.get_style()
    }
    pub fn set_style(&self, __v: i64) {
        self.__base.set_style(__v)
    }
    pub fn get_disabled(&self) -> bool {
        self.__base.get_disabled()
    }
    pub fn set_disabled(&self, __v: bool) {
        self.__base.set_disabled(__v)
    }
    pub fn get_emoji(&self) -> Option<__XlatePartialEmoji> {
        self.__base.get_emoji()
    }
    pub fn set_emoji(&self, __v: Option<__XlatePartialEmoji>) {
        self.__base.set_emoji(__v)
    }
    pub fn get_row(&self) -> Option<i64> {
        self.__base.get_row()
    }
    pub fn set_row(&self, __v: Option<i64>) {
        self.__base.set_row(__v)
    }
    pub fn get_sku_id(&self) -> Option<i64> {
        self.__base.get_sku_id()
    }
    pub fn set_sku_id(&self, __v: Option<i64>) {
        self.__base.set_sku_id(__v)
    }
    pub fn get_id(&self) -> Option<i64> {
        self.__base.get_id()
    }
    pub fn set_id(&self, __v: Option<i64>) {
        self.__base.set_id(__v)
    }
    pub fn get_width(&self) -> i64 {
        self.__base.get_width()
    }
    // UNIMPLEMENTED: function `callback` has unannotated parameter(s): interaction (core/support/server_assist/features/timed.py:464:4)
}

// UNIMPLEMENTED: class ReminderDeleteSelect: inheritance from discord.ui.Select is not supported in v1 (core/support/server_assist/features/timed.py:475:0)

// UNIMPLEMENTED: class ReminderDeleteView: inheritance from discord.ui.View is not supported in v1 (core/support/server_assist/features/timed.py:507:0)

#[derive(Clone)]
pub struct ReminderDeleteButton {
    pub __base: __XlateButton,
}
impl ReminderDeleteButton {
    pub fn new() -> Self {
        let __base: __XlateButton =
            __XlateButton::new(2i64, None, false, None, None, None, None, None, None);
        let mut __this = Self { __base };
        __this.__base = {
            let __ui_13 = Some("リマインダーを削除".to_string());
            let __ui_14 = 4i64;
            let __ui_15 = Some(3);
            __XlateButton::new(
                __ui_14, __ui_13, false, None, None, None, __ui_15, None, None,
            )
        };
        __this
    }
    pub fn to_component_dict(&self) -> serde_json::Value {
        self.__base.to_component_dict()
    }
    pub fn into_item(&self) -> __XlateUiItem {
        self.__base.clone().into_item()
    }
    pub fn get_label(&self) -> Option<String> {
        self.__base.get_label()
    }
    pub fn set_label(&self, __v: Option<String>) {
        self.__base.set_label(__v)
    }
    pub fn get_custom_id(&self) -> Option<String> {
        self.__base.get_custom_id()
    }
    pub fn set_custom_id(&self, __v: Option<String>) {
        self.__base.set_custom_id(__v)
    }
    pub fn get_url(&self) -> Option<String> {
        self.__base.get_url()
    }
    pub fn set_url(&self, __v: Option<String>) {
        self.__base.set_url(__v)
    }
    pub fn get_style(&self) -> i64 {
        self.__base.get_style()
    }
    pub fn set_style(&self, __v: i64) {
        self.__base.set_style(__v)
    }
    pub fn get_disabled(&self) -> bool {
        self.__base.get_disabled()
    }
    pub fn set_disabled(&self, __v: bool) {
        self.__base.set_disabled(__v)
    }
    pub fn get_emoji(&self) -> Option<__XlatePartialEmoji> {
        self.__base.get_emoji()
    }
    pub fn set_emoji(&self, __v: Option<__XlatePartialEmoji>) {
        self.__base.set_emoji(__v)
    }
    pub fn get_row(&self) -> Option<i64> {
        self.__base.get_row()
    }
    pub fn set_row(&self, __v: Option<i64>) {
        self.__base.set_row(__v)
    }
    pub fn get_sku_id(&self) -> Option<i64> {
        self.__base.get_sku_id()
    }
    pub fn set_sku_id(&self, __v: Option<i64>) {
        self.__base.set_sku_id(__v)
    }
    pub fn get_id(&self) -> Option<i64> {
        self.__base.get_id()
    }
    pub fn set_id(&self, __v: Option<i64>) {
        self.__base.set_id(__v)
    }
    pub fn get_width(&self) -> i64 {
        self.__base.get_width()
    }
    // UNIMPLEMENTED: function `callback` has unannotated parameter(s): interaction (core/support/server_assist/features/timed.py:517:4)
}

// UNIMPLEMENTED: class TimedSettingsView: inheritance from AssistFeatureView is not supported in v1 (core/support/server_assist/features/timed.py:529:0)

// UNIMPLEMENTED: function `build_view` has unannotated parameter(s): cog (core/support/server_assist/features/timed.py:588:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // UNIMPLEMENTED: except handler for unmodeled exception `ZoneInfoNotFoundError` is unsupported (inheritance hierarchy cannot be verified statically) (core/support/server_assist/features/timed.py:32:0)
        let mut FEATURE = Feature::new(
            KEY.to_string(),
            "タイマー告知".to_string(),
            "毎日決まった時刻の告知と、「10分後」などの一回限りのリマインダーを投稿します。"
                .to_string(),
            100,
            "core.support.server_assist.features.timed".to_string(),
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
