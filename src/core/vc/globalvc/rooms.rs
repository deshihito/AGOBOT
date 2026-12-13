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
fn __xlate_fmt_f64(__v: f64) -> String {
    if __v.is_nan() {
        return "nan".to_string();
    }
    if __v.is_infinite() {
        return if __v.is_sign_negative() {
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
    let __abs = __v.abs();
    if __abs >= 1e16 || __abs < 1e-4 {
        let __raw = format!("{:e}", __v);
        if let Some((__mant, __exp_str)) = __raw.split_once('e') {
            let __exp: i32 = __exp_str.parse().unwrap_or(0);
            let __sign = if __exp < 0 { '-' } else { '+' };
            let __exp_abs = __exp.abs();
            return if __exp_abs < 10 {
                format!("{}e{}0{}", __mant, __sign, __exp_abs)
            } else {
                format!("{}e{}{}", __mant, __sign, __exp_abs)
            };
        }
        return __raw;
    }
    let __s = format!("{}", __v);
    if !__s.contains('.') && !__s.contains('e') {
        format!("{}.0", __s)
    } else {
        __s
    }
}
fn __xlate_monotonic() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f64()
}
fn __xlate_time_sleep(secs: f64) {
    if secs < 0.0 {
        __xlate_raise(
            "ValueError",
            "sleep length must be non-negative".to_string(),
        );
    }
    std::thread::sleep(std::time::Duration::from_secs_f64(secs));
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

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `array` has no Rust mapping (core/vc/globalvc/rooms.py:2:0)

// import asyncio (mapped)

// import dataclasses (mapped)

// import io (mapped)

// import logging (mapped)

// import re (mapped)

// import sys (mapped)

// import threading (mapped)

// import time (mapped)

// import types (types) (erased)

// typing import (Optional) (erased)

// import discord (subset mapped)

// UNIMPLEMENTED: import `discord.opus` has no Rust mapping (core/vc/globalvc/rooms.py:14:0)

// import discord.ext (subset mapped)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/globalvc/rooms.py:16:0)

// project import `core.vc` resolved via crate::

pub use crate::core::support::legacy::Responder;

pub use crate::core::vc::voice_session::VoiceBusy;
// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): get_manager (core/vc/globalvc/rooms.py:19:0)

pub use crate::core::vc::voice_recv_patch::patch_voice_recv_client;

pub use crate::core::support::messages::voice_connection_failed;
// UNIMPLEMENTED: project import `core.support.messages` has unresolved symbol(s): VOICE_NOT_JOINED (core/vc/globalvc/rooms.py:21:0)

// UNIMPLEMENTED: project import `core.vc.voice_media` has unresolved symbol(s): add_audio_source, add_receive_sink, remove_audio_source, remove_receive_sink (core/vc/globalvc/rooms.py:22:0)

pub use crate::core::vc::globalvc::common::*;

pub use crate::core::vc::globalvc::common::PLAYBACK_WATCHDOG_IDLE_SECONDS;
pub use crate::core::vc::globalvc::common::PLAYBACK_WATCHDOG_SECONDS;
pub use crate::core::vc::globalvc::common::STALE_VC_GRACE_SECONDS;

pub use crate::core::vc::globalvc::themes::theme_day;
pub use crate::core::vc::globalvc::themes::theme_for;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.sio_globalVC")))
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct RoomConfig {
    pub name: String,
    pub owner_id: i64,
    pub owner_guild_id: i64,
    pub max_servers: i64,
    pub private: bool,
    pub password: String,
    pub description: String,
    pub created_at: f64,
    pub permanent: bool,
    pub theme: String,
    pub theme_auto: bool,
    pub text_chat: bool,
    pub language: String,
}
impl std::fmt::Display for RoomConfig {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "RoomConfig(")?;
        write!(
            __f,
            "name='{}'",
            self.name.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "owner_id={}", self.owner_id)?;
        write!(__f, ", ")?;
        write!(__f, "owner_guild_id={}", self.owner_guild_id)?;
        write!(__f, ", ")?;
        write!(__f, "max_servers={}", self.max_servers)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "private={}",
            if self.private { "True" } else { "False" }
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "password='{}'",
            self.password.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "description='{}'",
            self.description.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "created_at={}", __xlate_fmt_f64(self.created_at))?;
        write!(__f, ", ")?;
        write!(
            __f,
            "permanent={}",
            if self.permanent { "True" } else { "False" }
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "theme='{}'",
            self.theme.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "theme_auto={}",
            if self.theme_auto { "True" } else { "False" }
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "text_chat={}",
            if self.text_chat { "True" } else { "False" }
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "language='{}'",
            self.language.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ")")
    }
}
impl RoomConfig {
    pub fn __xlate_placeholder() -> Self {
        Self {
            name: String::new(),
            owner_id: 0i64,
            owner_guild_id: 0i64,
            max_servers: 0i64,
            private: false,
            password: String::new(),
            description: String::new(),
            created_at: 0.0f64,
            permanent: false,
            theme: String::new(),
            theme_auto: false,
            text_chat: false,
            language: String::new(),
        }
    }
    pub fn new(
        name: String,
        owner_id: i64,
        owner_guild_id: i64,
        max_servers: i64,
        private: bool,
        password: String,
        description: String,
        created_at: f64,
        permanent: bool,
        theme: String,
        theme_auto: bool,
        text_chat: bool,
        language: String,
    ) -> Self {
        Self {
            name,
            owner_id,
            owner_guild_id,
            max_servers,
            private,
            password,
            description,
            created_at,
            permanent,
            theme,
            theme_auto,
            text_chat,
            language,
        }
    }
}

