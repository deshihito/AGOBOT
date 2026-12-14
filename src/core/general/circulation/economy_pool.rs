//! 損失還流プール＋国庫（経済系の共有カウンタ）の単一の置き場。
//!
//! 原典（パンBot）の mining の核だった仕組み: ユーザーの経済的損失が
//! 消えて終わりにならず、その一部が「採掘プール」にチャージされ、
//! 残りが「国庫」に積み上がる。採掘のコインは新規創出ではなく
//! このプールから支払われる（原典の global_pool / economy_coin）。
//!
//! AGO での内訳（ユーザー指示 2026-11-06）: 損失の 70% を採掘プール、
//! 30% を国庫へ（定数 POOL_SHARE）。端数は国庫側に寄せ、還流の前後で
//! 合計が保存されるようにする。なお原典コードの実装は double /
//! blackjack の損失で 30% プール / 70% 国庫だった（ダイスは 30% のみ
//! プール、スロットのペナルティ・没収は一部のみ還流）。AGO では
//! ユーザー指示の 70/30 に統一し、対象の損失の範囲は原典に寄せる。
//!
//! 還流の発生源（cogs 側から add_loss を呼ぶ）:
//! - ギャンブル: スロットのセッション純損失・ペナルティ・全額没収、
//!   ダブルアップのベット喪失、ブラックジャックのベット喪失、
//!   ダイスのベット喪失（cogs/gambling.py）
//! - 市場の手数料の消却分（cogs/market.py）
//! - 宝くじの消却分（cogs/circulation.py の抽選確定）
//!
//! 国庫は v1 では蓄積と残高保持のみだったが、次期仕様（S1）で出口を
//! 持たせた: 週次で残高の 20% を採掘プールへ自動還流する（還流バッファ化）
//! ほか、残高が閾値を超えた分の一部を次回の宝くじ払戻へ上乗せする
//! （lottery_boost_amount / take_lottery_boost）。判定は常駐ループを持たず、
//! 宝くじの lazy 決済の入口（cogs/circulation.py の settle_lottery）から
//! maybe_weekly_release / lottery_boost_amount を呼ぶ。残高は管理コマンド
//! （!all_stats）から参照できる。
//!
//! 保存は core/general/items/items.py と同じ流儀: 専用 JSON（既定 data/economy_pool.json、
//! 環境変数 ECONOMY_POOL_DATA_PATH で変更可）にメモリ主体＋
//! バッチフラッシュ＋原子差し替え。複数 cog が同じ状態を触るため、
//! プロセス内で共有する単一インスタンスを shared_store() で返す。

use std::path::PathBuf;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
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

// import time (mapped)

// import datetime (mapped)

// import pathlib (mapped)

// typing import (Any) (erased)

pub use crate::core::store_flush::DirtyFlushMixin;

// project import `core.support` resolved via crate::

// project import `core.general.items.items` resolved via crate::

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.general.circulation.economy_pool"))
}

pub const POOL_SHARE: f64 = 0.7;

pub const TREASURY_RELEASE_RATE: f64 = 0.2;

pub const TREASURY_RELEASE_INTERVAL_DAYS: i64 = 7;

pub const TREASURY_BOOST_THRESHOLD: i64 = 500000;

pub const TREASURY_BOOST_RATE: f64 = 0.5;

pub const FLUSH_EVERY_EVENTS: i64 = 20;

pub const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

pub const _INT_KEYS: (&str, &str, &str, &str, &str, &str, &str, &str) = (
    "pool",
    "treasury",
    "total_recycled",
    "total_paid",
    "total_released",
    "total_boosted",
    "lottery_boost_pending",
    "total_house_paid",
);

pub fn _empty_state() -> Value {
    serde_json::Value::Object(
        vec![
            (("pool").to_string(), serde_json::to_value(&(0)).unwrap()),
            (
                ("treasury").to_string(),
                serde_json::to_value(&(0)).unwrap(),
            ),
            (
                ("total_recycled").to_string(),
                serde_json::to_value(&(0)).unwrap(),
            ),
            (
                ("total_paid").to_string(),
                serde_json::to_value(&(0)).unwrap(),
            ),
            (
                ("total_released").to_string(),
                serde_json::to_value(&(0)).unwrap(),
            ),
            (
                ("total_boosted").to_string(),
                serde_json::to_value(&(0)).unwrap(),
            ),
            (
                ("lottery_boost_pending").to_string(),
                serde_json::to_value(&(0)).unwrap(),
            ),
            (
                ("total_house_paid").to_string(),
                serde_json::to_value(&(0)).unwrap(),
            ),
            (
                ("last_release_date").to_string(),
                serde_json::to_value(&(())).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

pub fn _clean_state(raw: &Value) -> Value {
    let mut state = _empty_state();
    if !(raw.is_object()) {
        return state;
    }
    for key in {
        let __t = (_INT_KEYS);
        vec![
            __t.0.clone(),
            __t.1.clone(),
            __t.2.clone(),
            __t.3.clone(),
            __t.4.clone(),
            __t.5.clone(),
            __t.6.clone(),
            __t.7.clone(),
        ]
        .into_iter()
    } {
        let mut value = (__get(&raw, key)).clone();
        if ((value.is_boolean() || value.is_i64() || value.is_u64())
            && !({
                let _ = &{
                    let __v = &(value);
                    if let Some(__b) = __v.as_bool() {
                        __b as i64
                    } else {
                        __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                    }
                };
                false
            })
            && {
                let __v = &(value);
                if let Some(__b) = __v.as_bool() {
                    __b as i64
                } else {
                    __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                }
            } > 0)
        {
            state[key] = serde_json::to_value(
                &({
                    let __v = &(value);
                    if let Some(__b) = __v.as_bool() {
                        __b as i64
                    } else {
                        __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                    }
                }),
            )
            .unwrap();
        }
    }
    let mut last = (__get(&raw, "last_release_date")).clone();
    if (last.is_string()) {
        state["last_release_date"] =
            serde_json::to_value(&(last.as_str().unwrap().to_string())).unwrap();
    }
    state
}

pub fn default_path() -> PathBuf {
    std::path::PathBuf::from({
        let __v = (std::env::var(&"ECONOMY_POOL_DATA_PATH").ok()).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            __v.unwrap()
        } else {
            _DEFAULT_PATH
        }
    })
}

// UNIMPLEMENTED: class EconomyPoolStore: inheritance from DirtyFlushMixin is not supported in v1 (core/general/circulation/economy_pool.py:118:0)

pub fn __global__shared_store() -> &'static std::sync::Mutex<Option<EconomyPoolStore>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<EconomyPoolStore>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn __data__shared_lock() -> &'static std::sync::Arc<__XlateLock> {
    static DATA: std::sync::OnceLock<std::sync::Arc<__XlateLock>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLock::new())
}

pub fn shared_store() -> EconomyPoolStore {
    if __global__shared_store().lock().unwrap().clone().is_none() {
        let __lock_0 = {
            let __l = (__data__shared_lock()).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        if __global__shared_store().lock().unwrap().clone().is_none() {
            *__global__shared_store().lock().unwrap() =
                Some(EconomyPoolStore::new((), 20, 60.0, ()));
        }
        drop(__lock_0);
    }
    (__global__shared_store().lock().unwrap().clone()).unwrap()
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _DEFAULT_PATH =
            crate::core::support::data_paths::data_path("economy_pool.json".to_string());
        let mut _STRAY_PATH = crate::core::support::data_paths::stray_path(
            std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .join("economy_pool.py"),
            "economy_pool.json".to_string(),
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
