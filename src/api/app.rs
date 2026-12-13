//! Private, allowlisted HTTP API for the local PostgreSQL instance.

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

// from __future__ import annotations (compile-time only)

// import hmac (mapped)

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// import time (mapped)

// UNIMPLEMENTED: import `contextlib` has no Rust mapping (api/app.py:9:0)

// typing import (Any, Literal) (erased)

// UNIMPLEMENTED: import `fastapi` has no Rust mapping (api/app.py:12:0)

// UNIMPLEMENTED: import `pydantic` has no Rust mapping (api/app.py:13:0)

// UNIMPLEMENTED: import `psycopg` has no Rust mapping (api/app.py:14:0)

// UNIMPLEMENTED: import `psycopg` has no Rust mapping (api/app.py:15:0)

// UNIMPLEMENTED: import `psycopg.rows` has no Rust mapping (api/app.py:16:0)

// UNIMPLEMENTED: import `psycopg.types.json` has no Rust mapping (api/app.py:17:0)

// UNIMPLEMENTED: import `psycopg_pool` has no Rust mapping (api/app.py:18:0)

pub fn __data_log() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("api.app"))
}

pub fn __data_TABLES() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "bot_kv".to_string(),
            "users".to_string(),
            "transaction_history".to_string(),
            "bump_rta_settings".to_string(),
            "bump_rta_records".to_string(),
            "bump_rta_worst_records".to_string(),
            "bump_rta_events".to_string(),
            "bump_rta_pending".to_string(),
            "bump_rta_reminders".to_string(),
            "jinrou_ratings".to_string(),
            "fujo_users".to_string(),
            "fujo_activities".to_string(),
            "playlists".to_string(),
            "user_music_playlists".to_string(),
            "party_game_ranking".to_string(),
            "party_game_monthly_ranking".to_string(),
            "luna_ai_memories".to_string(),
            "luna_ai_turns".to_string(),
            "lll_profiles".to_string(),
            "lll_battles".to_string(),
            "economy_pool_state".to_string(),
        ])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
    })
}

pub fn __data_RPC_ARGUMENTS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::Value::Object(
            vec![
                (
                    ("transfer_coins").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from([
                            "p_sender_id".to_string(),
                            "p_receiver_id".to_string(),
                            "p_amount".to_string(),
                            "p_new_user_balance".to_string(),
                        ])
                        .iter()
                        .cloned()
                        .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("record_bump_rta_best").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from([
                            "p_guild_id".to_string(),
                            "p_user_id".to_string(),
                            "p_event_type".to_string(),
                            "p_elapsed_ms".to_string(),
                            "p_completed_at".to_string(),
                        ])
                        .iter()
                        .cloned()
                        .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("record_bump_rta_worst").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from([
                            "p_guild_id".to_string(),
                            "p_user_id".to_string(),
                            "p_event_type".to_string(),
                            "p_elapsed_ms".to_string(),
                            "p_completed_at".to_string(),
                        ])
                        .iter()
                        .cloned()
                        .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("get_bump_rta_global_ranking").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from([
                            "p_event_type".to_string(),
                            "p_limit".to_string(),
                        ])
                        .iter()
                        .cloned()
                        .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("get_bump_rta_global_slowest_ranking").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from([
                            "p_event_type".to_string(),
                            "p_limit".to_string(),
                        ])
                        .iter()
                        .cloned()
                        .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("get_bump_rta_global_combined_ranking").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from(["p_limit".to_string()])
                            .iter()
                            .cloned()
                            .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("get_bump_rta_global_combined_slowest_ranking").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from(["p_limit".to_string()])
                            .iter()
                            .cloned()
                            .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("get_bump_rta_record_ranks").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from([
                            "p_guild_id".to_string(),
                            "p_event_type".to_string(),
                            "p_elapsed_ms".to_string(),
                        ])
                        .iter()
                        .cloned()
                        .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("party_game_record_win").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from([
                            "p_guild_id".to_string(),
                            "p_user_id".to_string(),
                            "p_game".to_string(),
                        ])
                        .iter()
                        .cloned()
                        .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("economy_pool_seed").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from([
                            "p_pool".to_string(),
                            "p_treasury".to_string(),
                            "p_total_recycled".to_string(),
                            "p_total_paid".to_string(),
                            "p_total_released".to_string(),
                            "p_total_boosted".to_string(),
                            "p_lottery_boost_pending".to_string(),
                            "p_total_house_paid".to_string(),
                            "p_last_release_date".to_string(),
                        ])
                        .iter()
                        .cloned()
                        .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("economy_pool_pay_house").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from(["p_amount".to_string()])
                            .iter()
                            .cloned()
                            .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("economy_pool_refund_house").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from([
                            "p_pool_part".to_string(),
                            "p_treasury_part".to_string(),
                        ])
                        .iter()
                        .cloned()
                        .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("economy_pool_add_loss").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from(["p_amount".to_string()])
                            .iter()
                            .cloned()
                            .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("economy_pool_pay").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from(["p_amount".to_string()])
                            .iter()
                            .cloned()
                            .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("economy_pool_refund").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from(["p_amount".to_string()])
                            .iter()
                            .cloned()
                            .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    })
}

