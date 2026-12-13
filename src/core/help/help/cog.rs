//! /help: カテゴリごとのコマンド一覧と、コマンドごとの使い方・ガイドを表示する。
//!
//! 一覧は core/command_catalog.py のカタログ（Web サイトと同じデータ）から作る。
//! プレフィックスの !help もこのカタログを使う形に置き換える（詳しい一覧は /help に案内する）。

use std::collections::HashMap;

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

// from __future__ import annotations (compile-time only)

// import re (mapped)

// import discord (subset mapped)

// import discord (subset mapped)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/help/help/cog.py:13:0)

pub use crate::core::help::help::command_catalog::command_key;
pub use crate::core::help::help::command_catalog::permission_label;
// UNIMPLEMENTED: project import `core.help.help.command_catalog` has unresolved symbol(s): build_catalog, find_command, registered_commands, visible_commands (core/help/help/cog.py:15:0)

// project import `core.help.help.command_meta` resolved via crate::

pub use crate::core::support::emojis::BACK;
pub use crate::core::support::emojis::BOOK;
pub use crate::core::support::emojis::LEFT;
pub use crate::core::support::emojis::RIGHT;

pub use crate::core::support::panel_v2::as_panel_v2;
// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): edit_panel_v2, track_panel_from_interaction, wrap_panel_view (core/help/help/cog.py:19:0)

pub const EMBED_TITLE: i64 = 256;

pub const EMBED_DESCRIPTION: i64 = 4096;

pub const FIELD_VALUE: i64 = 1024;

pub const FIELD_NAME: i64 = 256;

pub const MAX_FIELDS: i64 = 25;

pub const SELECT_OPTIONS: i64 = 25;

pub const OPTION_TEXT: i64 = 100;

pub const CHOICES: i64 = 25;

pub const CHOICE_TEXT: i64 = 100;

pub const PAGE_BUDGET: i64 = 3500;

pub const COLOR: i64 = 16777215;

pub const VIEW_TIMEOUT: i64 = 600;

pub fn clip(mut text: Option<String>, limit: i64) -> String {
    text = Some({
        let __v = (text).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            __v.unwrap()
        } else {
            "".to_string()
        }
    });
    if ((text.clone().unwrap()).chars().count() as i64) <= limit {
        text.clone().unwrap()
    } else {
        format!(
            "{}{}",
            __xlate_slice_str(
                &text.clone().unwrap(),
                None,
                Some(std::cmp::max(0, limit - 1) as i64),
                None
            ),
            "…"
        )
    }
}

pub fn discord_markdown(text: String) -> String {
    __XlatePattern::new(&"^#{1,6}\\s*(.+?)\\s*$")
        .sub(&"**\\1**", &{
            let __v = (text).clone();
            if !(__v).is_empty() {
                __v
            } else {
                "".to_string()
            }
        })
        .trim()
        .to_string()
}

// UNIMPLEMENTED: function `_category` has unannotated parameter(s): catalog (core/help/help/cog.py:47:0)

pub fn _permission_note(entry: &Value) -> String {
    if !(__truthy(
        &((entry)
            .get("permissions")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "permissions")))
            .clone()),
    )) {
        return "".to_string();
    }
    format!(
        "{}{}",
        format!(
            "{}{}",
            "（要: ",
            ({
                let __v = ((entry)
                    .get("permissions")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "permissions")))
                    .clone());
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
            .map(|p| permission_label(__str_of(&(p)))))
            .collect::<Vec<_>>()
            .join("・")
        ),
        "）"
    )
}

pub fn entry_line(entry: &Value) -> String {
    let mut guide = if __truthy(
        &((entry)
            .get("guide")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "guide")))
            .clone()),
    ) {
        format!("{}{}", " ", BOOK)
    } else {
        "".to_string()
    };
    format!(
        "`{}`{}\n{}{}",
        clip(
            Some(__str_of(
                &((entry)
                    .get("usage")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "usage")))
                    .clone())
            )),
            150
        ),
        guide,
        clip(
            Some(__str_of(
                &((entry)
                    .get("summary")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "summary")))
                    .clone())
            )),
            200
        ),
        _permission_note(entry)
    )
}

