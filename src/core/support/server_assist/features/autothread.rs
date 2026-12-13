//! Create a thread for every message in a configured channel.

use std::collections::HashSet;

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
fn __xlate_splitlines(__s: &str) -> Vec<String> {
    let mut __out: Vec<String> = Vec::new();
    let mut __cur = String::new();
    let mut __chars = __s.chars().peekable();
    while let Some(__c) = __chars.next() {
        match __c {
            '\n' | '\u{b}' | '\u{c}' | '\u{1c}' | '\u{1d}' | '\u{1e}' | '\u{85}' | '\u{2028}'
            | '\u{2029}' => {
                __out.push(std::mem::take(&mut __cur));
            }
            '\r' => {
                if __chars.peek() == Some(&'\n') {
                    __chars.next();
                }
                __out.push(std::mem::take(&mut __cur));
            }
            _ => __cur.push(__c),
        }
    }
    if !__cur.is_empty() {
        __out.push(__cur);
    }
    __out
}
fn __xlate_str_find(__s: &str, __sub: &str) -> i64 {
    if __sub.is_empty() {
        return 0;
    }
    match __s.find(__sub) {
        Some(__b) => __s[..__b].chars().count() as i64,
        None => -1,
    }
}
fn __xlate_str_rfind(__s: &str, __sub: &str) -> i64 {
    if __sub.is_empty() {
        return __s.chars().count() as i64;
    }
    match __s.rfind(__sub) {
        Some(__b) => __s[..__b].chars().count() as i64,
        None => -1,
    }
}
fn __xlate_str_count(__s: &str, __sub: &str) -> i64 {
    if __sub.is_empty() {
        return __s.chars().count() as i64 + 1;
    }
    __s.matches(__sub).count() as i64
}
fn __xlate_str_pad(__s: &str, __width: i64, __fill: &str, __mode: &str) -> String {
    let __fill_c = __fill.chars().next().unwrap_or(' ');
    let __len = __s.chars().count() as i64;
    if __width <= __len {
        return __s.to_string();
    }
    let __pad = (__width - __len) as usize;
    match __mode {
        "ljust" => format!("{}{}", __s, __fill_c.to_string().repeat(__pad)),
        "rjust" => format!("{}{}", __fill_c.to_string().repeat(__pad), __s),
        "zfill" => {
            let __sign_len = if __s.starts_with('+') || __s.starts_with('-') {
                1
            } else {
                0
            };
            format!(
                "{}{}{}",
                &__s[..__sign_len],
                "0".repeat(__pad),
                &__s[__sign_len..]
            )
        }
        _ => {
            let __left = __pad / 2 + (__pad & __width as usize & 1);
            let __right = __pad - __left;
            format!(
                "{}{}{}",
                __fill_c.to_string().repeat(__left),
                __s,
                __fill_c.to_string().repeat(__right)
            )
        }
    }
}
fn __xlate_partition(__s: &str, __sep: &str, __right: bool) -> (String, String, String) {
    if __sep.is_empty() {
        __xlate_raise("ValueError", "empty separator".to_string());
    }
    let __pos = if __right {
        __s.rfind(__sep)
    } else {
        __s.find(__sep)
    };
    match __pos {
        Some(__b) => (
            __s[..__b].to_string(),
            __sep.to_string(),
            __s[__b + __sep.len()..].to_string(),
        ),
        None => {
            if __right {
                (String::new(), String::new(), __s.to_string())
            } else {
                (__s.to_string(), String::new(), String::new())
            }
        }
    }
}
fn __xlate_casefold(__s: &str) -> String {
    let mut __out = String::new();
    for __c in __s.chars() {
        match __c {
            '\u{df}' | '\u{1e9e}' => __out.push_str("ss"),
            '\u{fb00}' => __out.push_str("ff"),
            '\u{fb01}' => __out.push_str("fi"),
            '\u{fb02}' => __out.push_str("fl"),
            '\u{fb03}' => __out.push_str("ffi"),
            '\u{fb04}' => __out.push_str("ffl"),
            '\u{fb05}' | '\u{fb06}' => __out.push_str("st"),
            _ => __out.extend(__c.to_lowercase()),
        }
    }
    __out
}

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import logging (mapped)

