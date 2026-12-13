//! AI TRPG のキャラシート保存（ユーザー×テーマパック単位、JSON ファイル）。
//!
//! game_restore と同じ流儀: メモリ主体、tmp→replace の原子差し替え、
//! 壊れたファイルでも起動を止めない。シートはセッションをまたいで残る。

use std::path::PathBuf;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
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
struct __XlateLock {
    state: std::sync::Mutex<bool>,
    cv: std::sync::Condvar,
}
impl __XlateLock {
    fn new() -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            state: std::sync::Mutex::new(false),
            cv: std::sync::Condvar::new(),
        })
    }
    fn acquire(&self) -> bool {
        let mut g = self.state.lock().unwrap();
        while *g {
            g = self.cv.wait(g).unwrap();
        }
        *g = true;
        true
    }
    fn release(&self) {
        let mut g = self.state.lock().unwrap();
        if !*g {
            __xlate_raise("RuntimeError", "release unlocked lock".to_string());
        }
        *g = false;
        self.cv.notify_one();
    }
    fn locked(&self) -> bool {
        *self.state.lock().unwrap()
    }
}
struct __XlateRLock {
    state: std::sync::Mutex<(Option<std::thread::ThreadId>, usize)>,
    cv: std::sync::Condvar,
}
impl __XlateRLock {
    fn new() -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            state: std::sync::Mutex::new((None, 0)),
            cv: std::sync::Condvar::new(),
        })
    }
    fn acquire(&self) -> bool {
        let me = std::thread::current().id();
        let mut g = self.state.lock().unwrap();
        loop {
            match g.0 {
                None => {
                    *g = (Some(me), 1);
                    return true;
                }
                Some(owner) if owner == me => {
                    g.1 += 1;
                    return true;
                }
                _ => {
                    g = self.cv.wait(g).unwrap();
                }
            }
        }
    }
    fn release(&self) {
        let me = std::thread::current().id();
        let mut g = self.state.lock().unwrap();
        if g.0 != Some(me) {
            __xlate_raise(
                "RuntimeError",
                "cannot release un-acquired lock".to_string(),
            );
        }
        g.1 -= 1;
        if g.1 == 0 {
            g.0 = None;
            self.cv.notify_one();
        }
    }
    fn locked(&self) -> bool {
        self.state.lock().unwrap().0.is_some()
    }
    fn _is_owned(&self) -> bool {
        self.state.lock().unwrap().0 == Some(std::thread::current().id())
    }
}
struct __XlateLockGuard {
    lock: std::sync::Arc<__XlateLock>,
}
impl Drop for __XlateLockGuard {
    fn drop(&mut self) {
        self.lock.release();
    }
}
struct __XlateRLockGuard {
    lock: std::sync::Arc<__XlateRLock>,
}
impl Drop for __XlateRLockGuard {
    fn drop(&mut self) {
        self.lock.release();
    }
}

// from __future__ import annotations (compile-time only)

// import copy (mapped)

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// import threading (mapped)

// import pathlib (mapped)

// project import `core.support` resolved via crate::

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.trpg.store"))
}

pub fn default_path() -> PathBuf {
    std::path::PathBuf::from({
        let __v = (std::env::var(&"TRPG_CHARACTERS_PATH").ok()).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            __v.unwrap()
        } else {
            _DEFAULT_PATH
        }
    })
}