pub fn __data_RPC_SCALAR_RESULTS() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "transfer_coins".to_string(),
            "party_game_record_win".to_string(),
            "economy_pool_refund_house".to_string(),
            "economy_pool_pay".to_string(),
            "economy_pool_refund".to_string(),
        ])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
    })
}

pub fn __data_FILTER_OPERATORS() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "eq".to_string(),
            "neq".to_string(),
            "gt".to_string(),
            "gte".to_string(),
            "lt".to_string(),
            "lte".to_string(),
            "like".to_string(),
            "ilike".to_string(),
            "contains".to_string(),
            "is".to_string(),
            "in".to_string(),
        ])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
    })
}

pub const MAX_LIMIT: i64 = 10000;

pub const DEFAULT_LIMIT: i64 = 1000;

// UNIMPLEMENTED: class Filter: inheritance from BaseModel is not supported in v1 (api/app.py:67:0)

// UNIMPLEMENTED: class Ordering: inheritance from BaseModel is not supported in v1 (api/app.py:74:0)

// UNIMPLEMENTED: class QueryRequest: inheritance from BaseModel is not supported in v1 (api/app.py:80:0)

// UNIMPLEMENTED: class RPCRequest: inheritance from BaseModel is not supported in v1 (api/app.py:93:0)

pub fn _unauthorized(authorization: Option<String>) {
    let mut expected = {
        let __d = "".to_string();
        std::env::var(&"BOT_API_KEY").unwrap_or(__d)
    };
    let mut provided = {
        let __v = (authorization).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            __v.unwrap()
        } else {
            "".to_string()
        }
    };
    if !(!(expected).is_empty())
        || !(provided.starts_with(&"Bearer "))
        || !(__xlate_slice_str(&provided, Some(7 as i64), None, None) == expected)
    {
        __xlate_raise("HTTPException", String::new());
    }
}

pub const _SCHEMA_TTL_SECONDS: f64 = 120.0;

pub fn __global__columns_cache(
) -> &'static std::sync::Mutex<HashMap<String, (f64, HashMap<String, String>)>> {
    static DATA: std::sync::OnceLock<
        std::sync::Mutex<HashMap<String, (f64, HashMap<String, String>)>>,
    > = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

pub fn __global__primary_key_cache(
) -> &'static std::sync::Mutex<HashMap<String, (f64, Vec<String>)>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<HashMap<String, (f64, Vec<String>)>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

pub fn _columns(conn: Connection, table: String) -> HashMap<String, String> {
    if !__data_TABLES().contains(&table) {
        __xlate_raise("HTTPException", String::new());
    }
    let mut cached = __global__columns_cache()
        .lock()
        .unwrap()
        .clone()
        .get(&table)
        .cloned();
    if cached.is_some() && (cached.clone().unwrap()).0 > __xlate_monotonic() {
        return (cached.clone().unwrap()).1;
    }
    // UNIMPLEMENTED: `with` context manager is unsupported (api/app.py:121:4)
    if !(found) {
        __xlate_raise("HTTPException", String::new());
    }
    {
        let __k = table;
        let __v = (__xlate_monotonic() + _SCHEMA_TTL_SECONDS, found);
        __global__columns_cache().lock().unwrap().insert(__k, __v);
    }
    found
}

