//! AGO WORLD BOX の Discord 連携（ディレクトリ公開＋受信リレー）ワーカー。
//!
//! ディレクトリ公開:
//!   国が存在する各ギルドについて、Bot が閲覧・送信できるテキストチャンネル
//!   一覧と、そのギルドのグローバルチャット連携チャンネルを bot_kv
//!   ``worldbox_discord_directory``（キー = ギルド ID）へ書く。Web はこの
//!   一覧から連携先を名前で選ばせる（チャンネル ID の手入力は廃止した）。
//!
//! 受信リレー（Discord → ゲーム内）:
//!   連携チャンネルへの通常ユーザー投稿をユニオン掲示（bot_kv
//!   ``worldbox_union_board``、キー ``union:<ギルドID>``）へ source
//!   "discord" で追加する。対象は「そのギルドの連携チャンネルへの直接
//!   投稿」のみ。グローバルチャット流用時も、他サーバーから横断リレー
//!   された分は webhook 投稿なので対象にならない。
//!   ループ防止: Bot 自身・webhook の投稿は拾わない。Bot が送信リレーで
//!   投稿した文面（``**名前**（WORLD BOX ユニオン）: 本文``）も拾わない。
//!
//! 書き込み・読み取りの失敗は警告ログのみでループを止めない。

use std::collections::HashMap;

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

// import asyncio (mapped)

// import json (mapped)

// import logging (mapped)

// import re (mapped)

// import time (mapped)

// typing import (Any, Callable) (erased)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.general.circulation.worldbox_discord"))
}

pub const DIRECTORY_NAMESPACE: &str = "worldbox_discord_directory";

pub const NATIONS_NAMESPACE: &str = "worldbox_nations";

pub const UNION_SETTINGS_NAMESPACE: &str = "worldbox_union_settings";

pub const UNION_BOARD_NAMESPACE: &str = "worldbox_union_board";

pub const DIRECTORY_INTERVAL_SECONDS: f64 = 300.0;

pub const MAX_CHANNELS: i64 = 100;

pub const BOARD_LIMIT: i64 = 50;

pub fn __data_BOARD_TTL_MS() -> &'static i64 {
    static DATA: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    DATA.get_or_init(|| 24 * 60 * 60 * 1000)
}

pub const TEXT_MAX: i64 = 120;

pub const NAME_MAX: i64 = 24;

pub const LINK_CACHE_SECONDS: f64 = 60.0;

pub fn __data__CHANNEL_ID_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"^\\d{17,20}$"))
}

pub fn __data__RELAY_FORMAT_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        __XlatePattern::new(&format!(
            "(?s){}",
            "^\\*\\*.+\\*\\*（WORLD BOX ユニオン）: "
        ))
    })
}

pub fn __data__MENTION_PATTERNS() -> &'static Vec<__XlatePattern> {
    static DATA: std::sync::OnceLock<Vec<__XlatePattern>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        vec![
            __XlatePattern::new(&"<@!?\\d+>"),
            __XlatePattern::new(&"<@&\\d+>"),
            __XlatePattern::new(&"<#\\d+>"),
        ]
    })
}

pub fn __data__CONTROL_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"[\\x00-\\x1f\\x7f]"))
}

pub fn _now_ms() -> i64 {
    (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
        * 1000.0 as i64)
}

