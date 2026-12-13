use std::path::PathBuf;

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

// import discord (subset mapped)

// import asyncio (mapped)

// import json (mapped)

// import logging (mapped)

// import time (mapped)

// import uuid (mapped)

// import pathlib (mapped)

// import discord.ext (subset mapped)

// typing import (Dict, List, Optional) (erased)

// import re (mapped)

// import os (mapped)

// project import `core.support` resolved via crate::

// project import `core.general.ai` resolved via crate::

pub use crate::core::support::panel_v2::as_panel_v2;
// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): edit_panel_v2 (core/game/zeta/store.py:14:0)

pub use crate::core::game::zeta::common::*;

pub use crate::core::game::zeta::common::BotPersona;
pub use crate::core::game::zeta::common::DEFAULT_ICON_URL;
pub use crate::core::game::zeta::common::MAX_CUSTOM_PER_USER;
// UNIMPLEMENTED: project import `core.game.zeta.common` has unresolved symbol(s): CUSTOM_FILE, STRAY_CUSTOM_FILE (core/game/zeta/store.py:17:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.zetamodoki")))
}

pub struct CustomSituationStore {
    pub path: PathBuf,
    pub _data: Option<Value>,
    pub _lock: Option<Lock>,
}
impl CustomSituationStore {
    pub fn __xlate_placeholder() -> Self {
        Self {
            path: std::path::PathBuf::new(),
            _data: None,
            _lock: None,
        }
    }
    pub fn new(path: &PathBuf) -> Self {
        Self {
            path,
            _data: None,
            _lock: None,
        }
    }
    pub fn _get_lock(&self) -> Lock {
        if self._lock.is_none() {
            self._lock = todo!("UNIMPLEMENTED: `asyncio.Lock()` requires an async runtime (tokio/async-std) and is unsupported");
        }
        (self._lock).unwrap()
    }
    pub fn _root(&self) -> Value {
        if self._data.is_none() {
            self._data = Some(self._load());
        }
        (self._data).unwrap()
    }
    pub fn _load(&self) -> Value {
        if self.path == CUSTOM_FILE
            && !((std::env::var(&"ZETAMODOKI_CUSTOM_PATH").ok())
                .as_ref()
                .is_some_and(|__x| !__x.is_empty()))
        {
            let mut raw = crate::core::support::data_paths::load_migrated(
                &(self.path),
                STRAY_CUSTOM_FILE,
                true,
            );
            if (raw).as_ref().map_or(false, |__v| (__v.is_object())) {
                return (raw).unwrap();
            }
            if raw.is_some() {
                return serde_json::Value::Object(vec![].into_iter().collect());
            }
        }
        let mut data: Value = serde_json::Value::Object(vec![].into_iter().collect());
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<Value> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Value> {
                    let f = self.path.to_string();
                    let mut loaded = json.load(f);
                    if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
                        data = loaded;
                    }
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
                        if __xlate_exc_matches(&__exc, "FileNotFoundError") {
                            let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<Value> { None },
                            ));
                            match __h_res_3 {
                                Ok(__hr) => {
                                    __try_ret_1 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_2 = Some(__hp);
                                }
                            }
                        } else if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_4 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<Value> {
                                    __data_logger().exception(&format!("ZetaModoki: {} の読み込みに失敗しました。壊れたファイルを退避します", self.path));
                                    {
                                        __xlate_install_exc_hook();
                                        let mut __try_ret_6: Option<Value> = None;
                                        let mut __try_pend_7: Option<
                                            Box<dyn std::any::Any + Send>,
                                        > = None;
                                        let __try_res_5 = std::panic::catch_unwind(
                                            std::panic::AssertUnwindSafe(|| -> Option<Value> {
                                                std::fs::rename(
                                                    &self.path,
                                                    &self.path.with_file_name(&format!(
                                                        "{}{}",
                                                        self.path
                                                            .file_name()
                                                            .map(|__s| __s
                                                                .to_string_lossy()
                                                                .into_owned())
                                                            .unwrap_or_default(),
                                                        format!(
                                                            ".broken-{}",
                                                            (std::time::SystemTime::now()
                                                                .duration_since(
                                                                    std::time::UNIX_EPOCH
                                                                )
                                                                .unwrap()
                                                                .as_secs_f64()
                                                                as i64)
                                                        )
                                                    )),
                                                )
                                                .unwrap();
                                                None
                                            }),
                                        );
                                        match __try_res_5 {
                                            Ok(__r) => {
                                                if __r.is_some() {
                                                    __try_ret_6 = __r;
                                                } else {
                                                }
                                            }
                                            Err(__payload) => {
                                                if let Some(__exc) =
                                                    __payload.downcast_ref::<__XlateExc>()
                                                {
                                                    let __exc = __exc.clone();
                                                    if __xlate_exc_matches(&__exc, "OSError") {
                                                        let __h_res_8 = std::panic::catch_unwind(
                                                            std::panic::AssertUnwindSafe(
                                                                || -> Option<Value> {
                                                                    __data_logger().debug(&format!("{}", "ZetaModoki: 壊れたファイルの退避に失敗しました"));
                                                                    None
                                                                },
                                                            ),
                                                        );
                                                        match __h_res_8 {
                                                            Ok(__hr) => {
                                                                __try_ret_6 = __hr;
                                                            }
                                                            Err(__hp) => {
                                                                __try_pend_7 = Some(__hp);
                                                            }
                                                        }
                                                    } else {
                                                        __try_pend_7 = Some(__payload);
                                                    }
                                                } else {
                                                    __try_pend_7 = Some(__payload);
                                                }
                                            }
                                        }
                                        if let Some(__p) = __try_pend_7 {
                                            std::panic::resume_unwind(__p);
                                        }
                                        if let Some(__v) = __try_ret_6 {
                                            return Some(__v);
                                        }
                                    }
                                    None
                                },
                            ));
                            match __h_res_4 {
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
        data
    }
    pub fn _write(&self, payload: String) {
        {
            let __r = if true {
                std::fs::create_dir_all(
                    &self
                        .path
                        .parent()
                        .unwrap_or(std::path::Path::new(""))
                        .to_path_buf(),
                )
            } else {
                std::fs::create_dir(
                    &self
                        .path
                        .parent()
                        .unwrap_or(std::path::Path::new(""))
                        .to_path_buf(),
                )
            };
            match __r {
                Ok(()) => (),
                Err(__e) if true && __e.kind() == std::io::ErrorKind::AlreadyExists => (),
                Err(__e) => __xlate_raise("OSError", __e.to_string()),
            }
        };
        let mut tmp = self.path.with_file_name(&format!(
            "{}{}",
            self.path
                .file_name()
                .map(|__s| __s.to_string_lossy().into_owned())
                .unwrap_or_default(),
            ".tmp"
        ));
        let mut f = std::fs::File::create(&tmp).unwrap();
        {
            use std::io::Write;
            write!(f, "{}", payload).unwrap();
        };
        f.flush();
        os.fsync(f.fileno());
        std::fs::rename(&tmp, &self.path).unwrap();
    }
    pub async fn _save(&self) -> bool {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_10: Option<bool> = None;
            let mut __try_pend_11: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_9 = __xlate_catch_future((async || -> Option<bool> {
                let mut payload = serde_json::to_string(&self._root()).unwrap();
                (todo!("UNIMPLEMENTED: `asyncio.to_thread()` requires an async runtime (tokio/async-std) and is unsupported")).await;
                return Some(true);
                None
            })()).await;
            match __try_res_9 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_10 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_12 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<bool> {
                                    __data_logger().exception(&format!(
                                        "ZetaModoki: {} への保存に失敗しました",
                                        self.path
                                    ));
                                    return Some(false);
                                    None
                                }),
                            );
                            match __h_res_12 {
                                Ok(__hr) => {
                                    __try_ret_10 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_11 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_11 = Some(__payload);
                        }
                    } else {
                        __try_pend_11 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_11 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_10 {
                return __v;
            }
        }
        unreachable!();
    }
    pub fn list(&self, user_id: i64) -> Vec<Value> {
        let mut entries = __get_or(
            &self._root(),
            &format!("{}", user_id),
            serde_json::Value::Array(vec![]),
        );
        {
            let __v = (entries);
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
        .filter(|e| {
            __truthy(
                &({
                    let __v = (e.is_object()).clone();
                    if __v {
                        (__get(&e, "id")).clone()
                    } else {
                        serde_json::to_value(&(__v)).unwrap()
                    }
                }),
            )
        })
        .map(|e| e)
        .collect::<Vec<_>>()
    }
    pub fn get(&self, user_id: i64, entry_id: String) -> Option<Value> {
        self.list(user_id)
            .iter()
            .cloned()
            .filter(|e| {
                (e).get("id")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                    .clone()
                    .as_str()
                    == Some(entry_id.as_str())
            })
            .map(|e| e)
            .iter()
            .cloned()
            .next()
            .unwrap_or(())
    }
    pub fn to_persona(&self, entry: &Value) -> crate::core::game::zeta::common::BotPersona {
        BotPersona::new(
            __str_of(
                &((entry)
                    .get("name")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name")))
                    .clone()),
            ),
            __str_of(
                &((entry)
                    .get("persona")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "persona")))
                    .clone()),
            ),
            __str_of(
                &((entry)
                    .get("situation")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "situation")))
                    .clone()),
            ),
            __str_of(
                &((entry)
                    .get("first_message")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "first_message")))
                    .clone()),
            ),
            __str_of(
                &({
                    let __v = (__get(&entry, "icon_url")).clone();
                    if __truthy(&(__v)) {
                        (__v).clone()
                    } else {
                        serde_json::to_value(&(DEFAULT_ICON_URL)).unwrap()
                    }
                }),
            ),
        )
    }
    // UNIMPLEMENTED: function `_mutate` has unannotated parameter(s): fn (core/game/zeta/store.py:102:4)
    pub async fn add(&self, user_id: i64, fields: &Value) -> (Value, Option<String>) {
        // UNIMPLEMENTED: function `op` has unannotated parameter(s): entries (core/game/zeta/store.py:118:8)
        (self._mutate(user_id, op)).await
    }
    pub async fn update(
        &self,
        user_id: i64,
        entry_id: String,
        fields: &Value,
    ) -> (Value, Option<String>) {
        // UNIMPLEMENTED: function `op` has unannotated parameter(s): entries (core/game/zeta/store.py:127:8)
        (self._mutate(user_id, op)).await
    }
    pub async fn delete(&self, user_id: i64, entry_id: String) -> (Value, Option<String>) {
        // UNIMPLEMENTED: function `op` has unannotated parameter(s): entries (core/game/zeta/store.py:136:8)
        (self._mutate(user_id, op)).await
    }
}

fn main() {}