pub fn __global_ROOMS() -> &'static std::sync::Mutex<HashMap<String, RoomConfig>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<HashMap<String, RoomConfig>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

pub fn __data_GLOBAL_ROOMS() -> &'static HashMap<String, Vec<VoiceRecvClient>> {
    static DATA: std::sync::OnceLock<HashMap<String, Vec<VoiceRecvClient>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

pub fn _room_to_dict(room: RoomConfig) -> Value {
    serde_json::Value::Object(
        vec![
            (
                ("name").to_string(),
                serde_json::to_value(&(room.name)).unwrap(),
            ),
            (
                ("owner_id").to_string(),
                serde_json::to_value(&(room.owner_id)).unwrap(),
            ),
            (
                ("owner_guild_id").to_string(),
                serde_json::to_value(&(room.owner_guild_id)).unwrap(),
            ),
            (
                ("max_servers").to_string(),
                serde_json::to_value(&(room.max_servers)).unwrap(),
            ),
            (
                ("private").to_string(),
                serde_json::to_value(&(room.private)).unwrap(),
            ),
            (
                ("password").to_string(),
                serde_json::to_value(&(room.password)).unwrap(),
            ),
            (
                ("description").to_string(),
                serde_json::to_value(&(room.description)).unwrap(),
            ),
            (
                ("created_at").to_string(),
                serde_json::to_value(&(room.created_at)).unwrap(),
            ),
            (
                ("permanent").to_string(),
                serde_json::to_value(&(room.permanent)).unwrap(),
            ),
            (
                ("theme").to_string(),
                serde_json::to_value(&(room.theme)).unwrap(),
            ),
            (
                ("theme_auto").to_string(),
                serde_json::to_value(&(room.theme_auto)).unwrap(),
            ),
            (
                ("text_chat").to_string(),
                serde_json::to_value(&(room.text_chat)).unwrap(),
            ),
            (
                ("language").to_string(),
                serde_json::to_value(&(room.language)).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

// UNIMPLEMENTED: function `_room_from_dict` has unannotated parameter(s): data (core/vc/globalvc/rooms.py:77:0)

pub fn __data_OFFICIAL_ROOMS() -> &'static HashMap<String, (String, String, String, String)> {
    static DATA: std::sync::OnceLock<HashMap<String, (String, String, String, String)>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        HashMap::from([
            (
                "ja".to_string(),
                (
                    "日本語・日替わりテーマ".to_string(),
                    "毎日テーマが変わる常設ルームです。テーマに沿って雑談しましょう。".to_string(),
                    "日本語・フリー雑談".to_string(),
                    "テーマなしの自由な常設ルームです。".to_string(),
                ),
            ),
            (
                "en".to_string(),
                (
                    ("English - Daily Theme").to_string(),
                    ("A permanent room with a new theme every day.").to_string(),
                    ("English - Free Chat").to_string(),
                    ("A permanent room with no theme. Chat about anything.").to_string(),
                ),
            ),
            (
                "zh".to_string(),
                (
                    ("中文 - 每日主题").to_string(),
                    "每天更换主题的常设房间。".to_string(),
                    ("中文 - 自由聊天").to_string(),
                    "没有主题的自由常设房间。".to_string(),
                ),
            ),
            (
                "ko".to_string(),
                (
                    ("한국어 - 오늘의 테마").to_string(),
                    ("매일 테마가 바뀌는 상설 방입니다.").to_string(),
                    ("한국어 - 자유 채팅").to_string(),
                    ("테마 없는 자유로운 상설 방입니다.").to_string(),
                ),
            ),
            (
                "id".to_string(),
                (
                    ("Bahasa Indonesia - Tema Harian").to_string(),
                    ("Ruang permanen dengan tema baru setiap hari.").to_string(),
                    ("Bahasa Indonesia - Obrolan Bebas").to_string(),
                    ("Ruang permanen tanpa tema. Bebas mengobrol apa saja.").to_string(),
                ),
            ),
            (
                "th".to_string(),
                (
                    ("ไทย - ธีมประจำวัน").to_string(),
                    "ห้องถาวรที่เปลี่ยนธีมทุกวัน".to_string(),
                    ("ไทย - ห้องคุยอิสระ").to_string(),
                    ("ห้องถาวรไม่มีธีม คุยได้ทุกเรื่อง").to_string(),
                ),
            ),
            (
                "ar".to_string(),
                (
                    ("العربية - موضوع اليوم").to_string(),
                    ("غرفة دائمة بموضوع جديد كل يوم.").to_string(),
                    ("العربية - دردشة حرة").to_string(),
                    ("غرفة دائمة بدون موضوع. دردش بحرية.").to_string(),
                ),
            ),
            (
                "hi".to_string(),
                (
                    ("हिन्दी - दैनिक थीम").to_string(),
                    ("हर दिन नई थीम वाला स्थायी रूम।").to_string(),
                    ("हिन्दी - फ्री चैट").to_string(),
                    ("बिना थीम का स्थायी रूम। किसी भी विषय पर बात करें।").to_string(),
                ),
            ),
        ])
    })
}

pub fn ensure_official_rooms() -> Vec<String> {
    let mut created: Vec<String> = Vec::<String>::new();
    for (code, (theme_name, theme_desc, free_name, free_desc)) in __data_OFFICIAL_ROOMS().iter() {
        for (name, desc, auto) in (
            (theme_name, theme_desc, true),
            (free_name, free_desc, false),
        ) {
            if __global_ROOMS().lock().unwrap().clone().contains_key(&name) {
                continue;
            }
            {
                let __k = name;
                let __v = RoomConfig::new(
                    name,
                    0,
                    0,
                    0,
                    false,
                    "".to_string(),
                    desc,
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_secs_f64(),
                    true,
                    "".to_string(),
                    auto,
                    false,
                    code,
                );
                __global_ROOMS().lock().unwrap().insert(__k, __v);
            }
            created.push(name);
        }
    }
    if !(created).is_empty() {
        _persist_rooms();
        __data_logger().info(&format!(
            "グローバルVC: 公式の常設ルームを作成しました: {}",
            created.join(", ")
        ));
    }
    created
}

pub fn rotate_room_themes(now: Option<__XlateDatetime>) -> Vec<String> {
    let mut day = theme_day(now);
    let mut changed: Vec<String> = Vec::<String>::new();
    for room in __global_ROOMS()
        .lock()
        .unwrap()
        .clone()
        .values()
        .cloned()
        .collect::<Vec<_>>()
    {
        if !(room.permanent) || !(room.theme_auto) {
            continue;
        }
        let mut theme = theme_for(
            room.name,
            day,
            Some({
                let __v = (room.language).clone();
                if !(__v).is_empty() {
                    __v
                } else {
                    "ja".to_string()
                }
            }),
            { None },
        );
        if __truthy(
            &({
                let __v = (theme).clone();
                if !(__v).is_empty() {
                    serde_json::to_value(&(theme != room.theme)).unwrap()
                } else {
                    serde_json::to_value(&(__v)).unwrap()
                }
            }),
        ) {
            room.theme = theme.clone();
            changed.push(room.name);
        }
    }
    if !(changed).is_empty() {
        _persist_rooms();
    }
    changed
}

pub fn _persist_rooms() {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<()> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                let mut store = crate::core::vc::voice_restore::get_store();
                store.set_section(
                    "gvc_rooms".to_string(),
                    &(serde_json::Value::Object(
                        __global_ROOMS()
                            .lock()
                            .unwrap()
                            .clone()
                            .iter()
                            .map(|(__k, __v)| (__k.clone(), __v.clone()))
                            .collect::<Vec<_>>()
                            .iter()
                            .filter_map(|__comp_item| {
                                let (name, room) = __comp_item.clone();
                                Some((name, (_room_to_dict(room)).clone()))
                            })
                            .collect::<serde_json::Map<_, _>>(),
                    )),
                );
                store.flush();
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
                            || -> Option<()> {
                                __data_logger().debug(&format!(
                                    "{}",
                                    "グローバルVC: ルーム定義の保存に失敗しました"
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

pub fn _load_rooms() {
    let mut saved: Value = serde_json::Value::Null;
    {
        __xlate_install_exc_hook();
        let mut __try_ret_5: Option<()> = None;
        let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_4 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                saved =
                    crate::core::vc::voice_restore::get_store().section("gvc_rooms".to_string());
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
                            || -> Option<()> {
                                __data_logger().debug(&format!(
                                    "{}",
                                    "グローバルVC: ルーム定義の読み込みに失敗しました"
                                ));
                                return Some(());
                                None
                            },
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
    for (name, data) in saved.as_object().unwrap().iter() {
        let mut room = _room_from_dict(data);
        if room.is_some()
            && !__global_ROOMS()
                .lock()
                .unwrap()
                .clone()
                .contains_key(&room.clone().unwrap().name)
        {
            {
                let __k = room.clone().unwrap().name;
                let __v = room.clone().unwrap();
                __global_ROOMS().lock().unwrap().insert(__k, __v);
            }
        }
    }
}

// UNIMPLEMENTED: function `_persist_join` has unannotated parameter(s): voice_channel_id, text_channel_id, user (core/vc/globalvc/rooms.py:191:0)

pub fn _clear_join(guild_id: i64) {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_9: Option<()> = None;
        let mut __try_pend_10: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_8 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                let mut store = crate::core::vc::voice_restore::get_store();
                store.set_entry("gvc_joins".to_string(), format!("{}", guild_id), { None });
                store.flush();
                None
            }));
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
                        let __h_res_11 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<()> {
                                __data_logger().debug(&format!(
                                    "グローバルVC: 参加状態の削除に失敗しました guild={}",
                                    guild_id
                                ));
                                None
                            },
                        ));
                        match __h_res_11 {
                            Ok(__hr) => {
                                __try_ret_9 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_10 = Some(__hp);
                            }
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

pub fn _room_members(room_name: String) -> Vec<Value> {
    let mut seen: HashSet<i64> = {
        let __src: HashSet<Value> = (std::collections::HashSet::new());
        __src
            .into_iter()
            .map(|__x| (__x).as_i64().unwrap())
            .collect::<HashSet<i64>>()
    };
    let mut members: Vec<Value> = Vec::<serde_json::Value>::new();
    for vc in __data_GLOBAL_ROOMS()
        .get(&room_name)
        .cloned()
        .unwrap_or(vec![])
    {
        let mut channel = getattr(vc, "channel", ());
        for member in {
            let __v = ({
                let _ = &channel;
                ()
            })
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
            if {
                let _ = &member;
                false
            } {
                continue;
            }
            let mut member_id = {
                let _ = &member;
                ()
            };
            if member_id.is_none() || seen.contains(&member_id) {
                continue;
            }
            {
                seen.insert(member_id);
            };
            members.push(serde_json::to_value(&((member, getattr(vc, "guild", ())))).unwrap());
        }
    }
    members
}

pub fn _room_user_count(room_name: String) -> i64 {
    ((_room_members(room_name)).len() as i64)
}

pub fn _remove_vc_from_rooms(vc: VoiceRecvClient) -> Option<String> {
    for (room_name, clients) in __data_GLOBAL_ROOMS()
        .iter()
        .map(|(__k, __v)| (__k.clone(), __v.clone()))
        .collect::<Vec<_>>()
        .iter()
        .cloned()
        .collect::<Vec<_>>()
    {
        if clients.contains(&(vc)) {
            {
                let __v = vc;
                match clients.iter().position(|__x| __x == &__v) {
                    Some(__p) => {
                        clients.remove(__p);
                    }
                    None => {
                        __xlate_raise("ValueError", "list.remove(x): x not in list".to_string())
                    }
                }
            };
            if !(!(clients).is_empty()) {
                {
                    let __k = room_name;
                    if __data_GLOBAL_ROOMS().remove(&__k).is_none() {
                        __xlate_raise("KeyError", format!("'{}'", __k));
                    }
                }
            }
            return Some(room_name);
        }
    }
    {
        None
    }
}

pub fn _prune_dead_clients(room_name: Option<String>) {
    let mut now = __xlate_monotonic();
    let mut names = if (room_name).as_ref().is_some_and(|__x| !__x.is_empty()) {
        vec![room_name.clone().unwrap()]
    } else {
        (__data_GLOBAL_ROOMS())
            .keys()
            .cloned()
            .collect::<Vec<_>>()
            .into_iter()
            .collect::<Vec<_>>()
    };
    for name in names {
        for vc in __data_GLOBAL_ROOMS()
            .get(&name)
            .cloned()
            .map(|__v| Some(__v))
            .unwrap_or({
                let _ = (());
                None
            })
            .into_iter()
            .collect::<Vec<_>>()
        {
            // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (connected) escape into enclosing scope (core/vc/globalvc/rooms.py:258:12)
            if connected {
                vc._gvc_down_since = ();
                continue;
            }
            let mut since = getattr(vc, "_gvc_down_since", ());
            if since.is_none() {
                vc._gvc_down_since = now;
            } else if now - since >= STALE_VC_GRACE_SECONDS {
                __data_logger().info(&format!(
                    "グローバルVC: 切断されたままの接続を一覧から外します (room={})",
                    name
                ));
                _remove_vc_from_rooms(vc);
                {
                    __xlate_install_exc_hook();
                    let mut __try_ret_13: Option<()> = None;
                    let mut __try_pend_14: Option<Box<dyn std::any::Any + Send>> = None;
                    let __try_res_12 =
                        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                            vc.stop_listening();
                            None
                        }));
                    match __try_res_12 {
                        Ok(__r) => {
                            if __r.is_some() {
                                __try_ret_13 = __r;
                            } else {
                            }
                        }
                        Err(__payload) => {
                            if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                                let __exc = __exc.clone();
                                if __xlate_exc_matches(&__exc, "Exception") {
                                    let __h_res_15 = std::panic::catch_unwind(
                                        std::panic::AssertUnwindSafe(|| -> Option<()> {
                                            __data_logger().debug(&format!(
                                                "{}",
                                                "stop_listening 失敗 (無視)"
                                            ));
                                            None
                                        }),
                                    );
                                    match __h_res_15 {
                                        Ok(__hr) => {
                                            __try_ret_13 = __hr;
                                        }
                                        Err(__hp) => {
                                            __try_pend_14 = Some(__hp);
                                        }
                                    }
                                } else {
                                    __try_pend_14 = Some(__payload);
                                }
                            } else {
                                __try_pend_14 = Some(__payload);
                            }
                        }
                    }
                    if let Some(__p) = __try_pend_14 {
                        std::panic::resume_unwind(__p);
                    }
                    if let Some(__v) = __try_ret_13 {
                        return;
                    }
                }
            }
        }
    }
}

