//! 公開ランキング（Web /ranking）用のスナップショット生成。
//!
//! Bot 内の全体ランキング（EXP総合・コイン保有・bump系RTA）と同じ
//! 集計結果から、表示名・数値・順位だけを取り出した公開用スナップ
//! ショットを作り、bot_kv の namespace ``public_ranking``（key
//! ``snapshot``）へ書き出す。Web は Bot API 経由でこれを読むだけ（F3 仕様）。
//!
//! プライバシー境界:
//! - ユーザーID・サーバーIDはスナップショットに含めない。
//! - ユーザー名は Bot 内ランキングと同じ平文の表示名
//!   （core/general/user_names.py）。
//! - 公開範囲は Bot 内の全体ランキングで既に表示されている範囲に限る。
//! - 例外はサーバー対抗ランキング（servers）: こちらはサーバー名・
//!   アイコン・活動量そのものが表示内容で、Discord 内の盤面と同じ範囲を
//!   公開する。参加は既定 ON で、サーバー管理者はサーバー分析の設定から
//!   オプトアウトできる（オプトアウトしたサーバーは載せない）。サーバー
//!   ID はここでも含めない。

use std::collections::HashMap;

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

// import datetime (mapped)

// import logging (mapped)

// typing import (Any, Iterable, Mapping, Optional) (erased)

pub use crate::core::support::storage::KVStore;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.public_ranking.snapshot"))
}

pub const NAMESPACE: &str = "public_ranking";

pub const SNAPSHOT_KEY: &str = "snapshot";

pub const TOP_N: i64 = 50;

pub const RTA_SERVICE_TYPES: (&str, &str, &str, &str, &str, &str, &str, &str, &str) = (
    "bump", "up", "vote", "takasumi", "dicoall", "dcafe", "sharkbot", "dsio", "discom",
);

