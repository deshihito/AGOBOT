//! Server activity logs for joins, leaves, deletions, roles, and channels.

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

// from __future__ import annotations (compile-time only)

// import logging (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/server_assist/features/serverlog.py:7:0)

// UNIMPLEMENTED: project import `core.channel_safety` has unresolved symbol(s): channel_display_name (core/support/server_assist/features/serverlog.py:9:0)

pub use crate::core::support::server_assist::get_settings;
pub use crate::core::support::server_assist::update_settings;
pub use crate::core::support::server_assist::Feature;

pub use crate::core::support::server_assist::ui::channel_label;
pub use crate::core::support::server_assist::ui::notice_line;
pub use crate::core::support::server_assist::ui::AssistFeatureView;

pub use crate::core::support::server_assist::ui::AssistChannelSelect;
pub use crate::core::support::server_assist::ui::AssistToggleButton;
// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): required_field (core/support/server_assist/features/serverlog.py:12:0)

pub use crate::core::support::messages::ASSIST_MANAGE_REQUIRED;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.server_assist.features.serverlog"))
}

pub const KEY: &str = "serverlog";

pub fn __data_FEATURE() -> &'static Feature {
    static DATA: std::sync::OnceLock<Feature> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        Feature::new(
            KEY.to_string(),
            "サーバーログ".to_string(),
            "参加・退出、メッセージ削除、ロール/チャンネルの作成削除を記録します。".to_string(),
            80,
            "core.support.server_assist.features.serverlog".to_string(),
        )
    })
}

pub fn settings(guild_id: i64) -> Value {
    let mut raw = get_settings(guild_id, KEY.to_string());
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
                ("channel_id").to_string(),
                serde_json::to_value(
                    &(if ({
                        let __v = &(__get(&raw, "channel_id"));
                        (__v.is_boolean() || __v.is_i64() || __v.is_u64())
                    }) {
                        (__get(&raw, "channel_id")).clone()
                    } else {
                        {
                            let _ = (());
                            serde_json::Value::Null
                        }
                    }),
                )
                .unwrap(),
            ),
            (
                ("log_joins").to_string(),
                serde_json::to_value(
                    &(__truthy(
                        &(__get_or(&raw, "log_joins", serde_json::to_value(&(true)).unwrap())),
                    )),
                )
                .unwrap(),
            ),
            (
                ("log_leaves").to_string(),
                serde_json::to_value(
                    &(__truthy(
                        &(__get_or(&raw, "log_leaves", serde_json::to_value(&(true)).unwrap())),
                    )),
                )
                .unwrap(),
            ),
            (
                ("log_message_delete").to_string(),
                serde_json::to_value(
                    &(__truthy(
                        &(__get_or(
                            &raw,
                            "log_message_delete",
                            serde_json::to_value(&(true)).unwrap(),
                        )),
                    )),
                )
                .unwrap(),
            ),
            (
                ("log_roles").to_string(),
                serde_json::to_value(
                    &(__truthy(
                        &(__get_or(&raw, "log_roles", serde_json::to_value(&(true)).unwrap())),
                    )),
                )
                .unwrap(),
            ),
            (
                ("log_channels").to_string(),
                serde_json::to_value(
                    &(__truthy(
                        &(__get_or(&raw, "log_channels", serde_json::to_value(&(true)).unwrap())),
                    )),
                )
                .unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

pub async fn _send(guild: &Value, current: &Value, embed: __XlateEmbed) {
    if !(__truthy(
        &((current)
            .get("enabled")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "enabled")))
            .clone()),
    )) || (current)
        .get("channel_id")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "channel_id")))
        .clone()
        .is_none()
    {
        return;
    }
    let mut channel = guild.get_channel(
        (current)
            .get("channel_id")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "channel_id")))
            .clone(),
    );
    if channel.is_none() {
        return;
    }
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<()> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 = __xlate_catch_future((async || -> Option<()> {
            (channel.send()).await;
            None
        })())
        .await;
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
                    if __xlate_exc_matches(&__exc, "discord.Forbidden|discord.HTTPException") {
                        let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<()> {
                                __data_logger().debug(&format!(
                                    "サーバーログを送信できませんでした: guild={}",
                                    guild
                                        .get("id")
                                        .cloned()
                                        .unwrap_or(serde_json::to_value(&(())).unwrap())
                                ));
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
            return;
        }
    }
}

