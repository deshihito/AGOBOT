//! ボードゲーム（将棋・チェス・オセロ）の汎用 Elo レート。
//!
//! 人狼のレート（core/game/jinrou/ratings.py の calculate_elo_change）と同じ方式:
//! - 初期レート 1500、K=32（人狼の ELO_BASE_K と同じ。人狼側の陣営補正 K=48 は
//!   チーム戦専用なので 1 対 1 のボードゲームには使わない）
//! - 期待勝率 = 1 / (1 + 10 ** ((相手 - 自分) / 400))
//!
//! 対象は対人戦のみ（CPU 戦は記録しない）。引き分けは標準どおり
//! スコア 0.5 同士としてレートを計算する（勝敗数には数えず draw に記録）。
//!
//! 保存はサーバー（ギルド）×ゲーム×ユーザー単位の専用 JSON
//! （既定 data/elo_ratings.json、環境変数 ELO_RATINGS_PATH で変更可）。
//! 対局は低頻度なので、記録のたびに原子的に書き出す。

use std::path::PathBuf;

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
fn __pypow_f64(__a: f64, __b: f64) -> f64 {
    if __a == 0.0 && __b < 0.0 {
        __xlate_raise(
            "ZeroDivisionError",
            "0.0 cannot be raised to a negative power".to_string(),
        );
    }
    __a.powf(__b)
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

// typing import (Any) (erased)

// project import `core.support` resolved via crate::

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.hub.elo"))
}

pub const STARTING_RATING: f64 = 1500.0;

pub const K_FACTOR: i64 = 32;

pub const GAMES: (&str, &str, &str, &str, &str) =
    ("othello", "shogi", "chess", "gomoku", "connect4");

pub fn default_path() -> PathBuf {
    std::path::PathBuf::from({
        let __v = (std::env::var(&"ELO_RATINGS_PATH").ok()).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            __v.unwrap()
        } else {
            _DEFAULT_PATH
        }
    })
}

pub fn expected_score(rating_a: f64, rating_b: f64) -> f64 {
    __truediv(
        1.0,
        1.0 + __pypow_f64(10.0, __truediv(rating_b - rating_a, 400.0)),
    )
}

// UNIMPLEMENTED: function match_changes: return type annotation has no Rust equivalent in v1 (core/game/hub/elo.py:48:0)

// UNIMPLEMENTED: function draw_changes: return type annotation has no Rust equivalent in v1 (core/game/hub/elo.py:54:0)

