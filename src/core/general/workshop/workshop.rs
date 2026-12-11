//! 工房（加工機・委託加工・連続稼働ストリーク）の単一の置き場。
//!
//! パンBot 資産移植 Phase 3（構成案 第3.5層）。原典の焼き釜が持っていた
//! 「時間で進む定期タスク」を、パンのテーマを外して AGO の合成素材の
//! 供給源として組み直したもの。
//!
//! 形: コインで加工機を買う → 時間経過で合成素材が生産される →
//! claim で受け取る（lazy 決済。ユーザー別常駐タスクも経過通知も無し）。
//! 生産物はコインではなく素材に限定する（コインを直接湧かせない）。
//! 加工機は原典の焼き釜と同じ使い捨てで、寿命（決済サイクル数）を
//! 使い切ると消える。価格は寿命までの総生産 EV のおよそ半分に置き、
//! 回し切れば元が取れて利益が残るようにしてある。
//!
//! 保存は core/general/items/items.py と同じ流儀: 専用 JSON（既定 data/workshop.json、
//! 環境変数 WORKSHOP_DATA_PATH で変更可）にメモリ主体＋バッチフラッシュ
//! ＋原子差し替え。アイテムの実増減は ItemStore 経由でのみ行う。
//! コインの実移動（加工機の購入）は呼び出し側（cogs/workshop.py）が
//! wallet の安全な経路で行う。

use std::path::PathBuf;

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
        "ArgumentError" | "ArgumentTypeError" => Some("Exception"),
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
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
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

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `copy` has no Rust mapping (core/general/workshop/workshop.py:23:0)

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// import random (mapped)

// import threading (mapped)

// import time (mapped)

// import datetime (mapped)

// import pathlib (mapped)

// typing import (Any) (erased)

// project import `core.general.workshop` resolved via crate::

pub use crate::core::general::items::items::ItemError;
// UNIMPLEMENTED: project import `core.general.items.items` has unresolved symbol(s): ITEM_DEFS, JST, ItemStore (core/general/workshop/workshop.py:35:0)

pub use crate::core::store_flush::DirtyFlushMixin;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.general.workshop.workshop"))
}

pub const COMMISSION_HOURS: f64 = 2.0;

pub const COMMISSION_RARE_BOOST: f64 = 2.0;

pub const STREAK_BONUS_PER_DAY: f64 = 0.05;

pub const STREAK_BONUS_CAP: f64 = 0.25;

pub const STREAK_GRACE_DAYS: i64 = 1;

pub const FLUSH_EVERY_EVENTS: i64 = 20;

pub const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

pub fn _material_value(item_id: String) -> f64 {
    let mut definition = ITEM_DEFS[item_id];
    (definition["sell_price"] as f64)
}

pub fn production_expected_value(tier_id: String) -> f64 {
    let mut tier = MACHINE_TIERS[tier_id];
    let mut total_weight = tier["production"]
        .into_iter()
        .map(|(_item, weight)| weight)
        .sum::<i64>();
    let mut normal_ev = tier["production"]
        .into_iter()
        .map(|(item_id, weight)| {
            __truediv((weight as f64), (total_weight as f64)) * _material_value(item_id)
        })
        .sum::<i64>();
    let mut rare_rate = (tier["rare_rate"] as f64);
    (1.0 - rare_rate) * (normal_ev as f64) + rare_rate * _material_value(tier["rare_item"])
}

pub fn lifetime_expected_value(tier_id: String) -> f64 {
    let mut tier = MACHINE_TIERS[tier_id];
    production_expected_value(tier_id) * ((tier["lifespan_cycles"] as i64) as f64)
}

pub fn lifetime_days(tier_id: String) -> f64 {
    let mut tier = MACHINE_TIERS[tier_id];
    __truediv(
        (((tier["lifespan_cycles"] as i64) as f64) * (tier["cycle_hours"] as f64) as f64),
        24.0,
    )
}

pub fn streak_bonus_rate(streak_days: i64) -> f64 {
    if streak_days <= 1 {
        return 0.0;
    }
    std::cmp::min(
        (streak_days - 1 as f64) * STREAK_BONUS_PER_DAY,
        STREAK_BONUS_CAP,
    )
}

// UNIMPLEMENTED: function _empty_state: return type annotation has no Rust equivalent in v1 (core/general/workshop/workshop.py:144:0)

// UNIMPLEMENTED: function `_clean_state` has unannotated parameter(s): raw (core/general/workshop/workshop.py:148:0)

pub fn __data__DEFAULT_PATH() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .join("data")
            .join("workshop.json")
    })
}

pub fn default_path() -> PathBuf {
    std::path::PathBuf::from({
        let __v = (std::env::var(&"WORKSHOP_DATA_PATH").ok()).clone();
        if __v.is_some() {
            __v
        } else {
            __data__DEFAULT_PATH()
        }
    })
}

// UNIMPLEMENTED: class WorkshopStore: inheritance from DirtyFlushMixin is not supported in v1 (core/general/workshop/workshop.py:209:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // UNIMPLEMENTED: annotated assignment `MACHINE_TIERS` has an unsupported type annotation (core/general/workshop/workshop.py:52:0)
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