pub fn _primary_key(conn: Connection, table: String) -> Vec<String> {
    let mut cached = __global__primary_key_cache()
        .lock()
        .unwrap()
        .clone()
        .get(&table)
        .cloned();
    if cached.is_some() && (cached.clone().unwrap()).0 > __xlate_monotonic() {
        return (cached.clone().unwrap()).1;
    }
    // UNIMPLEMENTED: `with` context manager is unsupported (api/app.py:138:4)
    {
        let __k = table;
        let __v = (__xlate_monotonic() + _SCHEMA_TTL_SECONDS, found);
        __global__primary_key_cache()
            .lock()
            .unwrap()
            .insert(__k, __v);
    }
    found
}

pub fn _identifier(name: String, columns: HashMap<String, String>) -> Identifier {
    if !columns.contains_key(&name) {
        __xlate_raise("HTTPException", String::new());
    }
    sql.Identifier(name)
}

pub fn _adapt(value: &Value, column: String, types: HashMap<String, String>) -> Value {
    if todo!("UNIMPLEMENTED: `types.get()` has no Rust equivalent") == "jsonb" {
        return Jsonb(value);
    }
    if todo!("UNIMPLEMENTED: `types.get()` has no Rust equivalent") == "json" {
        return Json(value);
    }
    (value).clone()
}