pub async fn _disconnect_and_cleanup(vc: VoiceRecvClient) {
    _remove_vc_from_rooms(vc);
    {
        __xlate_install_exc_hook();
        let mut __try_ret_17: Option<()> = None;
        let mut __try_pend_18: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_16 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                vc.stop_listening();
                None
            }));
        match __try_res_16 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_17 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_19 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<()> {
                                __data_logger().debug(&format!("{}", "stop_listening 失敗 (無視)"));
                                None
                            },
                        ));
                        match __h_res_19 {
                            Ok(__hr) => {
                                __try_ret_17 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_18 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_18 = Some(__payload);
                    }
                } else {
                    __try_pend_18 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_18 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_17 {
            return;
        }
    }
    {
        __xlate_install_exc_hook();
        let mut __try_ret_21: Option<()> = None;
        let mut __try_pend_22: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_20 = __xlate_catch_future((async || -> Option<()> {
            (vc.disconnect()).await;
            None
        })())
        .await;
        match __try_res_20 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_21 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_23 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<()> {
                                __data_logger().debug(&format!("{}", "disconnect 失敗 (無視)"));
                                None
                            },
                        ));
                        match __h_res_23 {
                            Ok(__hr) => {
                                __try_ret_21 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_22 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_22 = Some(__payload);
                    }
                } else {
                    __try_pend_22 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_22 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_21 {
            return;
        }
    }
}

