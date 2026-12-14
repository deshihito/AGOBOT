//! 対局中ゲームセッションの再起動復旧用スナップショット（「切れても死なない」最終フェーズ）。
//!
//! 設計原則は core/vc/voice_restore.py と同じ:
//!
//! - スナップショットは終了時に保存するものではなく、対局中に継続保存する
//!   ものとして扱う。各ゲーム cog が手番の節目など状態遷移のたびに
//!   ``save_session`` を呼び続ける。再起動が優雅でも、クラッシュ・OOM・
//!   SIGKILL でも、直近のチェックポイントから対局を再開できる。
//! - チェックポイントは「手番の開始時点」の一貫した状態とする。手番の途中
//!   選択（駒を選んだだけ等）は復旧対象にせず、復旧時はその手番を最初から
//!   やり直す。
//! - 起動時の復旧は「前回正常終了したか」を前提にしない。スナップショットが
//!   存在すれば常に reconcile し、復旧できないもの（チャンネル消滅・状態の
//!   破損）は掃除して古い状態を残さない。
//! - 保存先は専用 JSON（既定 data/game_restore.json、環境変数
//!   GAME_RESTORE_DATA_PATH で変更可）。メモリ主体＋バッチフラッシュ＋
//!   tmp→replace の原子差し替え、壊れた JSON でも起動を止めない（退避して
//!   空から始める）のは voice_restore と同じ流儀。
//! - 永続化の失敗で対局の通常進行を止めることはしない（全て握ってログだけ
//!   残す）。
//!
//! ファイル構造::
//!
//!     {
//!       "<game_id>": {"<channel_id>": {
//!           "game": "<game_id>", "channel_id": int, "guild_id": int,
//!           "saved_at": float, "state": {...ゲーム固有の状態...}
//!       }}
//!     }
//!
//! 対象ゲーム（ターン制で状態が素直に JSON 化できるもの）:
//!     shogi / chess / othello / daifugo / babanuki / shinkei / shiritori /
//!     uno / wordle / gomoku / connect4 / trpg（フェーズ遷移ごとの保存）
//!     jinrou（フェーズ境界スナップショット方式。core/game/jinrou/jinrou_snapshot.py が
//!     入力が集まりきった境界でのみ保存し、gameloop.restore_jinrou_sessions が
//!     境界から再構築する。フェーズ途中経過は復旧対象外）
//! 対象外（理由は各 cog ではなく本フェーズの報告に集約）:
//!     wordwolf（Event 駆動のフェーズ機械で途中状態を再構築できない）、
//!     janken（同時選択の短時間ラウンド＋賭けコインのエスクロー途中）、
//!     poker（チップ制テーブル。対局は復旧しないが、預かりチップは
//!     cogs/poker.py の台帳 data/poker_chips.json で起動時に全額返金する）、
//!     doubt（ダウト受付のリアルタイムウィンドウを含む）、
//!     ngword（手番のない会話常駐型）、
//!     seizon（大規模 RPG で別途設計対象）、guess / flash / dice
//!     （セッション自体が無い一発勝負）。

use std::collections::HashMap;

use std::path::PathBuf;

use serde_json::Value;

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

// import types (SimpleNamespace mapped)

// import pathlib (mapped)

// typing import (Any) (erased)

pub use crate::core::store_flush::DirtyFlushMixin;

// project import `core.support` resolved via crate::

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.hub.game_restore"))
}

pub const GAME_IDS: (
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
) = (
    "shogi",
    "chess",
    "othello",
    "daifugo",
    "babanuki",
    "shinkei",
    "shiritori",
    "uno",
    "wordle",
    "gomoku",
    "connect4",
    "jinrou",
    "trpg",
);

pub const FLUSH_EVERY_EVENTS: i64 = 5;

pub const FLUSH_INTERVAL_SECONDS: f64 = 10.0;

pub fn default_path() -> PathBuf {
    std::path::PathBuf::from({
        let __v = (std::env::var(&"GAME_RESTORE_DATA_PATH").ok()).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            __v.unwrap()
        } else {
            _DEFAULT_PATH
        }
    })
}

