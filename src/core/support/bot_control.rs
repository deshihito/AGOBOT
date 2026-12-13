//! BOT fixer ②: 他ボット発言制限（/support「モデレーション」>「BOT fixer」）。
//!
//! ギルド管理者が、サーバー内の他のボットの発言を制限するための判定と執行。
//! 設定は GuildSettings の ``bot_control`` セクションに、対象ボットの
//! ユーザーID（文字列）-> {"allowed_channel_ids": [...], "rate": {...} | None}
//! の形で保存する。
//!
//! 執行は on_message リスナーから ``enforce_message`` を呼ぶ:
//! - 許可チャンネル外の発言を削除する
//! - レート設定がある場合、期間内の上限超過分の発言を削除する
//!
//! 安全策:
//! - AGO BOT 自身は絶対に対象にしない
//! - 任意の Webhook 経由の投稿は対象外（自動翻訳の再投稿などを壊さない）。
//!   ただし対象ボット自身のアプリ応答（スラッシュコマンド応答など、
//!   application_id がそのボットのユーザーID と一致するもの）は、その
//!   ボットの発言として執行対象に含める（下記 enforce_message の判定参照）
//! - DM は対象外。内容ベースの判定はしない（著者・チャンネル・件数だけ）ので
//!   Message Content Intent には依存しない
//! - 許可チャンネルが1件も無いエントリは成立しない（全チャンネルで消える事故防止）
//! - 権限不足や削除失敗はログのみで、他の処理を止めない
//!
//! レートのカウンタはメモリ内（再起動でリセットされる）。

use std::collections::HashMap;

use std::collections::HashSet;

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
fn __xlate_parse_int(s: &str) -> i64 {
    match s.trim().parse::<i64>() {
        Ok(v) => v,
        Err(_) => __xlate_raise("ValueError", format!("invalid literal for int(): '{}'", s)),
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

// typing import (Any, Optional) (erased)

pub use crate::core::support::command_control::RateCounter;
pub use crate::core::support::command_control::RATE_MAX_COUNT;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.bot_control"))
}

pub const BOT_CONTROL_SECTION: &str = "bot_control";

pub fn __data__counter() -> &'static RateCounter {
    static DATA: std::sync::OnceLock<RateCounter> = std::sync::OnceLock::new();
    DATA.get_or_init(|| todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature"))
}

pub fn _clean_rate(rule: &Value) -> Option<HashMap<String, i64>> {
    if !(rule.is_object()) {
        return { None };
    }
    let mut count: i64 = 0i64;
    let mut window: i64 = 0i64;
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<Option<HashMap<String, i64>>> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            || -> Option<Option<HashMap<String, i64>>> {
                count = (__get(&rule, "count") as i64);
                window = (__get(&rule, "window_seconds") as i64);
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
                    if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                        let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Option<HashMap<String, i64>>> {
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
    if {
        let __cmp_4 = count;
        (1 <= __cmp_4) && (__cmp_4 <= RATE_MAX_COUNT)
    } && {
        let __cmp_5 = window;
        (1 <= __cmp_5)
            && (__cmp_5 <= crate::core::support::command_control::__data_RATE_MAX_WINDOW_SECONDS())
    } {
        return Some(HashMap::from([
            ("count".to_string(), count),
            ("window_seconds".to_string(), window),
        ]));
    }
    {
        None
    }
}

pub fn _clean_channel_ids(values: &Value) -> Vec<i64> {
    let mut cleaned: Vec<i64> = Vec::<i64>::new();
    let mut seen: HashSet<i64> = {
        let __src: HashSet<Value> = (std::collections::HashSet::new());
        __src
            .into_iter()
            .map(|__x| (__x).as_i64().unwrap())
            .collect::<HashSet<i64>>()
    };
    for value in {
        let __v = ({
            let __v = (values).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::Value::Array(vec![])
            }
        });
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
    } {
        let mut channel_id: i64 = 0i64;
        {
            __xlate_install_exc_hook();
            let mut __try_ret_8: Option<Vec<i64>> = None;
            let mut __try_pend_9: Option<Box<dyn std::any::Any + Send>> = None;
            let mut __try_jump_6: u8 = 0;
            let __try_res_7 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Vec<i64>> {
                    channel_id = (value as i64);
                    None
                }));
            match __try_res_7 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_8 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                            let __h_res_10 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<Vec<i64>> {
                                    {
                                        __try_jump_6 = 2;
                                        return None;
                                    }
                                    None
                                }),
                            );
                            match __h_res_10 {
                                Ok(__hr) => {
                                    __try_ret_8 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_9 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_9 = Some(__payload);
                        }
                    } else {
                        __try_pend_9 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_9 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_8 {
                return __v;
            }
            if __try_jump_6 == 1 {
                break;
            } else if __try_jump_6 == 2 {
                continue;
            }
        }
        if channel_id > 0 && !seen.contains(&channel_id) {
            {
                seen.insert(channel_id);
            };
            cleaned.push(channel_id);
        }
    }
    cleaned
}