pub fn __data_ACTION_CATEGORY_MAP() -> &'static HashMap<String, Vec<(String, Option<String>)>> {
    static DATA: std::sync::OnceLock<HashMap<String, Vec<(String, Option<String>)>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        HashMap::from([
            ("support".to_string(), {
                let __src: Vec<(String, String)> = (vec![
                    {
                        let __t = (("general".to_string(), Some("survival".to_string())));
                        (__t.0, Some(__t.1))
                    },
                    {
                        let __t = (("support".to_string(), Some("automation".to_string())));
                        (__t.0, Some(__t.1))
                    },
                    {
                        let __t = (("support".to_string(), Some("notices".to_string())));
                        (__t.0, Some(__t.1))
                    },
                    {
                        let __t = (("support".to_string(), Some("analysis".to_string())));
                        (__t.0, Some(__t.1))
                    },
                ]);
                __src
                    .into_iter()
                    .map(|__x| {
                        let __t = (__x);
                        (__t.0, Some(__t.1))
                    })
                    .collect::<Vec<(String, Option<String>)>>()
            }),
            ("economy".to_string(), {
                let __src: Vec<(String, String)> = (vec![
                    {
                        let __t = (("general".to_string(), Some("money".to_string())));
                        (__t.0, Some(__t.1))
                    },
                    {
                        let __t = (("general".to_string(), Some("trade_craft".to_string())));
                        (__t.0, Some(__t.1))
                    },
                    {
                        let __t = (("general".to_string(), Some("play".to_string())));
                        (__t.0, Some(__t.1))
                    },
                    {
                        let __t = (("general".to_string(), Some("rta".to_string())));
                        (__t.0, Some(__t.1))
                    },
                    {
                        let __t = (("general".to_string(), Some("boardnotify_rta".to_string())));
                        (__t.0, Some(__t.1))
                    },
                ]);
                __src
                    .into_iter()
                    .map(|__x| {
                        let __t = (__x);
                        (__t.0, Some(__t.1))
                    })
                    .collect::<Vec<(String, Option<String>)>>()
            }),
            ("game".to_string(), {
                let __src: Vec<(String, ())> = (vec![{
                    let __t = (("game".to_string(), { None }));
                    (__t.0, {
                        let _ = (__t.1);
                        None
                    })
                }]);
                __src
                    .into_iter()
                    .map(|__x| {
                        let __t = (__x);
                        (__t.0, {
                            let _ = (__t.1);
                            None
                        })
                    })
                    .collect::<Vec<(String, Option<String>)>>()
            }),
            ("voice".to_string(), {
                let __src: Vec<(String, ())> = (vec![{
                    let __t = (("vc".to_string(), { None }));
                    (__t.0, {
                        let _ = (__t.1);
                        None
                    })
                }]);
                __src
                    .into_iter()
                    .map(|__x| {
                        let __t = (__x);
                        (__t.0, {
                            let _ = (__t.1);
                            None
                        })
                    })
                    .collect::<Vec<(String, Option<String>)>>()
            }),
            ("fun".to_string(), {
                let __src: Vec<(String, String)> = (vec![
                    {
                        let __t = (("general".to_string(), Some("custom".to_string())));
                        (__t.0, Some(__t.1))
                    },
                    {
                        let __t = (("general".to_string(), Some("zeta".to_string())));
                        (__t.0, Some(__t.1))
                    },
                    {
                        let __t = (("general".to_string(), Some("make_image".to_string())));
                        (__t.0, Some(__t.1))
                    },
                    {
                        let __t = (("general".to_string(), Some("exp".to_string())));
                        (__t.0, Some(__t.1))
                    },
                    {
                        let __t = (("general".to_string(), Some("garden".to_string())));
                        (__t.0, Some(__t.1))
                    },
                    {
                        let __t = (("general".to_string(), Some("fortune".to_string())));
                        (__t.0, Some(__t.1))
                    },
                    {
                        let __t = (("general".to_string(), Some("utility".to_string())));
                        (__t.0, Some(__t.1))
                    },
                ]);
                __src
                    .into_iter()
                    .map(|__x| {
                        let __t = (__x);
                        (__t.0, Some(__t.1))
                    })
                    .collect::<Vec<(String, Option<String>)>>()
            }),
            ("admin".to_string(), {
                let __src: Vec<(String, String)> = (vec![
                    {
                        let __t = (("support".to_string(), Some("moderation".to_string())));
                        (__t.0, Some(__t.1))
                    },
                    {
                        let __t = (("support".to_string(), Some("roles".to_string())));
                        (__t.0, Some(__t.1))
                    },
                    {
                        let __t = (("support".to_string(), Some("logs".to_string())));
                        (__t.0, Some(__t.1))
                    },
                    {
                        let __t = (("support".to_string(), Some("boardnotify".to_string())));
                        (__t.0, Some(__t.1))
                    },
                    {
                        let __t = (("support".to_string(), Some("sns".to_string())));
                        (__t.0, Some(__t.1))
                    },
                ]);
                __src
                    .into_iter()
                    .map(|__x| {
                        let __t = (__x);
                        (__t.0, Some(__t.1))
                    })
                    .collect::<Vec<(String, Option<String>)>>()
            }),
        ])
    })
}

