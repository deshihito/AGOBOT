//! Warning panel: record a warning, log it, and notify the member.

use std::collections::HashMap;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
fn __get_or(v: &serde_json::Value, k: &str, default: serde_json::Value) -> serde_json::Value {
    v.get(k).cloned().unwrap_or(default)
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

// ===== discord.py UI runtime (2.7.1 payload semantics) =====
pub fn __xlate_discord_auto_id() -> String {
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
pub fn __xlate_discord_check_row(__row: Option<i64>) {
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
pub struct __XlatePartialEmoji {
    name: String,
    id: Option<i64>,
    animated: bool,
}
#[allow(dead_code)]
impl __XlatePartialEmoji {
    pub fn new(name: String, animated: bool, id: Option<i64>) -> Self {
        Self { name, id, animated }
    }
    pub fn from_str(__s: String) -> Self {
        // PartialEmoji.from_str does not parse <:name:id> in 2.7.1;
        // the whole string becomes the name (oracle-measured).
        Self {
            name: __s,
            id: None,
            animated: false,
        }
    }
    pub fn to_dict(&self) -> serde_json::Value {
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
    pub fn get_name(&self) -> String {
        self.name.clone()
    }
    pub fn set_name(&mut self, __v: String) {
        self.name = __v;
    }
    pub fn get_id(&self) -> Option<i64> {
        self.id
    }
    pub fn set_id(&mut self, __v: Option<i64>) {
        self.id = __v;
    }
    pub fn get_animated(&self) -> bool {
        self.animated
    }
    pub fn set_animated(&mut self, __v: bool) {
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
pub struct __XlateSelectDefaultValue {
    id: i64,
    kind: String,
}
#[allow(dead_code)]
impl __XlateSelectDefaultValue {
    pub fn new(id: i64, kind: String) -> Self {
        Self { id, kind }
    }
    pub fn to_dict(&self) -> serde_json::Value {
        let mut __m = serde_json::Map::new();
        __m.insert("id".to_string(), serde_json::json!(self.id));
        __m.insert(
            "type".to_string(),
            serde_json::Value::String(self.kind.clone()),
        );
        serde_json::Value::Object(__m)
    }
    pub fn get_id(&self) -> i64 {
        self.id
    }
    pub fn set_id(&mut self, __v: i64) {
        self.id = __v;
    }
    pub fn get_type(&self) -> String {
        self.kind.clone()
    }
    pub fn set_type(&mut self, __v: String) {
        self.kind = __v;
    }
}

// ---- Button ----
#[allow(dead_code)]
pub struct __XlateButtonInner {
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
pub struct __XlateButton(std::rc::Rc<std::cell::RefCell<__XlateButtonInner>>);
#[allow(dead_code)]
impl __XlateButton {
    pub fn new(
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
    pub fn to_component_dict(&self) -> serde_json::Value {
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
    pub fn get_style(&self) -> i64 {
        self.0.borrow().style
    }
    pub fn set_style(&self, __v: i64) {
        self.0.borrow_mut().style = __v;
    }
    pub fn get_label(&self) -> Option<String> {
        self.0.borrow().label.clone()
    }
    pub fn set_label(&self, __v: Option<String>) {
        self.0.borrow_mut().label = __v;
    }
    pub fn get_disabled(&self) -> bool {
        self.0.borrow().disabled
    }
    pub fn set_disabled(&self, __v: bool) {
        self.0.borrow_mut().disabled = __v;
    }
    pub fn get_custom_id(&self) -> Option<String> {
        self.0.borrow().custom_id.clone()
    }
    pub fn set_custom_id(&self, __v: Option<String>) {
        self.0.borrow_mut().custom_id = __v;
    }
    pub fn get_url(&self) -> Option<String> {
        self.0.borrow().url.clone()
    }
    pub fn set_url(&self, __v: Option<String>) {
        self.0.borrow_mut().url = __v;
    }
    pub fn get_emoji(&self) -> Option<__XlatePartialEmoji> {
        self.0.borrow().emoji.clone()
    }
    pub fn set_emoji(&self, __v: Option<__XlatePartialEmoji>) {
        self.0.borrow_mut().emoji = __v;
    }
    pub fn get_row(&self) -> Option<i64> {
        self.0.borrow().row
    }
    pub fn set_row(&self, __v: Option<i64>) {
        __xlate_discord_check_row(__v);
        self.0.borrow_mut().row = __v;
    }
    pub fn get_sku_id(&self) -> Option<i64> {
        self.0.borrow().sku_id
    }
    pub fn set_sku_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().sku_id = __v;
    }
    pub fn get_id(&self) -> Option<i64> {
        self.0.borrow().id
    }
    pub fn set_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().id = __v;
    }
    pub fn width(&self) -> i64 {
        1
    }
    pub fn get_width(&self) -> i64 {
        1
    }
    pub fn into_item(self) -> __XlateUiItem {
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
pub struct __XlateSelectInner {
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
pub struct __XlateSelect(std::rc::Rc<std::cell::RefCell<__XlateSelectInner>>);
#[allow(dead_code)]
impl __XlateSelect {
    pub fn new(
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
    pub fn to_component_dict(&self) -> serde_json::Value {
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
    pub fn append_option(&self, __option: __XlateSelectOption) {
        let mut __s = self.0.borrow_mut();
        if __s.options.len() >= 25 {
            __xlate_raise(
                "ValueError",
                "maximum number of options already provided (25)".to_string(),
            );
        }
        __s.options.push(__option);
    }
    pub fn get_custom_id(&self) -> String {
        self.0.borrow().custom_id.clone()
    }
    pub fn set_custom_id(&self, __v: String) {
        self.0.borrow_mut().custom_id = __v;
    }
    pub fn get_placeholder(&self) -> Option<String> {
        self.0.borrow().placeholder.clone()
    }
    pub fn set_placeholder(&self, __v: Option<String>) {
        self.0.borrow_mut().placeholder = __v;
    }
    pub fn get_min_values(&self) -> i64 {
        self.0.borrow().min_values
    }
    pub fn set_min_values(&self, __v: i64) {
        self.0.borrow_mut().min_values = __v;
    }
    pub fn get_max_values(&self) -> i64 {
        self.0.borrow().max_values
    }
    pub fn set_max_values(&self, __v: i64) {
        self.0.borrow_mut().max_values = __v;
    }
    pub fn get_disabled(&self) -> bool {
        self.0.borrow().disabled
    }
    pub fn set_disabled(&self, __v: bool) {
        self.0.borrow_mut().disabled = __v;
    }
    pub fn get_required(&self) -> bool {
        self.0.borrow().required
    }
    pub fn set_required(&self, __v: bool) {
        self.0.borrow_mut().required = __v;
    }
    pub fn get_options(&self) -> Vec<__XlateSelectOption> {
        self.0.borrow().options.clone()
    }
    pub fn set_options(&self, __v: Vec<__XlateSelectOption>) {
        self.0.borrow_mut().options = __v;
    }
    pub fn get_channel_types(&self) -> Vec<i64> {
        self.0.borrow().channel_types.clone()
    }
    pub fn set_channel_types(&self, __v: Vec<i64>) {
        self.0.borrow_mut().channel_types = __v;
    }
    pub fn get_default_values(&self) -> Vec<__XlateSelectDefaultValue> {
        self.0.borrow().default_values.clone()
    }
    pub fn set_default_values(&self, __v: Vec<__XlateSelectDefaultValue>) {
        self.0.borrow_mut().default_values = __v;
    }
    pub fn get_values(&self) -> Vec<String> {
        self.0.borrow().values.clone()
    }
    pub fn get_row(&self) -> Option<i64> {
        self.0.borrow().row
    }
    pub fn set_row(&self, __v: Option<i64>) {
        self.0.borrow_mut().row = __v;
    }
    pub fn get_id(&self) -> Option<i64> {
        self.0.borrow().id
    }
    pub fn set_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().id = __v;
    }
    pub fn width(&self) -> i64 {
        5
    }
    pub fn get_width(&self) -> i64 {
        5
    }
    pub fn into_item(self) -> __XlateUiItem {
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
pub struct __XlateTextInputInner {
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
pub struct __XlateTextInput(std::rc::Rc<std::cell::RefCell<__XlateTextInputInner>>);
#[allow(dead_code)]
impl __XlateTextInput {
    pub fn new(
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
    pub fn to_component_dict(&self) -> serde_json::Value {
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
    pub fn get_label(&self) -> Option<String> {
        self.0.borrow().label.clone()
    }
    pub fn set_label(&self, __v: Option<String>) {
        self.0.borrow_mut().label = __v;
    }
    pub fn get_style(&self) -> i64 {
        self.0.borrow().style
    }
    pub fn set_style(&self, __v: i64) {
        self.0.borrow_mut().style = __v;
    }
    pub fn get_custom_id(&self) -> String {
        self.0.borrow().custom_id.clone()
    }
    pub fn set_custom_id(&self, __v: String) {
        self.0.borrow_mut().custom_id = __v;
    }
    pub fn get_placeholder(&self) -> Option<String> {
        self.0.borrow().placeholder.clone()
    }
    pub fn set_placeholder(&self, __v: Option<String>) {
        self.0.borrow_mut().placeholder = __v;
    }
    pub fn get_default(&self) -> Option<String> {
        self.0.borrow().value.clone()
    }
    pub fn set_default(&self, __v: Option<String>) {
        self.0.borrow_mut().value = __v;
    }
    pub fn get_value(&self) -> Option<String> {
        self.0.borrow().value.clone()
    }
    pub fn get_required(&self) -> bool {
        self.0.borrow().required
    }
    pub fn set_required(&self, __v: bool) {
        self.0.borrow_mut().required = __v;
    }
    pub fn get_min_length(&self) -> Option<i64> {
        self.0.borrow().min_length
    }
    pub fn set_min_length(&self, __v: Option<i64>) {
        self.0.borrow_mut().min_length = __v;
    }
    pub fn get_max_length(&self) -> Option<i64> {
        self.0.borrow().max_length
    }
    pub fn set_max_length(&self, __v: Option<i64>) {
        self.0.borrow_mut().max_length = __v;
    }
    pub fn get_row(&self) -> Option<i64> {
        self.0.borrow().row
    }
    pub fn set_row(&self, __v: Option<i64>) {
        __xlate_discord_check_row(__v);
        self.0.borrow_mut().row = __v;
    }
    pub fn get_id(&self) -> Option<i64> {
        self.0.borrow().id
    }
    pub fn set_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().id = __v;
    }
    pub fn width(&self) -> i64 {
        5
    }
    pub fn get_width(&self) -> i64 {
        5
    }
    pub fn into_item(self) -> __XlateUiItem {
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

// ---- Components V2 value objects (discord.py 2.7.1 payloads) ----
#[derive(Clone)]
#[allow(dead_code)]
pub struct __XlateTextDisplay(std::rc::Rc<std::cell::RefCell<(String, Option<i64>)>>);
#[allow(dead_code)]
impl __XlateTextDisplay {
    pub fn new(content: String, id: Option<i64>) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new((content, id))))
    }
    pub fn to_component_dict(&self) -> serde_json::Value {
        let __t = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(10));
        __m.insert(
            "content".to_string(),
            serde_json::Value::String(__t.0.clone()),
        );
        if let Some(__id) = __t.1 {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        serde_json::Value::Object(__m)
    }
    pub fn get_content(&self) -> String {
        self.0.borrow().0.clone()
    }
    pub fn set_content(&self, __v: String) {
        self.0.borrow_mut().0 = __v;
    }
    pub fn get_id(&self) -> Option<i64> {
        self.0.borrow().1
    }
    pub fn set_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().1 = __v;
    }
    pub fn get_width(&self) -> i64 {
        5
    }
    pub fn width(&self) -> i64 {
        5
    }
    pub fn into_item(self) -> __XlateUiItem {
        __XlateUiItem::TextDisplay(self)
    }
}
impl PartialEq for __XlateTextDisplay {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateTextDisplay {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateTextDisplay {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<TextDisplay content={:?}>", self.0.borrow().0)
    }
}
#[derive(Clone)]
#[allow(dead_code)]
pub struct __XlateSeparator(std::rc::Rc<std::cell::RefCell<(bool, i64, Option<i64>)>>);
#[allow(dead_code)]
impl __XlateSeparator {
    pub fn new(visible: bool, spacing: i64, id: Option<i64>) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new((
            visible, spacing, id,
        ))))
    }
    pub fn to_component_dict(&self) -> serde_json::Value {
        let __t = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(14));
        __m.insert("divider".to_string(), serde_json::json!(__t.0));
        __m.insert("spacing".to_string(), serde_json::json!(__t.1));
        if let Some(__id) = __t.2 {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        serde_json::Value::Object(__m)
    }
    pub fn get_visible(&self) -> bool {
        self.0.borrow().0
    }
    pub fn set_visible(&self, __v: bool) {
        self.0.borrow_mut().0 = __v;
    }
    pub fn get_spacing(&self) -> i64 {
        self.0.borrow().1
    }
    pub fn set_spacing(&self, __v: i64) {
        self.0.borrow_mut().1 = __v;
    }
    pub fn get_id(&self) -> Option<i64> {
        self.0.borrow().2
    }
    pub fn set_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().2 = __v;
    }
    pub fn get_width(&self) -> i64 {
        5
    }
    pub fn width(&self) -> i64 {
        5
    }
    pub fn into_item(self) -> __XlateUiItem {
        __XlateUiItem::Separator(self)
    }
}
impl PartialEq for __XlateSeparator {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateSeparator {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateSeparator {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __t = self.0.borrow();
        write!(__f, "<Separator visible={} spacing={}>", __t.0, __t.1)
    }
}
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
pub struct __XlateMediaGalleryItem {
    media: String,
    description: Option<String>,
    spoiler: bool,
}
#[allow(dead_code)]
impl __XlateMediaGalleryItem {
    pub fn new(media: String, description: Option<String>, spoiler: bool) -> Self {
        Self {
            media,
            description,
            spoiler,
        }
    }
    pub fn to_dict(&self) -> serde_json::Value {
        let mut __media = serde_json::Map::new();
        __media.insert(
            "url".to_string(),
            serde_json::Value::String(self.media.clone()),
        );
        let mut __m = serde_json::Map::new();
        __m.insert("media".to_string(), serde_json::Value::Object(__media));
        __m.insert("spoiler".to_string(), serde_json::json!(self.spoiler));
        if let Some(__d) = &self.description {
            __m.insert(
                "description".to_string(),
                serde_json::Value::String(__d.clone()),
            );
        }
        serde_json::Value::Object(__m)
    }
    pub fn get_media(&self) -> String {
        self.media.clone()
    }
    pub fn set_media(&mut self, __v: String) {
        self.media = __v;
    }
    pub fn get_description(&self) -> Option<String> {
        self.description.clone()
    }
    pub fn set_description(&mut self, __v: Option<String>) {
        self.description = __v;
    }
    pub fn get_spoiler(&self) -> bool {
        self.spoiler
    }
    pub fn set_spoiler(&mut self, __v: bool) {
        self.spoiler = __v;
    }
}
impl std::fmt::Display for __XlateMediaGalleryItem {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<MediaGalleryItem media={:?}>", self.media)
    }
}
#[derive(Clone)]
#[allow(dead_code)]
pub struct __XlateMediaGallery(
    std::rc::Rc<std::cell::RefCell<(Vec<__XlateMediaGalleryItem>, Option<i64>)>>,
);
#[allow(dead_code)]
impl __XlateMediaGallery {
    pub fn new(items: Vec<__XlateMediaGalleryItem>, id: Option<i64>) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new((items, id))))
    }
    pub fn add_item(&self, media: String, description: Option<String>, spoiler: bool) -> Self {
        self.0
            .borrow_mut()
            .0
            .push(__XlateMediaGalleryItem::new(media, description, spoiler));
        self.clone()
    }
    pub fn append_item(&self, __item: __XlateMediaGalleryItem) -> Self {
        self.0.borrow_mut().0.push(__item);
        self.clone()
    }
    pub fn clear_items(&self) -> Self {
        self.0.borrow_mut().0.clear();
        self.clone()
    }
    pub fn get_items(&self) -> Vec<__XlateMediaGalleryItem> {
        self.0.borrow().0.clone()
    }
    pub fn get_id(&self) -> Option<i64> {
        self.0.borrow().1
    }
    pub fn set_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().1 = __v;
    }
    pub fn get_width(&self) -> i64 {
        5
    }
    pub fn width(&self) -> i64 {
        5
    }
    pub fn to_component_dict(&self) -> serde_json::Value {
        let __t = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(12));
        __m.insert(
            "items".to_string(),
            serde_json::Value::Array(__t.0.iter().map(|__i| __i.to_dict()).collect()),
        );
        if let Some(__id) = __t.1 {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        serde_json::Value::Object(__m)
    }
    pub fn into_item(self) -> __XlateUiItem {
        __XlateUiItem::MediaGallery(self)
    }
}
impl PartialEq for __XlateMediaGallery {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateMediaGallery {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateMediaGallery {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<MediaGallery items={}>", self.0.borrow().0.len())
    }
}
#[derive(Clone)]
#[allow(dead_code)]
pub struct __XlateActionRow(std::rc::Rc<std::cell::RefCell<(Vec<__XlateUiItem>, Option<i64>)>>);
#[allow(dead_code)]
impl __XlateActionRow {
    pub fn new(children: Vec<__XlateUiItem>, id: Option<i64>) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new((children, id))))
    }
    pub fn add_item(&self, __item: __XlateUiItem) -> Self {
        self.0.borrow_mut().0.push(__item);
        self.clone()
    }
    pub fn remove_item(&self, __item: &__XlateUiItem) -> Self {
        let mut __t = self.0.borrow_mut();
        if let Some(__pos) = __t.0.iter().position(|__c| __c == __item) {
            __t.0.remove(__pos);
        }
        drop(__t);
        self.clone()
    }
    pub fn clear_items(&self) -> Self {
        self.0.borrow_mut().0.clear();
        self.clone()
    }
    pub fn get_children(&self) -> Vec<__XlateUiItem> {
        self.0.borrow().0.clone()
    }
    pub fn get_id(&self) -> Option<i64> {
        self.0.borrow().1
    }
    pub fn set_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().1 = __v;
    }
    pub fn get_width(&self) -> i64 {
        5
    }
    pub fn width(&self) -> i64 {
        5
    }
    pub fn to_component_dict(&self) -> serde_json::Value {
        let __t = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(1));
        __m.insert(
            "components".to_string(),
            serde_json::Value::Array(__t.0.iter().map(|__c| __c.to_component_dict()).collect()),
        );
        if let Some(__id) = __t.1 {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        serde_json::Value::Object(__m)
    }
    pub fn into_item(self) -> __XlateUiItem {
        __XlateUiItem::ActionRow(self)
    }
}
impl PartialEq for __XlateActionRow {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateActionRow {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateActionRow {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<ActionRow children={}>", self.0.borrow().0.len())
    }
}
#[derive(Clone)]
#[allow(dead_code)]
pub struct __XlateContainer(
    std::rc::Rc<std::cell::RefCell<(Vec<__XlateUiItem>, Option<i64>, bool, Option<i64>)>>,
);
#[allow(dead_code)]
impl __XlateContainer {
    pub fn new(
        children: Vec<__XlateUiItem>,
        accent: Option<i64>,
        spoiler: bool,
        id: Option<i64>,
    ) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new((
            children, accent, spoiler, id,
        ))))
    }
    pub fn add_item(&self, __item: __XlateUiItem) -> Self {
        self.0.borrow_mut().0.push(__item);
        self.clone()
    }
    pub fn remove_item(&self, __item: &__XlateUiItem) -> Self {
        let mut __t = self.0.borrow_mut();
        if let Some(__pos) = __t.0.iter().position(|__c| __c == __item) {
            __t.0.remove(__pos);
        }
        drop(__t);
        self.clone()
    }
    pub fn clear_items(&self) -> Self {
        self.0.borrow_mut().0.clear();
        self.clone()
    }
    pub fn get_children(&self) -> Vec<__XlateUiItem> {
        self.0.borrow().0.clone()
    }
    pub fn get_accent_colour(&self) -> Option<i64> {
        self.0.borrow().1
    }
    pub fn get_accent_color(&self) -> Option<i64> {
        self.0.borrow().1
    }
    pub fn set_accent_colour(&self, __v: Option<i64>) {
        self.0.borrow_mut().1 = __v;
    }
    pub fn set_accent_color(&self, __v: Option<i64>) {
        self.0.borrow_mut().1 = __v;
    }
    pub fn get_spoiler(&self) -> bool {
        self.0.borrow().2
    }
    pub fn set_spoiler(&self, __v: bool) {
        self.0.borrow_mut().2 = __v;
    }
    pub fn get_id(&self) -> Option<i64> {
        self.0.borrow().3
    }
    pub fn set_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().3 = __v;
    }
    pub fn get_width(&self) -> i64 {
        5
    }
    pub fn width(&self) -> i64 {
        5
    }
    pub fn to_component_dict(&self) -> serde_json::Value {
        let __t = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(17));
        __m.insert(
            "accent_color".to_string(),
            match __t.1 {
                Some(__c) => serde_json::json!(__c),
                None => serde_json::Value::Null,
            },
        );
        __m.insert("spoiler".to_string(), serde_json::json!(__t.2));
        __m.insert(
            "components".to_string(),
            serde_json::Value::Array(__t.0.iter().map(|__c| __c.to_component_dict()).collect()),
        );
        if let Some(__id) = __t.3 {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        serde_json::Value::Object(__m)
    }
    pub fn into_item(self) -> __XlateUiItem {
        __XlateUiItem::Container(self)
    }
}
impl PartialEq for __XlateContainer {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateContainer {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateContainer {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Container children={}>", self.0.borrow().0.len())
    }
}

// ---- Item union (View / Modal children) ----
#[derive(Clone)]
#[allow(dead_code)]
pub enum __XlateUiItem {
    Button(__XlateButton),
    Select(__XlateSelect),
    TextInput(__XlateTextInput),
    TextDisplay(__XlateTextDisplay),
    Separator(__XlateSeparator),
    MediaGallery(__XlateMediaGallery),
    ActionRow(__XlateActionRow),
    Container(__XlateContainer),
}
#[allow(dead_code)]
impl __XlateUiItem {
    pub fn width(&self) -> i64 {
        match self {
            __XlateUiItem::Button(__b) => __b.width(),
            __XlateUiItem::Select(__s) => __s.width(),
            __XlateUiItem::TextInput(__t) => __t.width(),
            __XlateUiItem::TextDisplay(__t) => __t.width(),
            __XlateUiItem::Separator(__t) => __t.width(),
            __XlateUiItem::MediaGallery(__t) => __t.width(),
            __XlateUiItem::ActionRow(__t) => __t.width(),
            __XlateUiItem::Container(__t) => __t.width(),
        }
    }
    pub fn row(&self) -> Option<i64> {
        match self {
            __XlateUiItem::Button(__b) => __b.get_row(),
            __XlateUiItem::Select(__s) => __s.get_row(),
            __XlateUiItem::TextInput(__t) => __t.get_row(),
            _ => None,
        }
    }
    pub fn rendered_row(&self) -> Option<i64> {
        match self {
            __XlateUiItem::Button(__b) => __b.0.borrow().rendered_row,
            __XlateUiItem::Select(__s) => __s.0.borrow().rendered_row,
            __XlateUiItem::TextInput(__t) => __t.0.borrow().rendered_row,
            _ => None,
        }
    }
    pub fn set_rendered_row(&self, __v: Option<i64>) {
        match self {
            __XlateUiItem::Button(__b) => __b.0.borrow_mut().rendered_row = __v,
            __XlateUiItem::Select(__s) => __s.0.borrow_mut().rendered_row = __v,
            __XlateUiItem::TextInput(__t) => __t.0.borrow_mut().rendered_row = __v,
            _ => {}
        }
    }
    pub fn to_component_dict(&self) -> serde_json::Value {
        match self {
            __XlateUiItem::Button(__b) => __b.to_component_dict(),
            __XlateUiItem::Select(__s) => __s.to_component_dict(),
            __XlateUiItem::TextInput(__t) => __t.to_component_dict(),
            __XlateUiItem::TextDisplay(__t) => __t.to_component_dict(),
            __XlateUiItem::Separator(__t) => __t.to_component_dict(),
            __XlateUiItem::MediaGallery(__t) => __t.to_component_dict(),
            __XlateUiItem::ActionRow(__t) => __t.to_component_dict(),
            __XlateUiItem::Container(__t) => __t.to_component_dict(),
        }
    }
    pub fn get_custom_id(&self) -> Option<String> {
        match self {
            __XlateUiItem::Button(__b) => __b.get_custom_id(),
            __XlateUiItem::Select(__s) => Some(__s.get_custom_id()),
            __XlateUiItem::TextInput(__t) => Some(__t.get_custom_id()),
            _ => None,
        }
    }
    pub fn get_label(&self) -> Option<String> {
        match self {
            __XlateUiItem::Button(__b) => __b.get_label(),
            __XlateUiItem::Select(_) => None,
            __XlateUiItem::TextInput(__t) => __t.get_label(),
            _ => None,
        }
    }
    pub fn get_disabled(&self) -> bool {
        match self {
            __XlateUiItem::Button(__b) => __b.get_disabled(),
            __XlateUiItem::Select(__s) => __s.get_disabled(),
            _ => false,
        }
    }
    pub fn set_disabled(&self, __v: bool) {
        match self {
            __XlateUiItem::Button(__b) => __b.set_disabled(__v),
            __XlateUiItem::Select(__s) => __s.set_disabled(__v),
            _ => {}
        }
    }
    pub fn get_row(&self) -> Option<i64> {
        self.row()
    }
    pub fn get_width(&self) -> i64 {
        self.width()
    }
    pub fn get_value(&self) -> Option<String> {
        match self {
            __XlateUiItem::TextInput(__t) => __t.get_value(),
            _ => None,
        }
    }
    pub fn get_default(&self) -> Option<String> {
        self.get_value()
    }
    pub fn get_placeholder(&self) -> Option<String> {
        match self {
            __XlateUiItem::Select(__s) => __s.get_placeholder(),
            __XlateUiItem::TextInput(__t) => __t.get_placeholder(),
            _ => None,
        }
    }
    pub fn into_item(self) -> __XlateUiItem {
        self
    }
}
impl PartialEq for __XlateUiItem {
    fn eq(&self, __other: &Self) -> bool {
        match (self, __other) {
            (__XlateUiItem::Button(__a), __XlateUiItem::Button(__b)) => __a == __b,
            (__XlateUiItem::Select(__a), __XlateUiItem::Select(__b)) => __a == __b,
            (__XlateUiItem::TextInput(__a), __XlateUiItem::TextInput(__b)) => __a == __b,
            (__XlateUiItem::TextDisplay(__a), __XlateUiItem::TextDisplay(__b)) => __a == __b,
            (__XlateUiItem::Separator(__a), __XlateUiItem::Separator(__b)) => __a == __b,
            (__XlateUiItem::MediaGallery(__a), __XlateUiItem::MediaGallery(__b)) => __a == __b,
            (__XlateUiItem::ActionRow(__a), __XlateUiItem::ActionRow(__b)) => __a == __b,
            (__XlateUiItem::Container(__a), __XlateUiItem::Container(__b)) => __a == __b,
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
            __XlateUiItem::TextDisplay(__t) => write!(__f, "{}", __t),
            __XlateUiItem::Separator(__t) => write!(__f, "{}", __t),
            __XlateUiItem::MediaGallery(__t) => write!(__f, "{}", __t),
            __XlateUiItem::ActionRow(__t) => write!(__f, "{}", __t),
            __XlateUiItem::Container(__t) => write!(__f, "{}", __t),
        }
    }
}

// ---- View / LayoutView ----
#[allow(dead_code)]
pub struct __XlateViewInner {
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
pub struct __XlateView(std::rc::Rc<std::cell::RefCell<__XlateViewInner>>);
#[allow(dead_code)]
impl __XlateView {
    pub fn new(timeout: Option<f64>) -> Self {
        Self::with_layout(timeout, false)
    }
    pub fn new_layout(timeout: Option<f64>) -> Self {
        Self::with_layout(timeout, true)
    }
    pub fn with_layout(timeout: Option<f64>, layout: bool) -> Self {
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
    pub fn init_children(&self, __items: Vec<__XlateUiItem>) {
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
    pub fn weights_add(&self, __item: &__XlateUiItem) {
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
    pub fn add_item(&self, __item: __XlateUiItem) -> Self {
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
    pub fn remove_item(&self, __item: &__XlateUiItem) -> Self {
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
    pub fn clear_items(&self) -> Self {
        let mut __v = self.0.borrow_mut();
        __v.children.clear();
        __v.weights = [0; 5];
        drop(__v);
        self.clone()
    }
    pub fn get_children(&self) -> Vec<__XlateUiItem> {
        self.0.borrow().children.clone()
    }
    pub fn get_timeout(&self) -> Option<f64> {
        self.0.borrow().timeout
    }
    pub fn set_timeout(&self, __v: Option<f64>) {
        self.0.borrow_mut().timeout = __v;
    }
    pub fn get_id(&self) -> String {
        self.0.borrow().id.clone()
    }
    pub fn to_components(&self) -> serde_json::Value {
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
    pub fn stop(&self) {
        let mut __v = self.0.borrow_mut();
        if __v.wait_started && __v.stopped.is_none() {
            __v.stopped = Some(false);
        }
    }
    pub fn is_finished(&self) -> bool {
        self.0.borrow().stopped.is_some()
    }
    pub fn wait(&self) -> bool {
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
pub struct __XlateModalInner {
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
pub struct __XlateModal(std::rc::Rc<std::cell::RefCell<__XlateModalInner>>);
#[allow(dead_code)]
impl __XlateModal {
    pub fn new(title: Option<String>, timeout: Option<f64>, custom_id: Option<String>) -> Self {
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
    pub fn init_children(&self, __items: Vec<__XlateUiItem>) {
        self.0.borrow_mut().children = __items;
    }
    pub fn add_item(&self, __item: __XlateUiItem) -> Self {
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
    pub fn remove_item(&self, __item: &__XlateUiItem) -> Self {
        let mut __m = self.0.borrow_mut();
        if let Some(__pos) = __m.children.iter().position(|__c| __c == __item) {
            __m.children.remove(__pos);
        }
        drop(__m);
        self.clone()
    }
    pub fn clear_items(&self) -> Self {
        self.0.borrow_mut().children.clear();
        self.clone()
    }
    pub fn get_children(&self) -> Vec<__XlateUiItem> {
        self.0.borrow().children.clone()
    }
    pub fn get_title(&self) -> String {
        self.0.borrow().title.clone()
    }
    pub fn set_title(&self, __v: String) {
        self.0.borrow_mut().title = __v;
    }
    pub fn get_custom_id(&self) -> String {
        self.0.borrow().custom_id.clone()
    }
    pub fn set_custom_id(&self, __v: String) {
        self.0.borrow_mut().custom_id = __v;
    }
    pub fn get_timeout(&self) -> Option<f64> {
        self.0.borrow().timeout
    }
    pub fn set_timeout(&self, __v: Option<f64>) {
        self.0.borrow_mut().timeout = __v;
    }
    pub fn get_id(&self) -> String {
        self.0.borrow().id.clone()
    }
    pub fn to_components(&self) -> serde_json::Value {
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
                _ => {
                    __out.push(__child.to_component_dict());
                }
            }
        }
        serde_json::Value::Array(__out)
    }
    pub fn to_dict(&self) -> serde_json::Value {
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
    pub fn stop(&self) {
        let mut __m = self.0.borrow_mut();
        if __m.wait_started && __m.stopped.is_none() {
            __m.stopped = Some(false);
        }
    }
    pub fn is_finished(&self) -> bool {
        self.0.borrow().stopped.is_some()
    }
    pub fn wait(&self) -> bool {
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

// import datetime (mapped)

// import logging (mapped)

// import time (mapped)

// import uuid (mapped)

// typing import (Any) (erased)

// import discord (subset mapped)

pub use crate::core::support::server_assist::as_int;
pub use crate::core::support::server_assist::get_settings;
pub use crate::core::support::server_assist::register_persistent_views;
pub use crate::core::support::server_assist::update_settings;
pub use crate::core::support::server_assist::Feature;

pub use crate::core::support::server_assist::ui::channel_label;
pub use crate::core::support::server_assist::ui::notice_line;
pub use crate::core::support::server_assist::ui::AssistFeatureView;

pub use crate::core::support::server_assist::ui::AssistChannelSelect;
pub use crate::core::support::server_assist::ui::AssistToggleButton;
// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): required_field (core/support/server_assist/features/warnings.py:15:0)

pub use crate::core::support::messages::ASSIST_MANAGE_REQUIRED;

pub use crate::core::support::storage::KVStore;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.server_assist.features.warnings"))
}

pub const KEY: &str = "warnings";

pub const MAX_WARNINGS: i64 = 100;

pub const WARN_COOLDOWN: f64 = 3.0;

pub fn __data_FEATURE() -> &'static Feature {
    static DATA: std::sync::OnceLock<Feature> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        Feature::new(
            KEY.to_string(),
            "警告".to_string(),
            "メンバーへの警告を記録し、ログとDMで通知します。".to_string(),
            100,
            "core.support.server_assist.features.warnings".to_string(),
        )
    })
}

pub fn __global__entries() -> &'static std::sync::Mutex<Option<KVStore>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<KVStore>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn __global__cache() -> &'static std::sync::Mutex<Option<Value>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<Value>>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn __global__locks() -> &'static std::sync::Mutex<HashMap<String, Lock>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<HashMap<String, Lock>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

pub fn __global__last_warn() -> &'static std::sync::Mutex<HashMap<(i64, i64, i64), f64>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<HashMap<(i64, i64, i64), f64>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

pub fn reset_cache() {
    *__global__entries().lock().unwrap() = None;
    *__global__cache().lock().unwrap() = None;
    {
        let mut __g = __global__locks().lock().unwrap();
        __g.clear()
    };
    {
        let mut __g = __global__last_warn().lock().unwrap();
        __g.clear()
    };
}

pub fn _store() -> crate::core::support::storage::KVStore {
    if __global__entries().lock().unwrap().clone().is_none() {
        *__global__entries().lock().unwrap() = Some(todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature"));
    }
    (__global__entries().lock().unwrap().clone()).unwrap()
}

pub async fn _cache_data() -> Value {
    if __global__cache().lock().unwrap().clone().is_none() {
        *__global__cache().lock().unwrap() = Some(
            serde_json::to_value(&((_store().load_all()).await)).unwrap_or(serde_json::Value::Null),
        );
    }
    (__global__cache().lock().unwrap().clone()).unwrap()
}

pub fn _cache_key(guild_id: i64, user_id: i64) -> String {
    format!("{}:{}", guild_id, user_id)
}

pub fn _lock(key: String) -> Lock {
    {
        let __ga0 = key;
        let __ga1 = todo!("UNIMPLEMENTED: `asyncio.Lock()` requires an async runtime (tokio/async-std) and is unsupported");
        let mut __g = __global__locks().lock().unwrap();
        __g.entry(__ga0).or_insert(__ga1).clone()
    }
}

pub const ESCALATION_ACTIONS: (&str, &str) = ("timeout", "kick");

pub const ESCALATION_THRESHOLDS: (i64, i64, i64, i64, i64) = (2, 3, 4, 5, 10);

pub const ESCALATION_PRESETS: ((&str, i64), (&str, i64), (&str, i64), (&str, i64)) = (
    ("timeout", 10),
    ("timeout", 60),
    ("timeout", 1440),
    ("kick", 0),
);

pub fn settings(guild_id: i64) -> Value {
    let mut raw = get_settings(guild_id, KEY.to_string());
    let mut threshold = as_int(__get(&raw, "escalation_threshold"));
    let mut timeout_minutes = as_int(__get(&raw, "escalation_timeout_minutes"));
    let mut action = __get(&raw, "escalation_action");
    serde_json::Value::Object(
        vec![
            (
                ("enabled").to_string(),
                serde_json::to_value(
                    &(__truthy(
                        &(__get_or(&raw, "enabled", serde_json::to_value(&(false)).unwrap())),
                    )),
                )
                .unwrap(),
            ),
            (
                ("panel_channel_id").to_string(),
                serde_json::to_value(&(as_int(__get(&raw, "panel_channel_id")))).unwrap(),
            ),
            (
                ("log_channel_id").to_string(),
                serde_json::to_value(&(as_int(__get(&raw, "log_channel_id")))).unwrap(),
            ),
            (
                ("mod_role_id").to_string(),
                serde_json::to_value(&(as_int(__get(&raw, "mod_role_id")))).unwrap(),
            ),
            (
                ("escalation_enabled").to_string(),
                serde_json::to_value(
                    &(__truthy(
                        &(__get_or(
                            &raw,
                            "escalation_enabled",
                            serde_json::to_value(&(false)).unwrap(),
                        )),
                    )),
                )
                .unwrap(),
            ),
            (
                ("escalation_threshold").to_string(),
                serde_json::to_value(
                    &(if ESCALATION_THRESHOLDS.contains(&threshold) {
                        serde_json::to_value(&((threshold).unwrap())).unwrap()
                    } else {
                        serde_json::to_value(&(3)).unwrap()
                    }),
                )
                .unwrap(),
            ),
            (
                ("escalation_action").to_string(),
                (if ESCALATION_ACTIONS.contains(&action) {
                    (action).clone()
                } else {
                    serde_json::Value::String(("timeout").to_string())
                })
                .clone(),
            ),
            (
                ("escalation_timeout_minutes").to_string(),
                serde_json::to_value(
                    &(if timeout_minutes.is_some() && {
                        let __cmp_0 = timeout_minutes.unwrap();
                        (1 <= __cmp_0) && (__cmp_0 <= 40320)
                    } {
                        serde_json::to_value(&(timeout_minutes.unwrap())).unwrap()
                    } else {
                        serde_json::to_value(&(60)).unwrap()
                    }),
                )
                .unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

pub fn escalation_action_for(total: i64, current: &Value) -> Option<String> {
    if !(__truthy(&(__get(&current, "escalation_enabled")))) {
        return { None };
    }
    let mut threshold = ({
        let __v = (__get(&current, "escalation_threshold")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::to_value(&(3)).unwrap()
        }
    } as i64);
    if total <= 0 || __pymod(total, threshold) != 0 {
        return { None };
    }
    Some(__str_of(&{
        let __v = (__get(&current, "escalation_action")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::Value::String(("timeout").to_string())
        }
    }))
}

pub fn escalation_label(current: &Value) -> String {
    if __get(&current, "escalation_action").as_str() == Some("kick") {
        return "キック".to_string();
    }
    let mut minutes = ({
        let __v = (__get(&current, "escalation_timeout_minutes")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::to_value(&(60)).unwrap()
        }
    } as i64);
    format!("タイムアウト{}分", minutes)
}

pub async fn apply_escalation(
    guild: &Value,
    user_id: i64,
    total: i64,
    current: &Value,
) -> Option<String> {
    let mut action = escalation_action_for(total, current);
    if action.is_none() || guild.is_none() {
        return { None };
    }
    // UNIMPLEMENTED: project import `core.member_access` has unresolved symbol(s): get_or_fetch_member (core/support/server_assist/features/warnings.py:118:4)
    let mut member = (get_or_fetch_member(guild, user_id)).await;
    if member.is_none() {
        return { None };
    }
    let mut me = guild
        .get("me")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    let mut permissions = {
        let _ = &me;
        ()
    };
    // UNIMPLEMENTED: `await` inside `try`/`except` is unsupported (Rust catch_unwind closure cannot be async) (core/support/server_assist/features/warnings.py:124:4)
    Some(escalation_label(current))
}

// UNIMPLEMENTED: function `can_warn` has unannotated parameter(s): interaction (core/support/server_assist/features/warnings.py:143:0)

pub fn build_panel_embed() -> __XlateEmbed {
    __XlateEmbed::new(Some("警告".to_string()), Some("警告の理由を入力すると、記録・ログ・DM通知を行います。\n操作できるのは「サーバーの管理」権限か、設定したモデレーターロールを持つ人だけです。".to_string()), None, Some(16777215), None)
}

pub fn build_log_embed(
    target_name: String,
    target_id: i64,
    moderator_id: i64,
    reason: String,
    total: i64,
    escalation: Option<String>,
) -> __XlateEmbed {
    let mut embed = __XlateEmbed::new(
        Some("警告を記録しました".to_string()),
        None,
        None,
        Some(16777215),
        None,
    );
    embed.add_field(
        "対象".to_string(),
        __xlate_slice_str(
            &format!("{} (<@{}>)", target_name, target_id),
            None,
            Some(1024 as i64),
            None,
        ),
        false,
    );
    embed.add_field(
        "理由".to_string(),
        __xlate_slice_str(&reason, None, Some(1024 as i64), None),
        false,
    );
    embed.add_field("実行者".to_string(), format!("<@{}>", moderator_id), true);
    embed.add_field("通算".to_string(), format!("{}件", total), true);
    if (escalation).as_ref().is_some_and(|__x| !__x.is_empty()) {
        embed.add_field(
            "自動エスカレーション".to_string(),
            escalation.clone().unwrap(),
            true,
        );
    }
    embed
}

pub async fn _record(guild_id: i64, user_id: i64, warning: &Value) -> (Value, i64) {
    let mut key = _cache_key(guild_id, user_id);
    // UNIMPLEMENTED: statement AsyncWith is not supported in v1 (core/support/server_assist/features/warnings.py:184:4)
}

#[derive(Clone)]
pub struct WarningMemberSelect {
    pub __base: __XlateSelect,
    pub cog: Value,
}
impl WarningMemberSelect {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateSelect::new(
                3i64,
                None,
                None,
                1i64,
                1i64,
                false,
                true,
                Vec::new(),
                Vec::new(),
                Vec::new(),
                None,
                None,
            ),
            cog: serde_json::Value::Null,
        }
    }
    pub fn new(cog: &Value) -> Self {
        let __base: __XlateSelect = __XlateSelect::new(
            3i64,
            None,
            None,
            1i64,
            1i64,
            false,
            true,
            Vec::new(),
            Vec::new(),
            Vec::new(),
            None,
            None,
        );
        let mut __this = Self {
            __base,
            cog: serde_json::Value::Null,
        };
        __this.cog = cog.clone();
        __this.__base = {
            let __ui_1 = Some("警告するメンバーを選ぶ".to_string());
            let __ui_2 = 1;
            let __ui_3 = 1;
            let __ui_4 = Some("assist:warn:member".to_string());
            let __ui_5 = Some(0);
            __XlateSelect::new(
                5i64,
                __ui_4,
                __ui_1,
                __ui_2,
                __ui_3,
                false,
                false,
                Vec::new(),
                Vec::new(),
                Vec::new(),
                __ui_5,
                None,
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
    pub fn append_option(&self, __opt: __XlateSelectOption) {
        self.__base.append_option(__opt)
    }
    pub fn get_custom_id(&self) -> String {
        self.__base.get_custom_id()
    }
    pub fn set_custom_id(&self, __v: String) {
        self.__base.set_custom_id(__v)
    }
    pub fn get_placeholder(&self) -> Option<String> {
        self.__base.get_placeholder()
    }
    pub fn set_placeholder(&self, __v: Option<String>) {
        self.__base.set_placeholder(__v)
    }
    pub fn get_min_values(&self) -> i64 {
        self.__base.get_min_values()
    }
    pub fn set_min_values(&self, __v: i64) {
        self.__base.set_min_values(__v)
    }
    pub fn get_max_values(&self) -> i64 {
        self.__base.get_max_values()
    }
    pub fn set_max_values(&self, __v: i64) {
        self.__base.set_max_values(__v)
    }
    pub fn get_disabled(&self) -> bool {
        self.__base.get_disabled()
    }
    pub fn set_disabled(&self, __v: bool) {
        self.__base.set_disabled(__v)
    }
    pub fn get_required(&self) -> bool {
        self.__base.get_required()
    }
    pub fn set_required(&self, __v: bool) {
        self.__base.set_required(__v)
    }
    pub fn get_options(&self) -> Vec<__XlateSelectOption> {
        self.__base.get_options()
    }
    pub fn set_options(&self, __v: Vec<__XlateSelectOption>) {
        self.__base.set_options(__v)
    }
    pub fn get_channel_types(&self) -> Vec<i64> {
        self.__base.get_channel_types()
    }
    pub fn set_channel_types(&self, __v: Vec<i64>) {
        self.__base.set_channel_types(__v)
    }
    pub fn get_default_values(&self) -> Vec<__XlateSelectDefaultValue> {
        self.__base.get_default_values()
    }
    pub fn set_default_values(&self, __v: Vec<__XlateSelectDefaultValue>) {
        self.__base.set_default_values(__v)
    }
    pub fn get_values(&self) -> Vec<String> {
        self.__base.get_values()
    }
    pub fn get_row(&self) -> Option<i64> {
        self.__base.get_row()
    }
    pub fn set_row(&self, __v: Option<i64>) {
        self.__base.set_row(__v)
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
    // UNIMPLEMENTED: return type of `callback` cannot be determined uniquely from its return statements (core/support/server_assist/features/warnings.py:211:4)
}

#[derive(Clone)]
pub struct WarningPanelView {
    pub __base: __XlateView,
    pub cog: Value,
}
impl WarningPanelView {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateView::new(Some(180.0f64)),
            cog: serde_json::Value::Null,
        }
    }
    pub fn new(cog: &Value) -> Self {
        let __base: __XlateView = __XlateView::new(Some(180.0f64));
        let mut __this = Self {
            __base,
            cog: serde_json::Value::Null,
        };
        __this.cog = cog.clone();
        __this.__base = {
            let __ui_6 = None;
            __XlateView::new(__ui_6)
        };
        __this
            .clone()
            .add_item(WarningMemberSelect::new(&(cog)).into_item());
        __this
    }
    pub fn add_item(&self, __item: __XlateUiItem) -> Self {
        self.__base.add_item(__item);
        self.clone()
    }
    pub fn remove_item(&self, __item: &__XlateUiItem) -> Self {
        self.__base.remove_item(__item);
        self.clone()
    }
    pub fn clear_items(&self) -> Self {
        self.__base.clear_items();
        self.clone()
    }
    pub fn to_components(&self) -> serde_json::Value {
        self.__base.to_components()
    }
    pub fn stop(&self) {
        self.__base.stop()
    }
    pub fn is_finished(&self) -> bool {
        self.__base.is_finished()
    }
    pub fn wait(&self) -> bool {
        self.__base.wait()
    }
    pub fn get_children(&self) -> Vec<__XlateUiItem> {
        self.__base.get_children()
    }
    pub fn get_timeout(&self) -> Option<f64> {
        self.__base.get_timeout()
    }
    pub fn set_timeout(&self, __v: Option<f64>) {
        self.__base.set_timeout(__v)
    }
    pub fn get_id(&self) -> String {
        self.__base.get_id()
    }
}

pub fn register_views(cog: &Value) {
    register_persistent_views(
        cog,
        "警告パネルの永続ビューを登録できませんでした".to_string(),
        vec![WarningPanelView],
    );
}

#[derive(Clone)]
pub struct WarningReasonModal {
    pub __base: __XlateModal,
    pub cog: Value,
    pub guild_id: Option<i64>,
    pub user_id: i64,
    pub user_name: String,
    pub reason_input: __XlateTextInput,
}
impl WarningReasonModal {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateModal::new(Some(String::new()), None, None),
            cog: serde_json::Value::Null,
            guild_id: None,
            user_id: 0i64,
            user_name: String::new(),
            reason_input: __XlateTextInput::new(
                None, 1i64, None, None, None, true, None, None, None, None,
            ),
        }
    }
    pub fn new(cog: &Value, guild_id: Option<i64>, user_id: i64, user_name: String) -> Self {
        let __base: __XlateModal = {
            let __ui_7 = Some("警告".to_string());
            __XlateModal::new(__ui_7, None, None)
        };
        let mut __this = Self {
            __base,
            cog: serde_json::Value::Null,
            guild_id: None,
            user_id: 0i64,
            user_name: String::new(),
            reason_input: __XlateTextInput::new(
                None, 1i64, None, None, None, true, None, None, None, None,
            ),
        };
        __this.__base = {
            let __ui_8 = Some("警告".to_string());
            __XlateModal::new(__ui_8, None, None)
        };
        __this.cog = cog.clone();
        __this.guild_id = guild_id.clone();
        __this.user_id = user_id;
        __this.user_name = user_name.clone();
        __this.reason_input = {
            let __ui_9 = Some("理由".to_string());
            let __ui_10 = 2i64;
            let __ui_11 = Some(500);
            let __ui_12 = true;
            __XlateTextInput::new(
                __ui_9, __ui_10, None, None, None, __ui_12, None, __ui_11, None, None,
            )
        };
        __this.clone().add_item(__this.reason_input.into_item());
        __this
    }
    pub fn add_item(&self, __item: __XlateUiItem) -> Self {
        self.__base.add_item(__item);
        self.clone()
    }
    pub fn remove_item(&self, __item: &__XlateUiItem) -> Self {
        self.__base.remove_item(__item);
        self.clone()
    }
    pub fn clear_items(&self) -> Self {
        self.__base.clear_items();
        self.clone()
    }
    pub fn to_components(&self) -> serde_json::Value {
        self.__base.to_components()
    }
    pub fn stop(&self) {
        self.__base.stop()
    }
    pub fn is_finished(&self) -> bool {
        self.__base.is_finished()
    }
    pub fn wait(&self) -> bool {
        self.__base.wait()
    }
    pub fn to_dict(&self) -> serde_json::Value {
        self.__base.to_dict()
    }
    pub fn get_children(&self) -> Vec<__XlateUiItem> {
        self.__base.get_children()
    }
    pub fn get_timeout(&self) -> Option<f64> {
        self.__base.get_timeout()
    }
    pub fn set_timeout(&self, __v: Option<f64>) {
        self.__base.set_timeout(__v)
    }
    pub fn get_title(&self) -> String {
        self.__base.get_title()
    }
    pub fn set_title(&self, __v: String) {
        self.__base.set_title(__v)
    }
    pub fn get_custom_id(&self) -> String {
        self.__base.get_custom_id()
    }
    pub fn set_custom_id(&self, __v: String) {
        self.__base.set_custom_id(__v)
    }
    pub fn get_id(&self) -> String {
        self.__base.get_id()
    }
    // UNIMPLEMENTED: function `on_submit` has unannotated parameter(s): interaction (core/support/server_assist/features/warnings.py:250:4)
}

// UNIMPLEMENTED: class WarningRoleSelect: inheritance from discord.ui.Select is not supported in v1 (core/support/server_assist/features/warnings.py:317:0)

#[derive(Clone)]
pub struct WarningPanelButton {
    pub __base: __XlateButton,
}
impl WarningPanelButton {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateButton::new(2i64, None, false, None, None, None, None, None, None),
        }
    }
    pub fn new() -> Self {
        let __base: __XlateButton =
            __XlateButton::new(2i64, None, false, None, None, None, None, None, None);
        let mut __this = Self { __base };
        __this.__base = {
            let __ui_13 = Some("パネルを送信".to_string());
            let __ui_14 = 1i64;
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
    // UNIMPLEMENTED: function `callback` has unannotated parameter(s): interaction (core/support/server_assist/features/warnings.py:352:4)
}

#[derive(Clone)]
pub struct WarningEscalationThresholdButton {
    pub __base: __XlateButton,
}
impl WarningEscalationThresholdButton {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateButton::new(2i64, None, false, None, None, None, None, None, None),
        }
    }
    pub fn new() -> Self {
        let __base: __XlateButton =
            __XlateButton::new(2i64, None, false, None, None, None, None, None, None);
        let mut __this = Self { __base };
        __this.__base = {
            let __ui_16 = Some("エスカレーション閾値".to_string());
            let __ui_17 = 2i64;
            let __ui_18 = Some(3);
            __XlateButton::new(
                __ui_17, __ui_16, false, None, None, None, __ui_18, None, None,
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
    // UNIMPLEMENTED: function `callback` has unannotated parameter(s): interaction (core/support/server_assist/features/warnings.py:374:4)
}

#[derive(Clone)]
pub struct WarningEscalationActionButton {
    pub __base: __XlateButton,
}
impl WarningEscalationActionButton {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateButton::new(2i64, None, false, None, None, None, None, None, None),
        }
    }
    pub fn new() -> Self {
        let __base: __XlateButton =
            __XlateButton::new(2i64, None, false, None, None, None, None, None, None);
        let mut __this = Self { __base };
        __this.__base = {
            let __ui_19 = Some("エスカレーション処罰".to_string());
            let __ui_20 = 2i64;
            let __ui_21 = Some(3);
            __XlateButton::new(
                __ui_20, __ui_19, false, None, None, None, __ui_21, None, None,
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
    // UNIMPLEMENTED: function `callback` has unannotated parameter(s): interaction (core/support/server_assist/features/warnings.py:392:4)
}

// UNIMPLEMENTED: class WarningSettingsView: inheritance from AssistFeatureView is not supported in v1 (core/support/server_assist/features/warnings.py:413:0)

pub fn build_view(cog: &Value, guild_id: i64) -> WarningSettingsView {
    WarningSettingsView::new(cog, guild_id)
}

fn main() {}