pub fn normalize_settings(raw: &Value) -> Value {
    if !(raw.is_object()) {
        return serde_json::Value::Object(vec![].into_iter().collect());
    }
    let mut cleaned: Value = serde_json::Value::Object(vec![].into_iter().collect());
    for (bot_id, entry) in raw.as_object().unwrap().iter() {
        let mut bot_key: String = String::new();
        {
            __xlate_install_exc_hook();
            let mut __try_ret_13: Option<Value> = None;
            let mut __try_pend_14: Option<Box<dyn std::any::Any + Send>> = None;
            let mut __try_jump_11: u8 = 0;
            let __try_res_12 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Value> {
                    bot_key = format!("{}", __xlate_parse_int(bot_id));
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
                        if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                            let __h_res_15 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<Value> {
                                    {
                                        __try_jump_11 = 2;
                                        return None;
                                    }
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
                return __v;
            }
            if __try_jump_11 == 1 {
                break;
            } else if __try_jump_11 == 2 {
                continue;
            }
        }
        if !(entry.is_object()) {
            continue;
        }
        let mut channels = _clean_channel_ids(__get(&entry, "allowed_channel_ids"));
        if !(!(channels).is_empty()) {
            continue;
        }
        cleaned[bot_key] = serde_json::to_value(
            &(serde_json::Value::Object(
                vec![
                    (
                        ("allowed_channel_ids").to_string(),
                        serde_json::to_value(&(channels)).unwrap(),
                    ),
                    (
                        ("rate").to_string(),
                        serde_json::to_value(&(_clean_rate(__get(&entry, "rate")))).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            )),
        )
        .unwrap();
    }
    cleaned
}

// UNIMPLEMENTED: function `get_settings` has unannotated parameter(s): store (core/support/bot_control.py:93:0)

pub fn plan(
    settings: &Value,
    guild_id: i64,
    bot_id: i64,
    channel_id: i64,
    mut counter: Option<crate::core::support::command_control::RateCounter>,
    now: Option<f64>,
) -> Option<String> {
    let mut entry = __get(&settings, &format!("{}", bot_id));
    if entry.is_none() {
        return { None };
    }
    if !(entry)
        .get("allowed_channel_ids")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "allowed_channel_ids")))
        .clone()
        .get(&channel_id)
        .is_some()
    {
        return Some("channel".to_string());
    }
    let mut rule = __get(&entry, "rate");
    if __truthy(&(rule)) {
        counter = Some({
            let __v = (counter).clone();
            if (__v).as_ref().is_some_and(|__x| true) {
                __v.unwrap()
            } else {
                __data__counter()
            }
        });
        let mut retry = counter.clone().unwrap().check_and_record(
            guild_id,
            bot_id,
            "bot_control".to_string(),
            ((rule)
                .get("count")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "count")))
                .clone())
            .as_i64()
            .unwrap(),
            ((rule)
                .get("window_seconds")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "window_seconds")))
                .clone())
            .as_i64()
            .unwrap(),
            now,
        );
        if retry.is_some() {
            return Some("rate".to_string());
        }
    }
    {
        None
    }
}

// UNIMPLEMENTED: function `enforce_message` has unannotated parameter(s): message, store (core/support/bot_control.py:117:0)

fn main() {}