pub fn panel_action_lines(category_id: String) -> Vec<String> {
    let mut specs: Vec<ActionSpec> = Vec::new();
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<Vec<String>> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Vec<String>> {
                // project import `core.general` resolved via crate::
                specs = crate::core::general::action_registry::default_registry().all();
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
                        let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Vec<String>> {
                                return Some(Vec::<String>::new());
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
    let mut targets = __data_ACTION_CATEGORY_MAP()
        .get(&category_id)
        .cloned()
        .map(|__v| {
            let __src: Vec<(String, Option<String>)> = (__v);
            __src
                .into_iter()
                .map(|__x| serde_json::to_value(&(__x)).unwrap())
                .collect::<Vec<Value>>()
        })
        .unwrap_or({
            let __src: Vec<String> = (vec![]);
            __src
                .into_iter()
                .map(|__x| serde_json::to_value(&(__x)).unwrap())
                .collect::<Vec<Value>>()
        });
    let mut lines: Vec<String> = Vec::<String>::new();
    for (root, genre) in targets {
        for spec in specs {
            if spec.root != root {
                continue;
            }
            if genre.is_some() && spec.genre != genre {
                continue;
            }
            let mut route: String = String::new();
            if ("game".to_string(), "vc".to_string()).contains(&root) {
                route = format!("/{}", root);
            } else {
                route = format!("/{} → {}", root, spec.genre_label);
            }
            lines.push(format!("・{}（{}）", spec.label, route));
        }
    }
    lines
}

pub const HIDDEN_FEATURE_LINE: &str =
    "隠し機能: チャンネルで「今北産業」と送ると、直近の会話を最大3行で要約します。";

// UNIMPLEMENTED: function `overview_embed` has unannotated parameter(s): catalog (core/help/help/cog.py:118:0)

// UNIMPLEMENTED: function `category_pages` has unannotated parameter(s): catalog (core/help/help/cog.py:135:0)

// UNIMPLEMENTED: function `command_embed` has unannotated parameter(s): entry (core/help/help/cog.py:163:0)

pub fn guide_embed(title: String, guide: String) -> __XlateEmbed {
    __XlateEmbed::new(
        Some(clip(Some(title), EMBED_TITLE)),
        Some(clip(Some(discord_markdown(guide)), EMBED_DESCRIPTION)),
        None,
        Some(COLOR),
        None,
    )
}

// UNIMPLEMENTED: function `command_choices` has unannotated parameter(s): catalog (core/help/help/cog.py:197:0)

// UNIMPLEMENTED: class CategorySelect: inheritance from discord.ui.Select is not supported in v1 (core/help/help/cog.py:222:0)

// UNIMPLEMENTED: class FunctionSelect: inheritance from discord.ui.Select is not supported in v1 (core/help/help/cog.py:240:0)

pub const CATEGORY_GUIDE: &str = "__category__";

// UNIMPLEMENTED: class GuideSelect: inheritance from discord.ui.Select is not supported in v1 (core/help/help/cog.py:266:0)

// UNIMPLEMENTED: class HelpView: inheritance from discord.ui.View is not supported in v1 (core/help/help/cog.py:296:0)

// UNIMPLEMENTED: class BackView: inheritance from discord.ui.View is not supported in v1 (core/help/help/cog.py:373:0)

// UNIMPLEMENTED: class CommandView: inheritance from discord.ui.View is not supported in v1 (core/help/help/cog.py:400:0)

// UNIMPLEMENTED: class CatalogHelpCommand: inheritance from commands.HelpCommand is not supported in v1 (core/help/help/cog.py:436:0)

#[derive(Clone)]
pub struct HelpCog {
    pub __base: __XlateCog,
    pub bot: __XlateBot,
    pub _cache: (),
    pub _original_help: (),
}
impl HelpCog {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateCog::new({
                let mut __m = serde_json::Map::new();
                __m.insert(
                    "qualified_name".to_string(),
                    serde_json::Value::String("HelpCog".to_string()),
                );
                __m.insert(
                    "description".to_string(),
                    serde_json::Value::String("".to_string()),
                );
                __m.insert("commands".to_string(), serde_json::Value::Array(vec![]));
                __m.insert(
                    "app_commands".to_string(),
                    serde_json::Value::Array(vec![{
                        let mut __c = serde_json::Map::new();
                        __c.insert(
                            "name".to_string(),
                            serde_json::Value::String("help".to_string()),
                        );
                        __c.insert(
                            "description".to_string(),
                            serde_json::Value::String(
                                "コマンドの一覧と使い方を表示します".to_string(),
                            ),
                        );
                        __c.insert("type".to_string(), serde_json::json!(1i64));
                        __c.insert(
                            "options".to_string(),
                            serde_json::Value::Array(vec![{
                                let mut __o = serde_json::Map::new();
                                __o.insert("type".to_string(), serde_json::json!(3i64));
                                __o.insert(
                                    "name".to_string(),
                                    serde_json::Value::String("command".to_string()),
                                );
                                __o.insert(
                                    "description".to_string(),
                                    serde_json::Value::String(
                                        "使い方を見たいコマンド（入力すると候補が出ます）"
                                            .to_string(),
                                    ),
                                );
                                __o.insert("required".to_string(), serde_json::json!(false));
                                serde_json::Value::Object(__o)
                            }]),
                        );
                        __c.insert("nsfw".to_string(), serde_json::json!(false));
                        __c.insert("dm_permission".to_string(), serde_json::json!(true));
                        __c.insert(
                            "default_member_permissions".to_string(),
                            serde_json::Value::Null,
                        );
                        __c.insert("contexts".to_string(), serde_json::Value::Null);
                        __c.insert("integration_types".to_string(), serde_json::Value::Null);
                        serde_json::Value::Object(__c)
                    }]),
                );
                __m.insert("listeners".to_string(), serde_json::Value::Array(vec![]));
                serde_json::Value::Object(__m)
            }),
            bot: __XlateBot::placeholder(),
            _cache: (),
            _original_help: (),
        }
    }
    pub fn new(bot: __XlateBot) -> Self {
        let mut __this = Self::__xlate_placeholder();
        __this.bot = bot.clone();
        __this._cache = ();
        __this._original_help = ();
        __this
    }
    pub fn __xlate_cog_meta(&self) -> serde_json::Value {
        self.__base.meta.clone()
    }
    pub fn get_qualified_name(&self) -> String {
        "HelpCog".to_string()
    }
    pub fn get_description(&self) -> String {
        "".to_string()
    }
    pub async fn cog_load(&self) {
        self._original_help = self.bot.help_command;
        self.bot.help_command = CatalogHelpCommand::new(HashMap::new());
    }
    pub async fn cog_unload(&self) {
        self.bot.help_command = self._original_help;
    }
    // UNIMPLEMENTED: function catalog: return type annotation has no Rust equivalent in v1 (core/help/help/cog.py:497:4)
    pub async fn help(&self, interaction: __XlateInteraction, command: Option<String>) {
        // project import `core.support` resolved via crate::
        if !((crate::core::support::command_control::guard(
            interaction,
            "help:overview".to_string(),
        ))
        .await)
        {
            return;
        }
        let mut catalog = self.catalog();
        if (command).as_ref().is_some_and(|__x| !__x.is_empty()) {
            let mut entry = find_command(catalog, command.clone().unwrap(), false);
            if entry.is_none() {
                (todo!("UNIMPLEMENTED: discord transport attribute .response is unsupported").send_message(format!("「{}」というコマンドは見つかりませんでした。`/help` で一覧を確認してください。", clip(Some(command.clone().unwrap()), 50)))).await;
                return;
            }
            let mut panel = wrap_panel_view(CommandView::new(
                catalog,
                entry.clone().unwrap(),
                todo!("UNIMPLEMENTED: discord transport attribute .user is unsupported").id,
            ));
            (todo!("UNIMPLEMENTED: discord transport attribute .response is unsupported")
                .send_message())
            .await;
            (track_panel_from_interaction(panel, interaction)).await;
            return;
        }
        let mut view = HelpView::new(
            catalog,
            { None },
            0,
            false,
            { None },
            todo!("UNIMPLEMENTED: discord transport attribute .user is unsupported").id,
        );
        let mut panel = as_panel_v2(view);
        (todo!("UNIMPLEMENTED: discord transport attribute .response is unsupported")
            .send_message())
        .await;
        (track_panel_from_interaction(panel, interaction)).await;
    }
    // UNIMPLEMENTED: decorator `@help.autocomplete("command")` is unsupported by default (core/help/help/cog.py:530:4)
    // UNIMPLEMENTED: function `help_command_autocomplete` has unannotated parameter(s): interaction (core/help/help/cog.py:530:4)
}

pub async fn setup(bot: __XlateBot) {
    {
        let __bot = bot.clone();
        __bot.add_cog(HelpCog::new(bot).__xlate_cog_meta())
    };
}

fn main() {}