pub fn _empty_data() -> Value {
    serde_json::Value::Object(
        {
            let __t = (GAME_IDS);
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
                __t.9.clone(),
                __t.10.clone(),
                __t.11.clone(),
                __t.12.clone(),
            ]
            .into_iter()
        }
        .map(|name| {
            (
                name.to_string(),
                (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
            )
        })
        .collect::<serde_json::Map<_, _>>(),
    )
}

// UNIMPLEMENTED: class GameRestoreStore: inheritance from DirtyFlushMixin is not supported in v1 (core/game/hub/game_restore.py:88:0)

pub fn __global__store() -> &'static std::sync::Mutex<Option<GameRestoreStore>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<GameRestoreStore>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn __data__store_lock() -> &'static std::sync::Arc<__XlateLock> {
    static DATA: std::sync::OnceLock<std::sync::Arc<__XlateLock>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLock::new())
}

pub fn get_store() -> GameRestoreStore {
    let __lock_0 = {
        let __l = (__data__store_lock()).clone();
        __l.acquire();
        __XlateLockGuard { lock: __l }
    };
    if __global__store().lock().unwrap().clone().is_none() {
        *__global__store().lock().unwrap() = Some(GameRestoreStore::new((), 5, 10.0));
    }
    return (__global__store().lock().unwrap().clone()).unwrap();
    drop(__lock_0);
}

pub fn reset_store(path: Option<PathBuf>) -> GameRestoreStore {
    let __lock_1 = {
        let __l = (__data__store_lock()).clone();
        __l.acquire();
        __XlateLockGuard { lock: __l }
    };
    *__global__store().lock().unwrap() = Some(GameRestoreStore::new(path, 5, 10.0));
    return (__global__store().lock().unwrap().clone()).unwrap();
    drop(__lock_1);
}

pub fn save_session(
    game_id: String,
    channel_id: i64,
    guild_id: Option<i64>,
    state: &Value,
) -> bool {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_3: Option<bool> = None;
        let mut __try_pend_4: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_2 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<bool> {
                let mut entry = serde_json::Value::Object(
                    vec![
                        (
                            ("game").to_string(),
                            serde_json::to_value(&(game_id)).unwrap(),
                        ),
                        (
                            ("channel_id").to_string(),
                            serde_json::to_value(&((channel_id) as i64)).unwrap(),
                        ),
                        (
                            ("guild_id").to_string(),
                            serde_json::to_value(
                                &(if guild_id.is_some() {
                                    serde_json::to_value(&((guild_id.unwrap()) as i64)).unwrap()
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
                            ("saved_at").to_string(),
                            serde_json::to_value(
                                &(std::time::SystemTime::now()
                                    .duration_since(std::time::UNIX_EPOCH)
                                    .unwrap()
                                    .as_secs_f64()),
                            )
                            .unwrap(),
                        ),
                        (("state").to_string(), (state.clone()).clone()),
                    ]
                    .into_iter()
                    .collect(),
                );
                let mut store = get_store();
                store.set_entry(game_id, ((channel_id) as i64), Some(entry));
                store.__base.maybe_flush();
                return Some(true);
                None
            }));
        match __try_res_2 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_3 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_5 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<bool> {
                                __data_logger().warning(&format!("game_restore: {} (channel {}) のスナップショット保存に失敗しました", game_id, channel_id));
                                return Some(false);
                                None
                            },
                        ));
                        match __h_res_5 {
                            Ok(__hr) => {
                                __try_ret_3 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_4 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_4 = Some(__payload);
                    }
                } else {
                    __try_pend_4 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_4 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_3 {
            return __v;
        }
    }
    unreachable!();
}