pub fn _where(request: QueryRequest, types: HashMap<String, String>) -> (Composable, Vec<Value>) {
    let mut clauses: Vec<Composable> = Vec::<Composable>::new();
    let mut params: Vec<Value> = Vec::<serde_json::Value>::new();
    let mut operators = serde_json::Value::Object(
        vec![
            (("eq").to_string(), serde_json::to_value(&("=")).unwrap()),
            (("neq").to_string(), serde_json::to_value(&("<>")).unwrap()),
            (("gt").to_string(), serde_json::to_value(&(">")).unwrap()),
            (("gte").to_string(), serde_json::to_value(&(">=")).unwrap()),
            (("lt").to_string(), serde_json::to_value(&("<")).unwrap()),
            (("lte").to_string(), serde_json::to_value(&("<=")).unwrap()),
            (
                ("like").to_string(),
                serde_json::to_value(&("LIKE")).unwrap(),
            ),
            (
                ("ilike").to_string(),
                serde_json::to_value(&("ILIKE")).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    );
    for item in QueryRequest::__classvar_filters() {
        if !__data_FILTER_OPERATORS().contains(&item.op) {
            __xlate_raise("HTTPException", String::new());
        }
        let mut col = _identifier(item.column, types);
        if item.op.as_str() == "is" {
            let mut value = Filter::__classvar_value();
            let mut normalized = if (value.is_string()) {
                serde_json::to_value(&(value.as_str().unwrap().to_string().to_lowercase())).unwrap()
            } else {
                value
            };
            if ((), "null".to_string()).contains(&normalized) {
                clauses.push(sql.SQL("{} IS NULL").format(col));
            } else if (true, "true".to_string()).contains(&normalized) {
                clauses.push(sql.SQL("{} IS TRUE").format(col));
            } else if (false, "false".to_string()).contains(&normalized) {
                clauses.push(sql.SQL("{} IS FALSE").format(col));
            } else {
                __xlate_raise("HTTPException", String::new());
            }
        } else if std::collections::HashSet::from(["eq".to_string(), "neq".to_string()])
            .contains(&item.op)
            && Filter::__classvar_value().is_none()
        {
            clauses.push(sql.SQL("{} IS {}NULL").format(
                col,
                if item.op.as_str() == "neq" {
                    sql.SQL("NOT ")
                } else {
                    sql.SQL("")
                },
            ));
        } else if item.op.as_str() == "in" {
            if !({
                let __v = &(Filter::__classvar_value());
                (__v.is_array())
            }) {
                __xlate_raise("HTTPException", String::new());
            }
            if !(__truthy(&(Filter::__classvar_value()))) {
                clauses.push(sql.SQL("FALSE"));
            } else {
                let mut placeholders = sql.SQL(", ").join(
                    {
                        let __v = (Filter::__classvar_value());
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
                    .map(|_| sql.Placeholder()),
                );
                clauses.push(sql.SQL("{} IN ({})").format(col, placeholders));
                params.extend(
                    {
                        let __v = (Filter::__classvar_value());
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
                    .map(|value| _adapt(&(value), item.column, types)),
                );
            }
        } else if item.op.as_str() == "contains" {
            clauses.push(sql.SQL("{} @> %s").format(col));
            params.push(_adapt(&(Filter::__classvar_value()), item.column, types));
        } else {
            clauses.push(
                sql.SQL("{} {} %s").format(
                    col,
                    sql.SQL(
                        (operators)
                            .get(item.op.as_str())
                            .unwrap_or_else(|| {
                                __xlate_raise("KeyError", format!("'{}'", item.op.as_str()))
                            })
                            .clone(),
                    ),
                ),
            );
            params.push(_adapt(&(Filter::__classvar_value()), item.column, types));
        }
    }
    if !(!(clauses).is_empty()) {
        return (sql.SQL(""), params);
    }
    (sql.SQL(" WHERE ") + sql.SQL(" AND ").join(clauses), params)
}

pub fn _selected_columns(value: String, types: HashMap<String, String>) -> Composable {
    if value.as_str() == "*" || value == vec!["*".to_string()] {
        return sql.SQL("*");
    }
    let mut names = if ({
        let _ = &value;
        true
    }) {
        serde_json::to_value(
            &(value
                .split(&",")
                .map(|__s| __s.to_string())
                .collect::<Vec<String>>()),
        )
        .unwrap()
    } else {
        serde_json::to_value(&(value)).unwrap()
    };
    names = {
        let __v = (names);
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
    .map(|name| name.strip())
    .collect::<Vec<_>>();
    if !(names) || names.into_iter().any(|name| !(*name)) {
        __xlate_raise("HTTPException", String::new());
    }
    sql.SQL(", ")
        .join(names.into_iter().map(|name| _identifier(name, types)))
}

pub fn _execute_query(conn: Connection, request: QueryRequest) -> Vec<Value> {
    let mut types = _columns(conn, request.table);
    let mut table = sql.Identifier("public", request.table);
    let (mut r#where, mut params) = _where(request, types);
    let mut action = QueryRequest::__classvar_action();
    // UNIMPLEMENTED: `with` context manager is unsupported (api/app.py:226:4)
}

pub fn _execute_rpc(conn: Connection, request: RPCRequest) -> Value {
    let mut allowed = __get(&__data_RPC_ARGUMENTS(), &request.name);
    if allowed.is_none() {
        __xlate_raise("HTTPException", String::new());
    }
    if !(__truthy(&(RPCRequest::__classvar_params())))
        || !({
            let __v = (RPCRequest::__classvar_params());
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
        .cloned()
        .collect::<std::collections::HashSet<_>>()
        .is_subset(&allowed))
    {
        __xlate_raise("HTTPException", String::new());
    }
    let mut args = RPCRequest::__classvar_params()
        .as_object()
        .unwrap()
        .iter()
        .map(|(__k, __v)| (__k.clone(), __v.clone()))
        .collect::<Vec<(String, serde_json::Value)>>()
        .iter()
        .cloned()
        .collect::<Vec<_>>();
    let mut named_args = sql
        .SQL(", ")
        .join(args.iter().cloned().filter_map(|__comp_item| {
            let (name, _) = __comp_item.clone();
            Some(sql.SQL("{} => %s").format(sql.Identifier(name)))
        }));
    let mut statement = sql.SQL("SELECT * FROM {}.{}({})").format(
        sql.Identifier("public"),
        sql.Identifier(request.name),
        named_args,
    );
    // UNIMPLEMENTED: `with` context manager is unsupported (api/app.py:299:4)
}

// UNIMPLEMENTED: decorator `@asynccontextmanager` is unsupported by default (api/app.py:310:0)
pub async fn lifespan(mut app: FastAPI) {
    let mut dsn = {
        let __d = "".to_string();
        std::env::var(&"DATABASE_URL").unwrap_or(__d)
    }
    .trim()
    .to_string();
    let mut api_key = {
        let __d = "".to_string();
        std::env::var(&"BOT_API_KEY").unwrap_or(__d)
    }
    .trim()
    .to_string();
    if !(!(dsn).is_empty()) || !(!(api_key).is_empty()) {
        __xlate_raise(
            "RuntimeError",
            format!("{}", "DATABASE_URL and BOT_API_KEY must be configured"),
        );
    }
    let mut pool = ConnectionPool();
    pool.open();
    app.state.pool = pool;
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<()> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                // UNIMPLEMENTED: expression Yield is not supported in v1 (api/app.py:326:8)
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
                __try_pend_2 = Some(__payload);
            }
        }
        pool.close();
        if let Some(__p) = __try_pend_2 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_1 {
            return;
        }
    }
}

pub fn _pool(request: Request) -> ConnectionPool {
    let mut pool = getattr(request.app.state, "pool", ());
    if pool.is_none() {
        __xlate_raise("HTTPException", String::new());
    }
    pool
}

pub fn _database_error(exc: Error) -> HTTPException {
    let mut state = {
        let __v = (getattr(exc, "sqlstate", ())).clone();
        if {
            let _ = (__v);
            false
        } {
            __v
        } else {
            "DATABASE_ERROR"
        }
    };
    let mut diagnostic = getattr(exc, "diag", ());
    let mut message = {
        let __v = ({
            let _ = &diagnostic;
            ()
        })
        .clone();
        if {
            let _ = (__v);
            false
        } {
            __v
        } else {
            "Database operation failed"
        }
    };
    __data_log().warning(&format!("Database request failed ({}): {}", state, message));
    HTTPException()
}

// UNIMPLEMENTED: decorator `@app.get("/healthz")` is unsupported by default (api/app.py:351:0)
pub fn healthz(request: Request) -> Value {
    let mut pool = _pool(request);
    {
        __xlate_install_exc_hook();
        let mut __try_ret_4: Option<Value> = None;
        let mut __try_pend_5: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_3 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Value> {
                // UNIMPLEMENTED: `with` context manager is unsupported (api/app.py:354:8)
                None
            }));
        match __try_res_3 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_4 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_6 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Value> {
                                let exc: String = __exc.msg.clone();
                                __data_log().warning(&format!("health check failed: {}", exc));
                                __xlate_raise("HTTPException", String::new());
                                None
                            },
                        ));
                        match __h_res_6 {
                            Ok(__hr) => {
                                __try_ret_4 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_5 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_5 = Some(__payload);
                    }
                } else {
                    __try_pend_5 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_5 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_4 {
            return __v;
        }
    }
    serde_json::Value::Object(
        vec![(
            ("status").to_string(),
            serde_json::to_value(&("ok")).unwrap(),
        )]
        .into_iter()
        .collect(),
    )
}

// UNIMPLEMENTED: decorator `@app.post("/v1/query")` is unsupported by default (api/app.py:363:0)
pub fn query(request: Request, body: QueryRequest, authorization: Option<String>) -> Value {
    _unauthorized(authorization);
    let mut pool = _pool(request);
    // UNIMPLEMENTED: except handler for unmodeled exception `HTTPException` is unsupported (inheritance hierarchy cannot be verified statically) (api/app.py:366:4)
    unreachable!();
}

// UNIMPLEMENTED: decorator `@app.post("/v1/rpc")` is unsupported by default (api/app.py:379:0)
pub fn rpc(request: Request, body: RPCRequest, authorization: Option<String>) -> Value {
    _unauthorized(authorization);
    let mut pool = _pool(request);
    // UNIMPLEMENTED: except handler for unmodeled exception `HTTPException` is unsupported (inheritance hierarchy cannot be verified statically) (api/app.py:382:4)
    unreachable!();
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut app = FastAPI();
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