#[derive(Clone)]
pub struct CharacterStore {
    pub _path: PathBuf,
    pub _lock: std::sync::Arc<__XlateRLock>,
    pub _data: Value,
}
impl CharacterStore {
    pub fn __xlate_placeholder() -> Self {
        Self {
            _path: std::path::PathBuf::new(),
            _lock: __XlateRLock::new(),
            _data: serde_json::Value::Null,
        }
    }
    pub fn new(path: Value) -> Self {
        let mut __this = Self {
            _path: std::path::PathBuf::new(),
            _lock: __XlateRLock::new(),
            _data: serde_json::Value::Null,
        };
        __this._path = if path.is_some() {
            std::path::PathBuf::from(path)
        } else {
            default_path()
        };
        __this._lock = __XlateRLock::new();
        __this._data = __this._load();
        __this
    }
    pub fn _load(&mut self) -> Value {
        let mut raw: Value = serde_json::Value::Null;
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<Value> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Value> {
                    raw = serde_json::from_str::<serde_json::Value>(
                        &std::fs::read_to_string(&self._path).unwrap(),
                    )
                    .unwrap();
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
                                || -> Option<Value> {
                                    return Some(serde_json::Value::Object(
                                        vec![].into_iter().collect(),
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
                        } else if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_4 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<Value> {
                                    __data_logger().exception(&format!("{}", "trpg store: キャラシートの読み込みに失敗しました。空から始めます"));
                                    return Some(serde_json::Value::Object(
                                        vec![].into_iter().collect(),
                                    ));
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
        if !(raw.is_object()) {
            return serde_json::Value::Object(vec![].into_iter().collect());
        }
        serde_json::Value::Object(
            raw.as_object()
                .unwrap()
                .iter()
                .map(|(__k, __v)| (__k.clone(), __v.clone()))
                .collect::<Vec<(String, serde_json::Value)>>()
                .iter()
                .filter_map(|__comp_item| {
                    let (k, v) = __comp_item.clone();
                    if (v.is_object()) {
                        Some((format!("{}", k), (v).clone()))
                    } else {
                        None
                    }
                })
                .collect::<serde_json::Map<_, _>>(),
        )
    }
    pub fn _save(&mut self) {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_6: Option<()> = None;
            let mut __try_pend_7: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_5 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    {
                        let __r = if true {
                            std::fs::create_dir_all(
                                &self
                                    ._path
                                    .parent()
                                    .unwrap_or(std::path::Path::new(""))
                                    .to_path_buf(),
                            )
                        } else {
                            std::fs::create_dir(
                                &self
                                    ._path
                                    .parent()
                                    .unwrap_or(std::path::Path::new(""))
                                    .to_path_buf(),
                            )
                        };
                        match __r {
                            Ok(()) => (),
                            Err(__e) if true && __e.kind() == std::io::ErrorKind::AlreadyExists => {
                                ()
                            }
                            Err(__e) => __xlate_raise("OSError", __e.to_string()),
                        }
                    };
                    let mut tmp = self._path.with_extension(
                        format!(
                            "{}{}",
                            self._path
                                .extension()
                                .map(|__s| format!(".{}", __s.to_string_lossy()))
                                .unwrap_or_default(),
                            ".tmp"
                        )
                        .trim_start_matches('.'),
                    );
                    {
                        let __s = &serde_json::to_string(&self._data).unwrap();
                        std::fs::write(&tmp, __s).unwrap();
                        __s.chars().count() as i64
                    };
                    {
                        std::fs::rename(&tmp, &self._path).unwrap();
                        std::path::PathBuf::from(&self._path)
                    };
                    None
                }));
            match __try_res_5 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_6 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_8 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<()> {
                                    __data_logger().exception(&format!(
                                        "{}",
                                        "trpg store: キャラシートの保存に失敗しました"
                                    ));
                                    None
                                },
                            ));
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
                return;
            }
        }
    }
    pub fn _key(user_id: i64, pack_id: String) -> String {
        format!("{}:{}", (user_id as i64), pack_id)
    }
    pub fn get(&mut self, user_id: i64, pack_id: String) -> Option<Value> {
        let __lock_9 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateRLockGuard { lock: __l }
        };
        let mut value = __get(&self._data, &{
            let _ = &self;
            CharacterStore::_key(user_id, pack_id)
        });
        return if (value.is_object()) {
            Some((value.clone()).clone())
        } else {
            {
                let _ = (());
                None
            }
        };
        drop(__lock_9);
    }
    pub fn put(&mut self, user_id: i64, character: &Value) {
        let __lock_10 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateRLockGuard { lock: __l }
        };
        self._data[{
            let _ = &self;
            CharacterStore::_key(
                user_id,
                __str_of(
                    &((character)
                        .get("pack_id")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "pack_id")))
                        .clone()),
                ),
            )
        }] = serde_json::to_value(&(character.clone())).unwrap();
        self._save();
        drop(__lock_10);
    }
    pub fn delete(&mut self, user_id: i64, pack_id: String) -> bool {
        let __lock_11 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateRLockGuard { lock: __l }
        };
        let mut key = {
            let _ = &self;
            CharacterStore::_key(user_id, pack_id)
        };
        if !self._data.get(&key).is_some() {
            return false;
        }
        // UNIMPLEMENTED: statement Delete is not supported in v1 (core/game/trpg/store.py:73:12)
        self._save();
        return true;
        drop(__lock_11);
    }
}

pub fn __global__store() -> &'static std::sync::Mutex<Option<CharacterStore>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<CharacterStore>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn __data__store_lock() -> &'static std::sync::Arc<__XlateLock> {
    static DATA: std::sync::OnceLock<std::sync::Arc<__XlateLock>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLock::new())
}

pub fn get_store() -> CharacterStore {
    let __lock_12 = {
        let __l = (__data__store_lock()).clone();
        __l.acquire();
        __XlateLockGuard { lock: __l }
    };
    if __global__store().lock().unwrap().clone().is_none() {
        *__global__store().lock().unwrap() = Some(CharacterStore::new(serde_json::Value::Null));
    }
    return (__global__store().lock().unwrap().clone()).unwrap();
    drop(__lock_12);
}

// UNIMPLEMENTED: function `reset_store` has unannotated parameter(s): path (core/game/trpg/store.py:90:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _DEFAULT_PATH =
            crate::core::support::data_paths::data_path("trpg_characters.json".to_string());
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