pub fn _clean_entry(raw: &Value) -> Value {
    if !(raw.is_object()) {
        return serde_json::Value::Object(
            vec![
                (
                    ("rating").to_string(),
                    serde_json::to_value(&(STARTING_RATING)).unwrap(),
                ),
                (("wins").to_string(), serde_json::to_value(&(0)).unwrap()),
                (("losses").to_string(), serde_json::to_value(&(0)).unwrap()),
                (("draws").to_string(), serde_json::to_value(&(0)).unwrap()),
            ]
            .into_iter()
            .collect(),
        );
    }
    serde_json::Value::Object(
        vec![
            (
                ("rating").to_string(),
                serde_json::to_value(
                    &({
                        let __v = (__get(&raw, "rating")).clone();
                        if __truthy(&(__v)) {
                            (__v).clone()
                        } else {
                            serde_json::to_value(&(STARTING_RATING)).unwrap()
                        }
                    } as f64),
                )
                .unwrap(),
            ),
            (
                ("wins").to_string(),
                serde_json::to_value(
                    &({
                        let __v = (__get(&raw, "wins")).clone();
                        if __truthy(&(__v)) {
                            (__v).clone()
                        } else {
                            serde_json::to_value(&(0)).unwrap()
                        }
                    } as i64),
                )
                .unwrap(),
            ),
            (
                ("losses").to_string(),
                serde_json::to_value(
                    &({
                        let __v = (__get(&raw, "losses")).clone();
                        if __truthy(&(__v)) {
                            (__v).clone()
                        } else {
                            serde_json::to_value(&(0)).unwrap()
                        }
                    } as i64),
                )
                .unwrap(),
            ),
            (
                ("draws").to_string(),
                serde_json::to_value(
                    &({
                        let __v = (__get(&raw, "draws")).clone();
                        if __truthy(&(__v)) {
                            (__v).clone()
                        } else {
                            serde_json::to_value(&(0)).unwrap()
                        }
                    } as i64),
                )
                .unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

#[derive(Clone)]
pub struct EloStore {
    pub _path: PathBuf,
    pub _lock: std::sync::Arc<__XlateLock>,
    pub _data: Value,
}
impl EloStore {
    pub fn __xlate_placeholder() -> Self {
        Self {
            _path: std::path::PathBuf::new(),
            _lock: __XlateLock::new(),
            _data: serde_json::Value::Null,
        }
    }
    pub fn new(path: Value) -> Self {
        let mut __this = Self {
            _path: std::path::PathBuf::new(),
            _lock: __XlateLock::new(),
            _data: serde_json::Value::Null,
        };
        __this._path = if path.is_some() {
            std::path::PathBuf::from(path)
        } else {
            default_path()
        };
        __this._lock = __XlateLock::new();
        __this._data = __this._load();
        __this
    }
    pub fn _load(&mut self) -> Value {
        let mut raw = self._read_raw();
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
                    Some((format!("{}", k), (_clean_entry(&(v))).clone()))
                })
                .collect::<serde_json::Map<_, _>>(),
        )
    }
    pub fn _read_raw(&mut self) -> Value {
        if self._path == _DEFAULT_PATH {
            return (crate::core::support::data_paths::load_migrated(
                &(self._path),
                &(_STRAY_PATH),
                true,
            ))
            .unwrap();
        }
        (crate::core::support::data_paths::read_json(&(self._path))).unwrap()
    }
    pub fn _flush(&mut self) {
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
                Err(__e) if true && __e.kind() == std::io::ErrorKind::AlreadyExists => (),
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
        std::fs::rename(&tmp, &self._path).unwrap();
    }
    pub fn _key<__T0, __T1>(__arg0: __T0, __arg1: __T1) -> String {
        todo!("UNIMPLEMENTED: method `_key` has unannotated parameter `user_id`")
    }
    pub fn get(&mut self, guild_id: i64, game: String, user_id: i64) -> Value {
        let __lock_0 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = __get(&self._data, &{
            let _ = &self;
            EloStore::_key(guild_id, game, user_id)
        });
        return if entry.is_some() {
            serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null)
        } else {
            _clean_entry({
                let _ = (());
                &serde_json::Value::Null
            })
        };
        drop(__lock_0);
    }
    pub fn record_match<__T0, __T1, __T2, __T3>(
        &mut self,
        __arg0: __T0,
        __arg1: __T1,
        __arg2: __T2,
        __arg3: __T3,
    ) -> Value {
        todo!("UNIMPLEMENTED: method `record_match` has unannotated parameter `guild_id`")
    }
    pub fn record_draw<__T0, __T1, __T2, __T3>(
        &mut self,
        __arg0: __T0,
        __arg1: __T1,
        __arg2: __T2,
        __arg3: __T3,
    ) -> Value {
        todo!("UNIMPLEMENTED: method `record_draw` has unannotated parameter `guild_id`")
    }
    pub fn top<__T0, __T1, __T2>(
        &mut self,
        __arg0: __T0,
        __arg1: __T1,
        __arg2: __T2,
    ) -> Vec<Value> {
        todo!("UNIMPLEMENTED: method `top` has unannotated parameter `guild_id`")
    }
}

pub fn __global__shared() -> &'static std::sync::Mutex<Option<EloStore>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<EloStore>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn shared() -> EloStore {
    if __global__shared().lock().unwrap().clone().is_none() {
        *__global__shared().lock().unwrap() = Some(EloStore::new(serde_json::Value::Null));
    }
    (__global__shared().lock().unwrap().clone()).unwrap()
}

// UNIMPLEMENTED: function `record_match_safely` has unannotated parameter(s): guild_id, winner_id, loser_id (core/game/hub/elo.py:163:0)

// UNIMPLEMENTED: function `record_draw_safely` has unannotated parameter(s): guild_id, user_a, user_b (core/game/hub/elo.py:171:0)

// UNIMPLEMENTED: function `format_draw_line` has unannotated parameter(s): player_a, player_b (core/game/hub/elo.py:179:0)

// UNIMPLEMENTED: function `format_match_line` has unannotated parameter(s): winner, loser (core/game/hub/elo.py:187:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _DEFAULT_PATH =
            crate::core::support::data_paths::data_path("elo_ratings.json".to_string());
        let mut _STRAY_PATH = crate::core::support::data_paths::stray_path(
            std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .join("elo.py"),
            "elo_ratings.json".to_string(),
        );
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