pub fn _member_embed(member: &Value, title: String, color: i64) -> __XlateEmbed {
    let mut embed = __XlateEmbed::new(
        Some(title),
        Some(
            member
                .get("mention")
                .cloned()
                .unwrap_or(serde_json::to_value(&("")).unwrap())
                .to_string(),
        ),
        None,
        Some(color),
        None,
    );
    embed.add_field(
        "ユーザーID".to_string(),
        format!(
            "{}",
            member
                .get("id")
                .cloned()
                .unwrap_or(serde_json::to_value(&("")).unwrap())
        ),
        true,
    );
    let mut created = member
        .get("created_at")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    if created.is_some() {
        embed.add_field(
            "アカウント作成".to_string(),
            format!("{}", discord.utils.format_dt(created, "R")),
            true,
        );
    }
    let mut joined = member
        .get("joined_at")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    if joined.is_some() {
        embed.add_field(
            "参加日時".to_string(),
            format!("{}", discord.utils.format_dt(joined, "R")),
            true,
        );
    }
    let mut roles = {
        let __v = (member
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
    }
    .iter()
    .filter(|role| {
        !(({
            let _ = &(**role);
            || false
        })())
    })
    .map(|role| (*role).clone())
    .collect::<Vec<_>>();
    if !(roles).is_empty() {
        embed.add_field(
            "ロール".to_string(),
            (__xlate_slice_vec(&roles, None, Some(10 as i64), None)
                .iter()
                .cloned()
                .map(|role| {
                    let _ = &role;
                    ""
                }))
            .collect::<Vec<_>>()
            .join(" "),
            false,
        );
    }
    embed
}

pub async fn on_member_join(cog: &Value, member: &Value) {
    let mut current = settings(member.guild.id);
    if !(__truthy(
        &((current)
            .get("log_joins")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "log_joins")))
            .clone()),
    )) {
        return;
    }
    (_send(
        member.guild,
        &(current),
        _member_embed(member, "メンバー参加".to_string(), 16777215),
    ))
    .await;
}

pub async fn on_member_remove(cog: &Value, member: &Value) {
    let mut current = settings(member.guild.id);
    if !(__truthy(
        &((current)
            .get("log_leaves")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "log_leaves")))
            .clone()),
    )) {
        return;
    }
    (_send(
        member.guild,
        &(current),
        _member_embed(member, "メンバー退出".to_string(), 16777215),
    ))
    .await;
}

pub async fn on_message_delete(cog: &Value, message: &Value) {
    let mut guild = message
        .get("guild")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    if guild.is_none() {
        return;
    }
    let mut current = settings(guild.id);
    if !(__truthy(
        &((current)
            .get("log_message_delete")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "log_message_delete")))
            .clone()),
    )) {
        return;
    }
    let mut embed = __XlateEmbed::new(
        Some("メッセージ削除".to_string()),
        None,
        None,
        Some(16777215),
        None,
    );
    let mut author = message
        .get("author")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    embed.add_field(
        "投稿者".to_string(),
        format!(
            "{} / ID {}",
            {
                let _ = &author;
                ""
            },
            {
                let _ = &author;
                ""
            }
        ),
        false,
    );
    embed.add_field(
        "チャンネル".to_string(),
        format!("<#{}>", getattr(message.channel, "id", 0)),
        false,
    );
    let mut content = {
        let __v = (message
            .get("content")
            .cloned()
            .unwrap_or(serde_json::to_value(&("")).unwrap()))
        .clone();
        if !(__v).is_empty() {
            __v
        } else {
            ""
        }
    }
    .trim()
    .to_string();
    embed.add_field(
        "内容".to_string(),
        {
            let __v = (__xlate_slice_str(&content, None, Some(1500 as i64), None)).clone();
            if !(__v).is_empty() {
                __v
            } else {
                "*本文なし*".to_string()
            }
        },
        false,
    );
    let mut attachments = {
        let __v = (message
            .get("attachments")
            .cloned()
            .unwrap_or(serde_json::to_value(&(Vec::<serde_json::Value>::new())).unwrap()))
        .clone();
        if !(__v).is_empty() {
            __v
        } else {
            vec![]
        }
    }
    .iter()
    .cloned()
    .collect::<Vec<_>>();
    if !(attachments).is_empty() {
        embed.add_field(
            "添付".to_string(),
            format!("{}件", ((attachments).len() as i64)),
            false,
        );
    }
    (_send(
        {
            let _ = (guild);
            &serde_json::Value::Null
        },
        &(current),
        embed,
    ))
    .await;
}

