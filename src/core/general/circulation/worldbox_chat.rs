//! AGO WORLD BOX のユニオンチャット → Discord チャンネル連携ワーカー。
//!
//! Web が bot_kv の名前空間 ``worldbox_chat_outbox`` に積んだ送信箱を読み、
//! 連携先チャンネルへ投稿してエントリを削除する。経済ワーカー
//! （worldbox_economy）と同じ「Web は積むだけ、Bot が適用する」形で、
//! メンションは一切許可しない（allowed_mentions は呼び出し側で全無効化する）。
//!
//! 二重投稿の防止: 送信前に claim（status "sending" + トークン + 時刻）を
//! 書き込み、再読込で自分の claim か確認してから投稿する。投稿成功と削除の
//! あいだに死んでも、次回ポーリングは新鮮な claim を見て再送しない。claim
//! だけ古く残ったエントリは「投稿済みか不明」なので再送せず破棄する
//! （安全側。チャット1行の欠落より二重投稿の害が大きい）。

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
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
fn __truediv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
    }
    a / b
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

// import json (mapped)

// import logging (mapped)

// import re (mapped)

// import time (mapped)

// import uuid (mapped)

// typing import (Any, Awaitable, Callable) (erased)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.general.circulation.worldbox_chat"))
}

pub const NAMESPACE: &str = "worldbox_chat_outbox";

pub const POLL_SECONDS: f64 = 15.0;

pub const MAX_BATCH: i64 = 20;

pub fn __data_ENTRY_MAX_AGE_SECONDS() -> &'static i64 {
    static DATA: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    DATA.get_or_init(|| 24 * 60 * 60)
}

pub const CLAIM_STALE_SECONDS: f64 = 90.0;

pub fn __data__CHANNEL_ID_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"^\\d{17,20}$"))
}

pub const TEXT_MAX_CHAT: i64 = 120;

pub const TEXT_MAX_EVENT: i64 = 240;

pub fn _now_seconds() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
}

pub fn _now_ms() -> i64 {
    (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
        * 1000.0 as i64)
}