// import collections (mapped)

// typing import (Any) (erased)

// import discord (subset mapped)

pub use crate::core::support::server_assist::get_settings;
pub use crate::core::support::server_assist::update_settings;
pub use crate::core::support::server_assist::Feature;

pub use crate::core::support::server_assist::ui::channel_label;
pub use crate::core::support::server_assist::ui::notice_line;
pub use crate::core::support::server_assist::ui::AssistFeatureView;

pub use crate::core::support::server_assist::ui::AssistChannelSelect;
pub use crate::core::support::server_assist::ui::AssistToggleButton;
// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): required_field (core/support/server_assist/features/autothread.py:13:0)

pub use crate::core::support::messages::ASSIST_MANAGE_REQUIRED;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.server_assist.features.autothread"))
}

pub const KEY: &str = "autothread";

pub const ARCHIVE_CHOICES: &[(i64, &str)] = &[
    (60, "1時間"),
    (1440, "1日"),
    (4320, "3日"),
    (10080, "1週間"),
];

pub const DEFAULT_ARCHIVE: i64 = 1440;

pub const SEEN_LIMIT: i64 = 1000;

pub const MAX_PENDING_TASKS: i64 = 100;

pub fn __data__seen() -> &'static OrderedDict {
    static DATA: std::sync::OnceLock<OrderedDict> = std::sync::OnceLock::new();
    DATA.get_or_init(|| Vec::new())
}

pub fn __global__tasks() -> &'static std::sync::Mutex<HashSet<Task>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<HashSet<Task>>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(std::collections::HashSet::new()))
}

pub fn __data_FEATURE() -> &'static Feature {
    static DATA: std::sync::OnceLock<Feature> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        Feature::new(
            KEY.to_string(),
            "自動スレッド".to_string(),
            "指定したチャンネルの各メッセージにスレッドを作ります。".to_string(),
            80,
            "core.support.server_assist.features.autothread".to_string(),
        )
    })
}