pub fn _watchdog_interval_seconds(mut rooms: Option<Value>) -> f64 {
    rooms = if rooms.is_none() {
        __data_GLOBAL_ROOMS()
    } else {
        rooms.clone().unwrap()
    };
    if rooms.values().into_iter().any(|__x| __x) {
        return PLAYBACK_WATCHDOG_SECONDS;
    }
    PLAYBACK_WATCHDOG_IDLE_SECONDS
}

pub const _WEBHOOK_BANNED_WORDS: ((&str, &str, &str), &[&str]) =
    (("discord", "i", "і"), &["clyde", "y", "у"]);

pub fn _safe_webhook_username(mut name: String) -> String {
    for (word, ch, repl) in _WEBHOOK_BANNED_WORDS.into_iter() {
        name = __XlatePattern::new(&word).sub(
            &|m| {
                m.group(0)
                    .replace(ch, repl)
                    .replace(ch.upper(), repl.upper())
            },
            &name,
        );
    }
    {
        let __v = (__xlate_slice_str(&name, None, Some(80 as i64), None)
            .trim()
            .to_string())
        .clone();
        if !(__v).is_empty() {
            __v
        } else {
            "unknown".to_string()
        }
    }
}

pub fn _can_delete_room(room: RoomConfig, user: (), guild: ()) -> bool {
    if user.id == room.owner_id {
        return true;
    }
    if guild.is_none() || guild.id != room.owner_guild_id {
        return false;
    }
    let mut permissions = {
        let _ = &user;
        ()
    };
    {
        let _ = (permissions);
        false
    }
    &&permissions.manage_guild
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_25: Option<()> = None;
            let mut __try_pend_26: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_24 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    // UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/globalvc/rooms.py:24:4)
                    None
                }));
            match __try_res_24 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_25 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_27 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<()> {
                                    let mut np = ();
                                    None
                                }),
                            );
                            match __h_res_27 {
                                Ok(__hr) => {
                                    __try_ret_25 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_26 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_26 = Some(__payload);
                        }
                    } else {
                        __try_pend_26 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_26 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_25 {
                return;
            }
        }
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