pub fn parse_outbox_entry(mut raw: &Value) -> Option<Value> {
    if (raw.is_string()) {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<Option<Value>> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<Option<Value>> {
                    raw = serde_json::from_str::<serde_json::Value>(
                        &raw.as_str().unwrap().to_string(),
                    )
                    .unwrap();
                    None
                },
            ));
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
                                || -> Option<Option<Value>> {
                                    return Some({ None });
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
    }
    if !(raw.is_object()) {
        return { None };
    }
    let mut entry_id = __get(&raw, "id");
    let mut channel_id = __get(&raw, "channelId");
    let mut name = __get(&raw, "name");
    let mut text = __get(&raw, "text");
    let mut at = __get(&raw, "at");
    if !(entry_id.is_string()) || !(!(entry_id.as_str().unwrap().to_string()).is_empty()) {
        return { None };
    }
    if !(channel_id.is_string())
        || !((__data__CHANNEL_ID_RE().match_(&channel_id.as_str().unwrap().to_string()))
            .as_ref()
            .is_some_and(|__x| true))
    {
        return { None };
    }
    if !(name.is_string())
        || !(text.is_string())
        || !(!(text.as_str().unwrap().to_string()).is_empty())
    {
        return { None };
    }
    if !((at.is_boolean() || at.is_i64() || at.is_u64()) || at.is_f64()) || at <= 0 {
        return { None };
    }
    let mut status = __get(&raw, "status");
    if !((), "pending".to_string(), "sending".to_string()).contains(&status) {
        return { None };
    }
    let mut kind = if __get(&raw, "kind").as_str() == Some("event") {
        "event"
    } else {
        "chat"
    };
    let mut max_len = if kind == "event" {
        TEXT_MAX_EVENT
    } else {
        TEXT_MAX_CHAT
    };
    let mut claim = __get(&raw, "claim");
    Some(serde_json::Value::Object(
        vec![
            (
                ("id").to_string(),
                serde_json::to_value(&(entry_id.as_str().unwrap().to_string())).unwrap(),
            ),
            (
                ("channelId").to_string(),
                serde_json::to_value(&(channel_id.as_str().unwrap().to_string())).unwrap(),
            ),
            (
                ("name").to_string(),
                serde_json::to_value(
                    &(__xlate_slice_str(
                        &name.as_str().unwrap().to_string(),
                        None,
                        Some(24 as i64),
                        None,
                    )),
                )
                .unwrap(),
            ),
            (
                ("text").to_string(),
                serde_json::to_value(
                    &(__xlate_slice_str(
                        &text.as_str().unwrap().to_string(),
                        None,
                        Some(max_len as i64),
                        None,
                    )),
                )
                .unwrap(),
            ),
            (
                ("at").to_string(),
                serde_json::to_value(&(at as f64)).unwrap(),
            ),
            (("kind").to_string(), serde_json::to_value(&(kind)).unwrap()),
            (
                ("status").to_string(),
                ({
                    let __v = (status).clone();
                    if __truthy(&(__v)) {
                        (__v).clone()
                    } else {
                        serde_json::Value::String(("pending").to_string())
                    }
                })
                .clone(),
            ),
            (
                ("claim").to_string(),
                serde_json::to_value(
                    &(if (claim.is_object()) {
                        (claim).clone()
                    } else {
                        {
                            let _ = (());
                            serde_json::Value::Null
                        }
                    }),
                )
                .unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    ))
}

pub fn claim_is_fresh(claim: &Value, now_seconds: f64) -> bool {
    if !(claim.is_object()) {
        return false;
    }
    let mut at = __get(&claim, "at");
    if !((at.is_boolean() || at.is_i64() || at.is_u64()) || at.is_f64()) || at <= 0 {
        return false;
    }
    now_seconds * 1000.0 - (at as f64) < CLAIM_STALE_SECONDS * 1000.0
}

pub fn is_stale_sending_claim(raw: &Value, now_seconds: f64) -> bool {
    let mut entry = parse_outbox_entry(raw);
    if entry.is_none() || __get(&entry.clone().unwrap(), "status").as_str() != Some("sending") {
        return false;
    }
    !(claim_is_fresh(__get(&entry.clone().unwrap(), "claim"), now_seconds))
}

pub fn select_pending(
    records: &Value,
    now_seconds: f64,
    limit: i64,
) -> Vec<(String, Option<Value>)> {
    let mut chosen: Vec<(String, Option<Value>)> = Vec::<(String, Option<Value>)>::new();
    for (key, raw) in records.as_object().unwrap().iter() {
        let mut entry = parse_outbox_entry(raw);
        if entry.is_none() {
            chosen.push({
                let __t = ((key.to_string(), ()));
                (__t.0, {
                    let _ = (__t.1);
                    None
                })
            });
            continue;
        }
        if __get(&entry.clone().unwrap(), "status").as_str() == Some("sending") {
            if claim_is_fresh(__get(&entry.clone().unwrap(), "claim"), now_seconds) {
                continue;
            }
            chosen.push({
                let __t = ((key.to_string(), ()));
                (__t.0, {
                    let _ = (__t.1);
                    None
                })
            });
            continue;
        }
        if now_seconds
            - __truediv(
                ((entry.clone().unwrap())
                    .get("at")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "at")))
                    .clone() as f64),
                1000.0,
            )
            > __data_ENTRY_MAX_AGE_SECONDS()
        {
            chosen.push({
                let __t = ((key.to_string(), ()));
                (__t.0, {
                    let _ = (__t.1);
                    None
                })
            });
            continue;
        }
        chosen.push({
            let __t = ((key.to_string(), entry.clone().unwrap()));
            (__t.0, Some(__t.1))
        });
    }
    chosen.sort_by_cached_key(|kv| {
        if ((*kv).1).as_ref().is_some_and(|__x| __truthy(__x)) {
            (*kv).1["at"]
        } else {
            serde_json::to_value(&(0.0)).unwrap()
        }
    });
    __xlate_slice_vec(&chosen, None, Some(limit as i64), None)
        .iter()
        .filter_map(|__comp_item| {
            let (k, v) = __comp_item.clone();
            Some((k, v))
        })
        .collect::<Vec<_>>()
}

// UNIMPLEMENTED: class WorldBoxChatWorker: field `_channel_sender` has no usable type annotation (from the __init__ parameter) (core/general/circulation/worldbox_chat.py:138:0)

fn main() {}