pub fn settings(guild_id: i64) -> Value {
    let mut raw = get_settings(guild_id, KEY.to_string());
    let mut channel_id = __get(&raw, "channel_id");
    let mut archive = __get(&raw, "archive_minutes");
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
                    &(if (channel_id.is_boolean() || channel_id.is_i64() || channel_id.is_u64())
                        && !({
                            let _ = &{
                                let __v = &(channel_id);
                                if let Some(__b) = __v.as_bool() {
                                    __b as i64
                                } else {
                                    __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                                }
                            };
                            false
                        })
                    {
                        serde_json::to_value(
                            &({
                                let __v = &(channel_id);
                                if let Some(__b) = __v.as_bool() {
                                    __b as i64
                                } else {
                                    __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                                }
                            }),
                        )
                        .unwrap()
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
                ("archive_minutes").to_string(),
                (if ARCHIVE_CHOICES.iter().any(|(__k, _)| *__k == archive) {
                    (archive).clone()
                } else {
                    serde_json::to_value(&(DEFAULT_ARCHIVE)).unwrap()
                })
                .clone(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

pub fn _thread_name(message: &Value) -> String {
    let mut content = format!("{}", {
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
    })
    .trim()
    .to_string();
    let mut first_line = if !(content).is_empty() {
        __xlate_index(&__xlate_splitlines(&content), 0 as i64)
            .trim()
            .to_string()
    } else {
        "".to_string()
    };
    __xlate_slice_str(
        &{
            let __v = (first_line).clone();
            if !(__v).is_empty() {
                __v
            } else {
                "新しいスレッド".to_string()
            }
        },
        None,
        Some(100 as i64),
        None,
    )
}

pub fn reset_state() {
    __data__seen().clear();
}

pub fn _remember(message_id: i64) -> bool {
    if __data__seen().contains(&message_id) {
        return false;
    }
    // UNIMPLEMENTED: subscript assignment to a shared data global is unsupported (core/support/server_assist/features/autothread.py:70:4)
    while ((__data__seen()).len() as i64) > SEEN_LIMIT {
        __data__seen().popitem();
    }
    true
}

pub async fn drain() {
    if !(__global__tasks().lock().unwrap().clone()).is_empty() {
        (todo!("UNIMPLEMENTED: `asyncio.gather()` requires an async runtime (tokio/async-std) and is unsupported")).await;
    }
}

pub async fn shutdown(cog: &Value) {
    let mut tasks = __global__tasks()
        .lock()
        .unwrap()
        .clone()
        .iter()
        .cloned()
        .collect::<Vec<_>>();
    for task in tasks {
        task.cancel();
    }
    if !(tasks).is_empty() {
        (todo!("UNIMPLEMENTED: `asyncio.gather()` requires an async runtime (tokio/async-std) and is unsupported")).await;
    }
}

pub async fn _create_thread(
    message: &Value,
    name: String,
    archive_minutes: i64,
    guild_id: &Value,
    channel_id: &Value,
) {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<()> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 = __xlate_catch_future((async || -> Option<()> {
            (message.create_thread()).await;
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
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<()> {
                                __data_logger().exception(&format!(
                                    "自動スレッドを作成できませんでした: guild={} channel={}",
                                    guild_id, channel_id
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

pub async fn on_message(cog: &Value, message: &Value) {
    let mut guild = message
        .get("guild")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    if guild.is_none() {
        return;
    }
    let mut current = settings({
        let _ = &guild;
        0
    });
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
    let mut author = message
        .get("author")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    if author.is_none() || {
        let _ = &author;
        false
    } {
        return;
    }
    let mut channel = message
        .get("channel")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    if channel.is_none() || {
        let _ = &channel;
        ()
    } != (current)
        .get("channel_id")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "channel_id")))
        .clone()
    {
        return;
    }
    let mut me = {
        let _ = &guild;
        ()
    };
    if me.is_some() {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_5: Option<()> = None;
            let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_4 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    if !(getattr(channel.permissions_for(me), "create_public_threads", false)) {
                        return Some(());
                    }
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
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_7 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<()> { None },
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
                return;
            }
        }
    }
    let mut message_id = message
        .get("id")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    if message_id.is_some() {
        if !(_remember(message_id)) {
            return;
        }
    }
    if message
        .get("thread")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap())
        .is_some()
    {
        return;
    }
    let mut create_thread = message
        .get("create_thread")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    if !({
        let _ = &create_thread;
        false
    }) {
        return;
    }
    if ((__global__tasks().lock().unwrap().clone()).len() as i64) >= MAX_PENDING_TASKS {
        __data_logger().debug(&format!(
            "自動スレッドの待ちタスクが上限に達しました: guild={} channel={}",
            {
                let _ = &guild;
                ()
            },
            (current)
                .get("channel_id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "channel_id")))
                .clone()
        ));
        return;
    }
    let mut task = todo!("UNIMPLEMENTED: `asyncio.create_task()` requires an async runtime (tokio/async-std) and is unsupported");
    {
        let __ga0 = task;
        let mut __g = __global__tasks().lock().unwrap();
        __g.add(__ga0)
    };
    task.add_done_callback(__global__tasks().lock().unwrap().clone().discard);
}

// UNIMPLEMENTED: class AutoThreadArchiveSelect: inheritance from discord.ui.Select is not supported in v1 (core/support/server_assist/features/autothread.py:149:0)

// UNIMPLEMENTED: class AutoThreadSettingsView: inheritance from AssistFeatureView is not supported in v1 (core/support/server_assist/features/autothread.py:173:0)

pub fn build_view(cog: &Value, guild_id: i64) -> AutoThreadSettingsView {
    AutoThreadSettingsView::new(cog, guild_id)
}

fn main() {}