pub async fn on_guild_role_create(cog: &Value, role: &Value) {
    let mut current = settings(role.guild.id);
    if !(__truthy(
        &((current)
            .get("log_roles")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "log_roles")))
            .clone()),
    )) {
        return;
    }
    let mut embed = __XlateEmbed::new(
        Some("ロール作成".to_string()),
        Some(
            role.get("mention")
                .cloned()
                .unwrap_or(serde_json::to_value(&("")).unwrap())
                .to_string(),
        ),
        None,
        Some(16777215),
        None,
    );
    embed.add_field(
        "名前".to_string(),
        format!(
            "{}",
            role.get("name")
                .cloned()
                .unwrap_or(serde_json::to_value(&("")).unwrap())
        ),
        true,
    );
    embed.add_field(
        "ID".to_string(),
        format!(
            "{}",
            role.get("id")
                .cloned()
                .unwrap_or(serde_json::to_value(&("")).unwrap())
        ),
        true,
    );
    (_send(role.guild, &(current), embed)).await;
}

pub async fn on_guild_role_delete(cog: &Value, role: &Value) {
    let mut current = settings(role.guild.id);
    if !(__truthy(
        &((current)
            .get("log_roles")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "log_roles")))
            .clone()),
    )) {
        return;
    }
    let mut embed = __XlateEmbed::new(
        Some("ロール削除".to_string()),
        None,
        None,
        Some(16777215),
        None,
    );
    embed.add_field(
        "名前".to_string(),
        format!(
            "{}",
            role.get("name")
                .cloned()
                .unwrap_or(serde_json::to_value(&("")).unwrap())
        ),
        true,
    );
    embed.add_field(
        "ID".to_string(),
        format!(
            "{}",
            role.get("id")
                .cloned()
                .unwrap_or(serde_json::to_value(&("")).unwrap())
        ),
        true,
    );
    (_send(role.guild, &(current), embed)).await;
}

pub async fn on_guild_channel_create(cog: &Value, channel: &Value) {
    let mut guild = channel.guild;
    let mut current = settings(guild.id);
    if !(__truthy(
        &((current)
            .get("log_channels")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "log_channels")))
            .clone()),
    )) {
        return;
    }
    let mut embed = __XlateEmbed::new(
        Some("チャンネル作成".to_string()),
        Some(
            channel
                .get("mention")
                .cloned()
                .unwrap_or(serde_json::to_value(&("")).unwrap())
                .to_string(),
        ),
        None,
        Some(16777215),
        None,
    );
    embed.add_field(
        "名前".to_string(),
        channel_display_name(channel, "（不明）"),
        true,
    );
    embed.add_field(
        "種類".to_string(),
        format!(
            "{}",
            channel
                .get("type")
                .cloned()
                .unwrap_or(serde_json::to_value(&("")).unwrap())
        ),
        true,
    );
    (_send(guild, &(current), embed)).await;
}

pub async fn on_guild_channel_delete(cog: &Value, channel: &Value) {
    let mut guild = channel.guild;
    let mut current = settings(guild.id);
    if !(__truthy(
        &((current)
            .get("log_channels")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "log_channels")))
            .clone()),
    )) {
        return;
    }
    let mut embed = __XlateEmbed::new(
        Some("チャンネル削除".to_string()),
        None,
        None,
        Some(16777215),
        None,
    );
    embed.add_field(
        "名前".to_string(),
        channel_display_name(channel, "（不明）"),
        true,
    );
    embed.add_field(
        "種類".to_string(),
        format!(
            "{}",
            channel
                .get("type")
                .cloned()
                .unwrap_or(serde_json::to_value(&("")).unwrap())
        ),
        true,
    );
    (_send(guild, &(current), embed)).await;
}

// UNIMPLEMENTED: class ServerLogSettingsView: inheritance from AssistFeatureView is not supported in v1 (core/support/server_assist/features/serverlog.py:147:0)

pub fn build_view(cog: &Value, guild_id: i64) -> ServerLogSettingsView {
    ServerLogSettingsView::new(cog, guild_id)
}

fn main() {}
