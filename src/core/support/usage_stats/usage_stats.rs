//! 管理者向けの利用統計（総量カウンタ）。
//!
//! ユーザ個人単位の利用履歴（core/general/action_usage.py、仕様書 D-2）とは別物で、
//! こちらは「Bot 全体で何がどれだけ使われたか」の総量だけを持つ。
//! ユーザ単位の内訳は保持しない・表示しない。
//!
//! 集計対象:
//! - コマンド呼び出し（usage_stats のリスナが記録する。
//!   プレフィックスは ``!名前``、スラッシュは ``/名前`` をキーにする）
//! - アクション実行（パネル／ショートカット／/quick／AI tools が通る
//!   4 つの dispatch 入口から、action_usage の記録と並べて記録する。
//!   キーは action id（``root:action``）
//!
//! 保存は専用 JSON（既定 ``data/usage_stats.json``、環境変数
//! ``USAGE_STATS_PATH`` で変更可）。毎回は書かず、メモリ上で数えて
//! 一定件数ごと／一定時間ごとにまとめて書き出す（監査 #3 の方針）。
//! 記録の失敗で本体機能を壊さないよう、``*_safely`` 系は例外を握る。

use std::collections::HashMap;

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
        std::panic::set_hook(Box::new(move |info| {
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
        if target == "BaseException" {
            return true;
        }
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.as_str();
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
        if lvl >= self.eff_level() {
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
}

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `copy` has no Rust mapping (core/support/usage_stats/usage_stats.py:21:0)

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// import threading (mapped)

// import time (mapped)

// import datetime (mapped)

// import pathlib (mapped)

// typing import (Any) (erased)

// project import `core.support` resolved via crate::

pub const DAILY_KEEP_DAYS: i64 = 7;

pub const HOURLY_KEEP_HOURS: i64 = 48;

pub const FLUSH_EVERY_EVENTS: i64 = 100;

pub const FLUSH_INTERVAL_SECONDS: f64 = 300.0;

pub fn default_path() -> Path {
    std::path::PathBuf::from(os.environ.get("USAGE_STATS_PATH") || _DEFAULT_PATH)
}

// UNIMPLEMENTED: function `_today_key` has unannotated parameter(s): now (core/support/usage_stats/usage_stats.py:52:0)

// UNIMPLEMENTED: function `_empty_data` has unannotated parameter(s): now (core/support/usage_stats/usage_stats.py:56:0)

// UNIMPLEMENTED: function `_clean_counts` has unannotated parameter(s): raw (core/support/usage_stats/usage_stats.py:66:0)

// UNIMPLEMENTED: function `_clean_hourly` has unannotated parameter(s): raw (core/support/usage_stats/usage_stats.py:76:0)

// UNIMPLEMENTED: function `_clean_daily` has unannotated parameter(s): raw (core/support/usage_stats/usage_stats.py:89:0)

// UNIMPLEMENTED: class UsageStatsStore: field `_path` has no usable type annotation (from the __init__ parameter) (core/support/usage_stats/usage_stats.py:102:0)

pub fn top_items(counts: HashMap<String, i64>, limit: i64) -> Vec<(String, i64)> {
    {
        let mut __v = counts.items().clone();
        __v.sort();
        __v
    }
    [todo!(
        "UNIMPLEMENTED: expression Slice is not supported in v1"
    )]
}

pub fn share_percent(count: i64, total: i64) -> f64 {
    if total <= 0 {
        return 0.0;
    }
    __truediv(((count as f64) * 100.0 as f64), (total as f64))
}

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/support/usage_stats/usage_stats.py:226:0)

pub fn get_store() -> UsageStatsStore {
    // UNIMPLEMENTED: statement Global is not supported in v1 (core/support/usage_stats/usage_stats.py:255:4)
    if _default_store.is_none() {
        let mut _default_store = todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature");
    }
    _default_store
}

pub fn record_command_safely(name: String) {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<()> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                get_store().record_command(name);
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
                            || -> Option<()> {
                                logger.debug("usage stats: command record failed: %s", name);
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
            return;
        }
    }
}

pub fn record_action_safely(action_id: String) {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_5: Option<()> = None;
        let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_4 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                get_store().record_action(action_id);
                None
            }));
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
                        let __h_res_7 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<()> {
                                logger.debug("usage stats: action record failed: %s", action_id);
                                None
                            },
                        ));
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
            return;
        }
    }
}

pub fn flush_safely() {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_9: Option<()> = None;
        let mut __try_pend_10: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_8 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                get_store().flush();
                None
            }));
        match __try_res_8 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_9 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_11 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<()> {
                                logger.debug("usage stats: flush failed");
                                None
                            },
                        ));
                        match __h_res_11 {
                            Ok(__hr) => {
                                __try_ret_9 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_10 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_10 = Some(__payload);
                    }
                } else {
                    __try_pend_10 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_10 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_9 {
            return;
        }
    }
}

pub fn reset_safely() {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_13: Option<()> = None;
        let mut __try_pend_14: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_12 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                get_store().reset();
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
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_15 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<()> {
                                logger.debug("usage stats: reset failed");
                                None
                            },
                        ));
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
            return;
        }
    }
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut logger = __XlateLogger::new("core.support.usage_stats.usage_stats");
        let mut JST = timezone(timedelta());
        let mut _DEFAULT_PATH =
            crate::core::support::data_paths::data_path("usage_stats.json".to_string());
        let mut _STRAY_PATH = data_paths.stray_path(
            std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .join("usage_stats.py"),
            "usage_stats.json",
        );
        let mut _default_store: Option<UsageStatsStore> = ();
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