pub fn _as_int(value: &Value) -> i64 {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<i64> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<i64> {
                return Some((value as i64));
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
                    if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                        let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<i64> {
                                return Some(0);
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
    unreachable!();
}

pub fn _rta_entries(rows: Vec<Value>, names: HashMap<i64, String>) -> Vec<Value> {
    let mut ordered = __xlate_slice_vec(
        &{
            let mut __v = rows.clone();
            let __kf = |r| (_as_int(r.get("elapsed_ms")), _as_int(r.get("user_id")));
            __v.sort_by(|__a, __b| {
                __kf(__a)
                    .partial_cmp(&__kf(__b))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            if false {
                __v.reverse();
            }
            __v
        },
        None,
        Some(TOP_N as i64),
        None,
    );
    ordered
        .iter()
        .map(|r| {
            serde_json::Value::Object(
                vec![
                    (
                        ("name").to_string(),
                        serde_json::to_value(
                            &(format!("{}", {
                                let __v =
                                    (names.get(&_as_int(__get(&(*r), "user_id"))).cloned()).clone();
                                if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                                    __v.unwrap()
                                } else {
                                    "".to_string()
                                }
                            })),
                        )
                        .unwrap(),
                    ),
                    (
                        ("value").to_string(),
                        serde_json::to_value(&(_as_int(__get(&(*r), "elapsed_ms")))).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            )
        })
        .collect::<Vec<_>>()
}

pub fn best_rta_rows(event_rows: Vec<Value>, slowest: bool, limit: i64) -> Vec<Value> {
    let mut picked: HashMap<i64, Value> = HashMap::new();
    for row in event_rows {
        let mut user_id = _as_int(__get(&row, "user_id"));
        if user_id == 0 || picked.contains_key(&user_id) {
            continue;
        }
        let mut completed_at = __get(&row, "completed_at");
        picked.insert(
            user_id,
            serde_json::Value::Object(
                vec![
                    (
                        ("user_id").to_string(),
                        serde_json::to_value(&(user_id)).unwrap(),
                    ),
                    (
                        ("elapsed_ms").to_string(),
                        serde_json::to_value(&(_as_int(__get(&row, "elapsed_ms")))).unwrap(),
                    ),
                    (
                        ("completed_at").to_string(),
                        serde_json::to_value(
                            &(if (completed_at.is_string()) {
                                serde_json::to_value(&(completed_at.as_str().unwrap().to_string()))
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
                ]
                .into_iter()
                .collect(),
            ),
        );
        if ((picked).len() as i64) >= limit {
            break;
        }
    }
    picked
        .values()
        .cloned()
        .collect::<Vec<_>>()
        .iter()
        .cloned()
        .collect::<Vec<_>>()
}

pub fn pool_rta_boards(
    boards: HashMap<String, Vec<Value>>,
    slowest: bool,
    limit: i64,
) -> Vec<Value> {
    let mut pooled: Vec<Value> = Vec::<serde_json::Value>::new();
    for (service, rows) in boards.iter() {
        for row in rows {
            let mut user_id = _as_int(__get(&row, "user_id"));
            if user_id == 0 {
                continue;
            }
            let mut completed_at = __get(&row, "completed_at");
            pooled.push(serde_json::Value::Object(
                vec![
                    (
                        ("user_id").to_string(),
                        serde_json::to_value(&(user_id)).unwrap(),
                    ),
                    (
                        ("elapsed_ms").to_string(),
                        serde_json::to_value(&(_as_int(__get(&row, "elapsed_ms")))).unwrap(),
                    ),
                    (
                        ("completed_at").to_string(),
                        serde_json::to_value(
                            &(if (completed_at.is_string()) {
                                serde_json::to_value(&(completed_at.as_str().unwrap().to_string()))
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
                        ("service").to_string(),
                        serde_json::to_value(&(service)).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ));
        }
    }
    fn sort_key(item: &Value) -> (i64, String, i64) {
        let mut elapsed = _as_int(__get(&item, "elapsed_ms"));
        (
            if slowest { -elapsed } else { elapsed },
            __str_of(&{
                let __v = (__get(&item, "completed_at")).clone();
                if __truthy(&(__v)) {
                    (__v).clone()
                } else {
                    serde_json::Value::String(("").to_string())
                }
            }),
            _as_int(__get(&item, "user_id")),
        )
    }
    __xlate_slice_vec(
        &{
            let mut __v = pooled.clone();
            let __kf = sort_key;
            __v.sort_by(|__a, __b| {
                __kf(__a)
                    .partial_cmp(&__kf(__b))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            if false {
                __v.reverse();
            }
            __v
        },
        None,
        Some(limit as i64),
        None,
    )
}

pub fn _rta_board_entries(
    rows: Vec<Value>,
    names: HashMap<i64, String>,
    service: String,
) -> Vec<Value> {
    let mut entries: Vec<Value> = Vec::<serde_json::Value>::new();
    for row in rows {
        entries.push(serde_json::Value::Object(
            vec![
                (
                    ("name").to_string(),
                    serde_json::to_value(
                        &(format!("{}", {
                            let __v =
                                (names.get(&_as_int(__get(&row, "user_id"))).cloned()).clone();
                            if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                                __v.unwrap()
                            } else {
                                "".to_string()
                            }
                        })),
                    )
                    .unwrap(),
                ),
                (
                    ("value").to_string(),
                    serde_json::to_value(&(_as_int(__get(&row, "elapsed_ms")))).unwrap(),
                ),
                (
                    ("at").to_string(),
                    serde_json::to_value(
                        &(if ({
                            let __v = &(__get(&row, "completed_at"));
                            (__v.is_string())
                        }) {
                            (__get(&row, "completed_at")).clone()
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
                    ("service").to_string(),
                    serde_json::to_value(
                        &(__str_of(&{
                            let __v = (__get(&row, "service")).clone();
                            if __truthy(&(__v)) {
                                (__v).clone()
                            } else {
                                serde_json::to_value(&(service)).unwrap()
                            }
                        })),
                    )
                    .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        ));
    }
    entries
}

pub const SERVER_PERIODS: (&str, &str, &str) = ("today", "week", "month");

pub fn _server_board_entries(rows: Vec<Value>, guild_info: HashMap<i64, Value>) -> Vec<Value> {
    let mut entries: Vec<Value> = Vec::<serde_json::Value>::new();
    for row in __xlate_slice_vec(
        &rows.iter().cloned().collect::<Vec<_>>(),
        None,
        Some(TOP_N as i64),
        None,
    ) {
        let mut info = {
            let __v = (guild_info.get(&_as_int(__get(&row, "guild_id"))).cloned()).clone();
            if (__v).as_ref().is_some_and(|__x| __truthy(__x)) {
                __v.unwrap()
            } else {
                serde_json::Value::Object(vec![].into_iter().collect())
            }
        };
        let mut name = __str_of(&{
            let __v = (__get(&info, "name")).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::Value::String(("").to_string())
            }
        });
        if !(!(name).is_empty()) {
            continue;
        }
        let mut icon = __get(&info, "icon");
        entries.push(serde_json::Value::Object(
            vec![
                (("name").to_string(), serde_json::to_value(&(name)).unwrap()),
                (
                    ("icon").to_string(),
                    serde_json::to_value(
                        &(if __truthy(
                            &({
                                let __v = (icon.is_string()).clone();
                                if __v {
                                    (icon.as_str().unwrap().to_string()).clone()
                                } else {
                                    serde_json::to_value(&(__v)).unwrap()
                                }
                            }),
                        ) {
                            serde_json::to_value(&(icon.as_str().unwrap().to_string())).unwrap()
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
                    ("points").to_string(),
                    serde_json::to_value(&(_as_int(__get(&row, "points")))).unwrap(),
                ),
                (
                    ("actives").to_string(),
                    serde_json::to_value(&(_as_int(__get(&row, "actives")))).unwrap(),
                ),
                (
                    ("messages").to_string(),
                    serde_json::to_value(&(_as_int(__get(&row, "messages")))).unwrap(),
                ),
                (
                    ("vc_seconds").to_string(),
                    serde_json::to_value(&(_as_int(__get(&row, "vc_seconds")))).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        ));
    }
    entries
}

pub fn build_snapshot(
    exp_rows: Vec<Value>,
    coin_rows: Vec<Value>,
    names: HashMap<i64, String>,
    mut now: Option<__XlateDatetime>,
    bump_rows: Vec<Value>,
    up_rows: Vec<Value>,
    rta_boards: Option<HashMap<String, HashMap<String, Vec<Value>>>>,
    server_boards: Option<HashMap<String, Vec<Value>>>,
    server_guild_info: Option<HashMap<i64, Value>>,
) -> Value {
    now = (now).as_ref().is_some_and(|__x| true) || datetime.datetime.now(datetime.timezone.utc);
    let mut exp_entries: Vec<Value> = Vec::<serde_json::Value>::new();
    for row in __xlate_slice_vec(
        &exp_rows.iter().cloned().collect::<Vec<_>>(),
        None,
        Some(TOP_N as i64),
        None,
    ) {
        let mut user_id = _as_int(__get(&row, "user_id"));
        exp_entries.push(serde_json::Value::Object(
            vec![
                (
                    ("name").to_string(),
                    serde_json::to_value(
                        &(format!("{}", {
                            let __v = (names.get(&user_id).cloned()).clone();
                            if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                                __v.unwrap()
                            } else {
                                "".to_string()
                            }
                        })),
                    )
                    .unwrap(),
                ),
                (
                    ("value").to_string(),
                    serde_json::to_value(&(_as_int(__get(&row, "value")))).unwrap(),
                ),
                (
                    ("level").to_string(),
                    serde_json::to_value(&(_as_int(__get(&row, "general_level")))).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        ));
    }
    let mut coins = __xlate_slice_vec(
        &{
            let mut __v = coin_rows.clone();
            let __kf = |r| (-_as_int(r.get("balance")), _as_int(r.get("user_id")));
            __v.sort_by(|__a, __b| {
                __kf(__a)
                    .partial_cmp(&__kf(__b))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            if false {
                __v.reverse();
            }
            __v
        },
        None,
        Some(TOP_N as i64),
        None,
    );
    let mut coin_entries: Vec<Value> = Vec::<serde_json::Value>::new();
    for row in coins {
        let mut user_id = _as_int(__get(&row, "user_id"));
        coin_entries.push(serde_json::Value::Object(
            vec![
                (
                    ("name").to_string(),
                    serde_json::to_value(
                        &(format!("{}", {
                            let __v = (names.get(&user_id).cloned()).clone();
                            if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                                __v.unwrap()
                            } else {
                                "".to_string()
                            }
                        })),
                    )
                    .unwrap(),
                ),
                (
                    ("value").to_string(),
                    serde_json::to_value(&(_as_int(__get(&row, "balance")))).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        ));
    }
    let mut rta: Value = serde_json::Value::Null;
    if rta_boards.is_some() {
        let mut fast_by_service: HashMap<String, Vec<Value>> = HashMap::new();
        let mut slow_by_service: HashMap<String, Vec<Value>> = HashMap::new();
        for service in {
            let __t = (RTA_SERVICE_TYPES);
            vec![
                __t.0.clone(),
                __t.1.clone(),
                __t.2.clone(),
                __t.3.clone(),
                __t.4.clone(),
                __t.5.clone(),
                __t.6.clone(),
                __t.7.clone(),
                __t.8.clone(),
            ]
            .into_iter()
        } {
            let mut boards = {
                let __v = (rta_boards.clone().unwrap().get(service).cloned()).clone();
                if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                    serde_json::to_value(&(__v.unwrap())).unwrap()
                } else {
                    serde_json::Value::Object(vec![].into_iter().collect())
                }
            };
            fast_by_service.insert(
                service.to_string(),
                {
                    let __v = ({
                        let __v = (__get(&boards, "fast")).clone();
                        if __truthy(&(__v)) {
                            (__v).clone()
                        } else {
                            serde_json::to_value(&(vec![])).unwrap()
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
                }
                .collect::<Vec<_>>(),
            );
            slow_by_service.insert(
                service.to_string(),
                {
                    let __v = ({
                        let __v = (__get(&boards, "slow")).clone();
                        if __truthy(&(__v)) {
                            (__v).clone()
                        } else {
                            serde_json::to_value(&(vec![])).unwrap()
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
                }
                .collect::<Vec<_>>(),
            );
        }
        let mut rta: Value = serde_json::Value::Object(
            vec![
                (
                    ("fast").to_string(),
                    serde_json::to_value(
                        &(_rta_board_entries(
                            pool_rta_boards(fast_by_service, false, 50),
                            names,
                            "".to_string(),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("slow").to_string(),
                    serde_json::to_value(
                        &(_rta_board_entries(
                            pool_rta_boards(slow_by_service, true, 50),
                            names,
                            "".to_string(),
                        )),
                    )
                    .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        let mut legacy_bump = fast_by_service
            .get("bump")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "bump")))
            .clone();
        let mut legacy_up = fast_by_service
            .get("up")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "up")))
            .clone();
    } else {
        rta = serde_json::Value::Object(
            vec![
                (
                    ("fast").to_string(),
                    serde_json::to_value(&(Vec::<serde_json::Value>::new())).unwrap(),
                ),
                (
                    ("slow").to_string(),
                    serde_json::to_value(&(Vec::<serde_json::Value>::new())).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        let mut legacy_bump = bump_rows;
        let mut legacy_up = up_rows;
    }
    let mut guild_info = {
        let __v = (server_guild_info).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            __v.unwrap()
        } else {
            serde_json::Value::Object(vec![].into_iter().collect())
        }
    };
    let mut servers = {
        let __t = (SERVER_PERIODS);
        vec![__t.0.clone(), __t.1.clone(), __t.2.clone()].into_iter()
    }
    .map(|period| {
        (
            period.to_string(),
            _server_board_entries(
                {
                    let __v = (__get(
                        &{
                            let __v = (server_boards).clone();
                            if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                                serde_json::to_value(&(__v.unwrap())).unwrap()
                            } else {
                                serde_json::Value::Object(vec![].into_iter().collect())
                            }
                        },
                        period,
                    ))
                    .clone();
                    if __truthy(&(__v)) {
                        Some((__v).clone())
                    } else {
                        {
                            let _ = (());
                            None
                        }
                    }
                },
                guild_info,
            ),
        )
    })
    .collect::<std::collections::HashMap<_, _>>();
    serde_json::Value::Object(
        vec![
            (
                ("updated_at").to_string(),
                serde_json::to_value(&(now.isoformat())).unwrap(),
            ),
            (
                ("exp").to_string(),
                serde_json::to_value(&(exp_entries)).unwrap(),
            ),
            (
                ("coin").to_string(),
                serde_json::to_value(&(coin_entries)).unwrap(),
            ),
            (
                ("bump").to_string(),
                serde_json::to_value(&(_rta_entries(legacy_bump, names))).unwrap(),
            ),
            (
                ("up").to_string(),
                serde_json::to_value(&(_rta_entries(legacy_up, names))).unwrap(),
            ),
            (("rta").to_string(), (rta).clone()),
            (
                ("servers").to_string(),
                serde_json::to_value(&(servers)).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

pub async fn collect_snapshot(bot: &Value) -> Value {
    // import asyncio (mapped)
    // UNIMPLEMENTED: project import `core.general.exp.exp` has unresolved symbol(s): _exp_load (core/support/public_ranking/snapshot.py:274:4)
    // UNIMPLEMENTED: project import `core.general.exp.exp_board` has unresolved symbol(s): build_rows (core/support/public_ranking/snapshot.py:275:4)
    // UNIMPLEMENTED: project import `core.general.user_names` has unresolved symbol(s): resolve_display_names (core/support/public_ranking/snapshot.py:276:4)
    let mut exp_data = (_exp_load()).await;
    let mut exp_rows = build_rows(exp_data, "general", ());
    // project import `config` resolved via crate::
    fn _fetch_coins() -> Vec<Value> {
        let mut response = config
            .db_api
            .table("users")
            .select("user_id, balance")
            .order("balance")
            .limit(TOP_N)
            .execute();
        response.data || !(vec![]).is_empty().into_iter().collect::<Vec<_>>()
    }
    let mut coin_rows = (todo!("UNIMPLEMENTED: `asyncio.to_thread()` requires an async runtime (tokio/async-std) and is unsupported")).await;
    fn _fetch_rta_board(event_type: String, slowest: bool) -> Vec<Value> {
        let mut page_size = 1000;
        let mut events: Vec<Value> = Vec::<serde_json::Value>::new();
        let mut picked: Vec<Value> = Vec::<serde_json::Value>::new();
        for page in 0..3 {
            let mut response = config
                .db_api
                .table("bump_rta_events")
                .select("user_id, elapsed_ms, completed_at")
                .eq("event_type", event_type)
                .order("elapsed_ms")
                .order("completed_at")
                .range(page * page_size, page * page_size + page_size - 1)
                .execute();
            let mut rows = response.data || !(vec![]).is_empty().into_iter().collect::<Vec<_>>();
            events.extend(rows);
            picked = best_rta_rows(events, slowest, 50);
            if ((picked).len() as i64) >= TOP_N || ((rows).len() as i64) < page_size {
                break;
            }
        }
        picked
    }
    let mut rta_boards: HashMap<String, HashMap<String, Vec<Value>>> = HashMap::new();
    for event_type in {
        let __t = (RTA_SERVICE_TYPES);
        vec![
            __t.0.clone(),
            __t.1.clone(),
            __t.2.clone(),
            __t.3.clone(),
            __t.4.clone(),
            __t.5.clone(),
            __t.6.clone(),
            __t.7.clone(),
            __t.8.clone(),
        ]
        .into_iter()
    } {
        let mut boards: HashMap<String, Vec<Value>> = HashMap::new();
        for (slowest, key) in {
            let __t = (((false, "fast".to_string()), (true, "slow".to_string())));
            vec![__t.0.clone(), __t.1.clone()].into_iter()
        } {
            {
                __xlate_install_exc_hook();
                let mut __try_ret_5: Option<Value> = None;
                let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_4 = __xlate_catch_future((async || -> Option<Value> {
                    boards.insert(key, (todo!("UNIMPLEMENTED: `asyncio.to_thread()` requires an async runtime (tokio/async-std) and is unsupported")).await);
                    None
                })()).await;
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
                                let __h_res_7 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<Value> {
                                        __data_logger().warning(&format!("公開ランキング: {} RTA ({}) の取得に失敗しました（空で続行します）", event_type, key));
                                        boards.insert(key, {
                                            let __src: Vec<String> = (vec![]);
                                            __src
                                                .into_iter()
                                                .map(|__x| serde_json::to_value(&(__x)).unwrap())
                                                .collect::<Vec<Value>>()
                                        });
                                        None
                                    }),
                                );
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
                    return __v;
                }
            }
        }
        rta_boards.insert(event_type.to_string(), boards);
    }
    let (mut server_boards, mut server_guild_info) = (_collect_server_boards(bot)).await;
    let mut user_ids: Vec<i64> = Vec::<i64>::new();
    for row in todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported") {
        user_ids.push(_as_int(row.get("user_id")));
    }
    for row in coin_rows {
        user_ids.push(_as_int(row.get("user_id")));
    }
    for boards in rta_boards.values().cloned().collect::<Vec<_>>() {
        for rows in boards.values().cloned().collect::<Vec<_>>() {
            for row in rows {
                user_ids.push(_as_int(__get(&row, "user_id")));
            }
        }
    }
    let mut names = (resolve_display_names(bot, user_ids, ())).await;
    build_snapshot(
        exp_rows,
        coin_rows,
        names,
        { None },
        (),
        (),
        Some(rta_boards),
        server_boards,
        server_guild_info,
    )
}

// UNIMPLEMENTED: return type of `_collect_server_boards` cannot be determined uniquely from its return statements (core/support/public_ranking/snapshot.py:353:0)

pub async fn write_snapshot(
    bot: &Value,
    kv: Option<crate::core::support::storage::KVStore>,
) -> Value {
    let mut snapshot = (collect_snapshot(bot)).await;
    let mut store = {
        let __v = (kv).clone();
        if (__v).as_ref().is_some_and(|__x| true) {
            __v.unwrap()
        } else {
            todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature")
        }
    };
    (store.set(SNAPSHOT_KEY.to_string(), &(snapshot), true)).await;
    snapshot
}

fn main() {}