pub fn _as_obj(raw: &Value) -> Value {
    if (raw.is_string()) {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<Value> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Value> {
                    return Some(
                        serde_json::from_str::<serde_json::Value>(
                            &raw.as_str().unwrap().to_string(),
                        )
                        .unwrap(),
                    );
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
                                || -> Option<Value> {
                                    return Some({
                                        let _ = (());
                                        serde_json::Value::Null
                                    });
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
    (raw).clone()
}

pub fn build_directory_entry(
    channels: Vec<Value>,
    global_channel_ids: HashSet<String>,
    now_ms: i64,
) -> Value {
    let mut result: Vec<HashMap<String, String>> = Vec::<HashMap<String, String>>::new();
    let mut seen: HashSet<String> = {
        let __src: HashSet<Value> = (std::collections::HashSet::new());
        __src
            .into_iter()
            .map(|__x| __str_of(&(__x)))
            .collect::<HashSet<String>>()
    };
    let mut global_id: Option<String> = { None };
    for ch in channels {
        let mut cid = __get(&ch, "id");
        let mut name = __get(&ch, "name");
        if !(cid.is_string())
            || !((__data__CHANNEL_ID_RE().match_(&cid.as_str().unwrap().to_string()))
                .as_ref()
                .is_some_and(|__x| true))
            || seen.contains(&cid.as_str().unwrap().to_string())
        {
            continue;
        }
        {
            seen.insert(cid.as_str().unwrap().to_string());
        };
        result.push(serde_json::Value::Object(
            vec![
                (
                    ("id").to_string(),
                    serde_json::to_value(&(cid.as_str().unwrap().to_string())).unwrap(),
                ),
                (
                    ("name").to_string(),
                    (if __truthy(
                        &({
                            let __v = (name.is_string()).clone();
                            if __v {
                                (name.as_str().unwrap().to_string()).clone()
                            } else {
                                serde_json::to_value(&(__v)).unwrap()
                            }
                        }),
                    ) {
                        serde_json::to_value(
                            &(__xlate_slice_str(
                                &name.as_str().unwrap().to_string(),
                                None,
                                Some(100 as i64),
                                None,
                            )),
                        )
                        .unwrap()
                    } else {
                        serde_json::to_value(&(cid.as_str().unwrap().to_string())).unwrap()
                    })
                    .clone(),
                ),
            ]
            .into_iter()
            .collect(),
        ));
        if global_id.is_none() && global_channel_ids.contains(&cid.as_str().unwrap().to_string()) {
            global_id = Some(cid.as_str().unwrap().to_string());
        }
        if ((result).len() as i64) >= MAX_CHANNELS {
            break;
        }
    }
    serde_json::Value::Object(
        vec![
            (
                ("channels").to_string(),
                serde_json::to_value(&(result)).unwrap(),
            ),
            (
                ("globalChatChannelId").to_string(),
                serde_json::to_value(&(global_id)).unwrap(),
            ),
            (
                ("updatedAt").to_string(),
                serde_json::to_value(&(now_ms)).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

pub fn parse_nation_guild_ids(raw: &Value) -> HashSet<String> {
    let mut data = _as_obj(raw);
    if !(data.is_object()) {
        return {
            let __src: HashSet<Value> = (std::collections::HashSet::new());
            __src
                .into_iter()
                .map(|__x| __str_of(&(__x)))
                .collect::<HashSet<String>>()
        };
    }
    let mut inner = __get(&data, "nations");
    if !(inner.is_object()) {
        return {
            let __src: HashSet<Value> = (std::collections::HashSet::new());
            __src
                .into_iter()
                .map(|__x| __str_of(&(__x)))
                .collect::<HashSet<String>>()
        };
    }
    {
        let __src: HashSet<Value> = ({
            let __v = (inner);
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
        .filter(|k| (k.is_string()) && k.isdigit())
        .map(|k| k)
        .collect::<std::collections::HashSet<_>>());
        __src
            .into_iter()
            .map(|__x| __str_of(&(__x)))
            .collect::<HashSet<String>>()
    }
}

pub fn parse_union_link(raw: &Value) -> (String, Option<String>) {
    let mut data = _as_obj(raw);
    if !(data.is_object()) {
        return ("none".to_string(), { None });
    }
    let mut mode = __get(&data, "mode");
    if mode.as_str() == Some("global") {
        return ("global".to_string(), { None });
    }
    if mode.as_str() == Some("channel") {
        let mut cid = __get(&data, "channelId");
        if {
            let __v = (cid.is_string()).clone();
            if __v {
                __data__CHANNEL_ID_RE().match_(&cid.as_str().unwrap().to_string())
            } else {
                __v
            }
        } {
            return (
                "channel".to_string(),
                Some(cid.as_str().unwrap().to_string()),
            );
        }
        return ("none".to_string(), { None });
    }
    if mode.as_str() == Some("none") {
        return ("none".to_string(), { None });
    }
    let mut legacy = __get(&data, "chatChannelId");
    if {
        let __v = (legacy.is_string()).clone();
        if __v {
            __data__CHANNEL_ID_RE().match_(&legacy.as_str().unwrap().to_string())
        } else {
            __v
        }
    } {
        return (
            "channel".to_string(),
            Some(legacy.as_str().unwrap().to_string()),
        );
    }
    ("none".to_string(), { None })
}

pub fn parse_directory_entry(raw: &Value) -> Option<Value> {
    let mut data = _as_obj(raw);
    if !(data.is_object())
        || !({
            let __v = &(__get(&data, "channels"));
            (__v.is_array())
        })
    {
        return { None };
    }
    Some(data)
}

pub fn resolve_receive_channel_id(
    link: (String, Option<String>),
    directory: Option<Value>,
) -> Option<String> {
    let (mut mode, mut channel_id) = link;
    if mode.as_str() == "channel" {
        return channel_id;
    }
    if mode.as_str() == "global" {
        if directory.is_none() {
            return { None };
        }
        let mut gid = __get(&directory.clone().unwrap(), "globalChatChannelId");
        return (if {
            let __v = (gid.is_string()).clone();
            if __v {
                __data__CHANNEL_ID_RE().match_(&gid.as_str().unwrap().to_string())
            } else {
                __v
            }
        } {
            Some(gid.as_str().unwrap().to_string())
        } else {
            {
                let _ = (());
                None
            }
        })
        .map(|__x| __str_of(&(__x)));
    }
    {
        None
    }
}

pub fn is_relay_text(text: String) -> bool {
    (__data__RELAY_FORMAT_RE().match_(&{
        let __v = (text).clone();
        if !(__v).is_empty() {
            __v
        } else {
            "".to_string()
        }
    }))
    .as_ref()
    .is_some_and(|__x| true)
}

pub fn sanitize_relay_text(text: String) -> String {
    if !({
        let _ = &text;
        true
    }) {
        return "".to_string();
    }
    let mut cleaned = text;
    for pattern in __data__MENTION_PATTERNS() {
        cleaned = pattern.sub(&"", &cleaned);
    }
    cleaned = cleaned
        .replace(&"@everyone", &"everyone")
        .replace(&"@here", &"here");
    cleaned = __data__CONTROL_RE().sub(&" ", &cleaned);
    cleaned = __XlatePattern::new(&"\\s+")
        .sub(&" ", &cleaned)
        .trim()
        .to_string();
    __xlate_slice_str(&cleaned, None, Some(TEXT_MAX as i64), None)
}

pub fn parse_board(raw: &Value) -> Vec<Value> {
    let mut data = _as_obj(raw);
    if !(data.is_array()) {
        return Vec::<serde_json::Value>::new();
    }
    let mut board: Vec<Value> = Vec::<serde_json::Value>::new();
    for entry in data.as_array().unwrap().clone() {
        if !(entry.is_object()) {
            continue;
        }
        if __get(&entry, "channel").as_str() != Some("union") {
            continue;
        }
        if !({
            let __v = &(__get(&entry, "id"));
            (__v.is_string())
        }) || !(__truthy(&(__get(&entry, "id"))))
        {
            continue;
        }
        if !({
            let __v = &(__get(&entry, "text"));
            (__v.is_string())
        }) || !(__truthy(&(__get(&entry, "text"))))
        {
            continue;
        }
        let mut at = __get(&entry, "at");
        if !((at.is_boolean() || at.is_i64() || at.is_u64()) || at.is_f64()) || at <= 0 {
            continue;
        }
        board.push(entry.clone());
    }
    board
}

pub fn build_board_entry(
    message_id: String,
    guild_id: String,
    name: String,
    text: String,
    at_ms: i64,
) -> Value {
    serde_json::Value::Object(
        vec![
            (
                ("id").to_string(),
                serde_json::to_value(&(format!("discord:{}", message_id))).unwrap(),
            ),
            (
                ("channel").to_string(),
                serde_json::to_value(&("union")).unwrap(),
            ),
            (
                ("name").to_string(),
                serde_json::to_value(
                    &(__xlate_slice_str(
                        &{
                            let __v = (name).clone();
                            if !(__v).is_empty() {
                                __v
                            } else {
                                "プレイヤー".to_string()
                            }
                        },
                        None,
                        Some(NAME_MAX as i64),
                        None,
                    )),
                )
                .unwrap(),
            ),
            (("text").to_string(), serde_json::to_value(&(text)).unwrap()),
            (("at").to_string(), serde_json::to_value(&(at_ms)).unwrap()),
            (("x").to_string(), serde_json::to_value(&(0)).unwrap()),
            (("y").to_string(), serde_json::to_value(&(0)).unwrap()),
            (
                ("space").to_string(),
                serde_json::to_value(&("world")).unwrap(),
            ),
            (
                ("guildId").to_string(),
                serde_json::to_value(&(guild_id)).unwrap(),
            ),
            (
                ("source").to_string(),
                serde_json::to_value(&("discord")).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

pub fn append_board_entry(board: Vec<Value>, entry: &Value, now_ms: i64) -> Vec<Value> {
    let mut merged = board
        .iter()
        .filter(|e| {
            __get(&(**e), "id")
                != (entry)
                    .get("id")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                    .clone()
        })
        .map(|e| (*e).clone())
        .collect::<Vec<_>>();
    merged.push((entry.clone()).clone());
    let mut fresh = merged
        .iter()
        .filter(|e| {
            (now_ms as f64) - (__get_or(&(**e), "at", serde_json::to_value(&(0)).unwrap()) as f64)
                <= (__data_BOARD_TTL_MS() as f64)
        })
        .map(|e| (*e).clone())
        .collect::<Vec<_>>();
    fresh.sort_by_cached_key(|e| {
        std::cmp::Reverse((__get_or(&(*e), "at", serde_json::to_value(&(0)).unwrap()) as f64))
    });
    __xlate_slice_vec(&fresh, None, Some(BOARD_LIMIT as i64), None)
}

// UNIMPLEMENTED: class WorldBoxDiscordWorker: field `_guild_channels_provider` has no usable type annotation (from the __init__ parameter) (core/general/circulation/worldbox_discord.py:216:0)

fn main() {}