pub fn clear_session(game_id: String, channel_id: i64) -> bool {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_7: Option<bool> = None;
        let mut __try_pend_8: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_6 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<bool> {
                let mut store = get_store();
                store.set_entry(game_id, ((channel_id) as i64), { None });
                store.__base.maybe_flush();
                return Some(true);
                None
            }));
        match __try_res_6 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_7 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_9 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<bool> {
                                __data_logger().warning(&format!("game_restore: {} (channel {}) のスナップショット削除に失敗しました", game_id, channel_id));
                                return Some(false);
                                None
                            },
                        ));
                        match __h_res_9 {
                            Ok(__hr) => {
                                __try_ret_7 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_8 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_8 = Some(__payload);
                    }
                } else {
                    __try_pend_8 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_8 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_7 {
            return __v;
        }
    }
    unreachable!();
}

pub fn session_entries(game_id: String) -> HashMap<i64, Value> {
    let mut section: Value = serde_json::Value::Null;
    {
        __xlate_install_exc_hook();
        let mut __try_ret_11: Option<HashMap<i64, Value>> = None;
        let mut __try_pend_12: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_10 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            || -> Option<HashMap<i64, Value>> {
                section = get_store().section(game_id);
                None
            },
        ));
        match __try_res_10 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_11 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_13 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<HashMap<i64, Value>> {
                                __data_logger().debug(&format!(
                                    "game_restore: {} のスナップショット読み込みに失敗しました",
                                    game_id
                                ));
                                return Some(HashMap::new());
                                None
                            },
                        ));
                        match __h_res_13 {
                            Ok(__hr) => {
                                __try_ret_11 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_12 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_12 = Some(__payload);
                    }
                } else {
                    __try_pend_12 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_12 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_11 {
            return __v;
        }
    }
    let mut entries: HashMap<i64, Value> = HashMap::new();
    for (key, value) in section.as_object().unwrap().iter() {
        if !(value.is_object()) {
            continue;
        }
        let mut channel_id: i64 = 0i64;
        {
            __xlate_install_exc_hook();
            let mut __try_ret_16: Option<HashMap<i64, Value>> = None;
            let mut __try_pend_17: Option<Box<dyn std::any::Any + Send>> = None;
            let mut __try_jump_14: u8 = 0;
            let __try_res_15 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<HashMap<i64, Value>> {
                    channel_id = __xlate_parse_int(key);
                    None
                },
            ));
            match __try_res_15 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_16 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                            let __h_res_18 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<HashMap<i64, Value>> {
                                    {
                                        __try_jump_14 = 2;
                                        return None;
                                    }
                                    None
                                }),
                            );
                            match __h_res_18 {
                                Ok(__hr) => {
                                    __try_ret_16 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_17 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_17 = Some(__payload);
                        }
                    } else {
                        __try_pend_17 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_17 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_16 {
                return __v;
            }
            if __try_jump_14 == 1 {
                break;
            } else if __try_jump_14 == 2 {
                continue;
            }
        }
        entries.insert(channel_id, (value).clone());
    }
    entries
}

pub fn flush_store() -> bool {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_20: Option<bool> = None;
        let mut __try_pend_21: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_19 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<bool> {
                return Some(get_store().flush());
                None
            }));
        match __try_res_19 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_20 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_22 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<bool> {
                                __data_logger().warning(&format!(
                                    "{}",
                                    "game_restore: スナップショットの保存に失敗しました"
                                ));
                                return Some(false);
                                None
                            },
                        ));
                        match __h_res_22 {
                            Ok(__hr) => {
                                __try_ret_20 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_21 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_21 = Some(__payload);
                    }
                } else {
                    __try_pend_21 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_21 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_20 {
            return __v;
        }
    }
    unreachable!();
}

// UNIMPLEMENTED: function `member_ref` has unannotated parameter(s): member (core/game/hub/game_restore.py:283:0)

// UNIMPLEMENTED: function `resolve_member` has unannotated parameter(s): user_id (core/game/hub/game_restore.py:291:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _DEFAULT_PATH =
            crate::core::support::data_paths::data_path("game_restore.json".to_string());
        let mut _STRAY_PATH = crate::core::support::data_paths::stray_path(
            std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .join("game_restore.py"),
            "game_restore.json".to_string(),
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
