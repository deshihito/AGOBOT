//! アゴトークン市場（為替レート＋市場プール＋売買）の単一の置き場。
//!
//! パンBot 資産移植 Phase 1。元の数理（ランダムウォーク＋トレンド＋ニュース＋
//! 移動平均からの反発）は採るが、そのままでは乗算型ランダムウォークの分散が
//! 時間とともに増え続け、90日でインフレ／デフレのどちらかにほぼ確実に発散する
//! （モンテカルロ 90日×100試行で 98/100 が 10倍超または 1/10 未満。
//! 検証スクリプトは goals/ago-bot/hidden_files/fx_sim_*.py）。
//! そのため時刻駆動 tick・バンド反発・clamp・絶対バンド・プール裏付けで
//! 暴走しない形に再仕様した（同条件の検証で暴走 0/100、最悪でも 64〜167）。
//!
//! 設計の要点:
//! - レートは tick（5分ごと）でのみ進む。参照系（残高・レート表示）は副作用なし。
//! - トークンの総量は固定で、全量が初期状態では市場プールにある。
//!   売買はプールとの交換のみで、新規発行（mint）の経路はこのモジュールに無い。
//! - AGO コインの増減そのものはここでは行わない（cogs/wallet.py の安全な
//!   残高更新経路に委ねる）。ここで数えるのはプール側の残高と消却量で、
//!   「ユーザ残高＋プール＋消却」の保存則が常に成り立つよう売買を組み立てる。
//! - 保存は core/support/usage_stats/usage_stats.py と同じ流儀: 専用 JSON（既定 data/market.json、
//!   環境変数 MARKET_DATA_PATH で変更可）に、メモリ主体＋バッチフラッシュ。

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
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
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

// UNIMPLEMENTED: import `copy` has no Rust mapping (core/general/market/market.py:24:0)

// import json (mapped)

// import logging (mapped)

// import math (mapped)

// import os (mapped)

// import random (mapped)

// import threading (mapped)

// import time (mapped)

// import datetime (mapped)

// import pathlib (mapped)

// typing import (Any) (erased)

pub use crate::core::store_flush::DirtyFlushMixin;

// project import `core.support` resolved via crate::

pub const TOKEN_NAME: &str = "アゴトークン";

pub const COIN_NAME: &str = "AGO";

pub const ANCHOR_RATE: f64 = 100.0;

pub const RATE_MIN: f64 = 10.0;

pub const RATE_MAX: f64 = 1000.0;

pub const TICK_SECONDS: i64 = 300;

pub const SIGMA: f64 = 0.003;

pub const TREND_SWITCH_P: f64 = 0.005;

pub const TREND_MAX: f64 = 0.001;

pub const NEWS_P: f64 = 0.003;

pub const NEWS_SD: f64 = 0.03;

pub const NEWS_POSITIVE: (&str, &str, &str) = (
    "アゴの目撃情報が急増している",
    "大口の買い注文が市場に入った",
    "アゴトークンの保有者が過去最多を更新",
);

pub const NEWS_NEGATIVE: (&str, &str, &str) = (
    "アゴの目撃情報がぱったり途絶えた",
    "大口の売り注文が市場に入った",
    "市場全体に様子見ムードが広がった",
);

pub const IMPACT_COEF: f64 = 0.003;

pub const IMPACT_SCALE_AGA: f64 = 50000.0;

pub const BAND_K_BASE: f64 = 0.02;

pub const BAND_K_EXTRA: f64 = 0.08;

pub const TICK_CLAMP: f64 = 0.015;

pub const DAY_PULLBACK: f64 = 0.05;

pub const FEE_RATE: f64 = 0.01;

pub const FEE_BURN_SHARE: f64 = 0.5;

pub const TOTAL_TOKEN_SUPPLY: f64 = 1000000.0;

pub const POOL_SEED_AGA: i64 = 1000000;

pub const MIN_TRADE_AGA: i64 = 10;

pub const TRADE_CAP_POOL_RATIO: f64 = 0.01;

pub const BREAKER_1H_CHANGE: f64 = 0.1;

pub const BREAKER_HALT_SECONDS: i64 = 3600;

pub const POOL_MIN_RATIO: f64 = 0.05;

pub const HISTORY_KEEP: i64 = 2016;

pub const FLUSH_EVERY_EVENTS: i64 = 20;

pub const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

pub fn default_path() -> Path {
    std::path::PathBuf::from(os.environ.get("MARKET_DATA_PATH") || _DEFAULT_PATH)
}

pub fn quantize_tokens(amount: f64) -> f64 {
    __truediv(
        ((((amount as f64) * 100.0 as f64).floor() as i64) as f64),
        100.0,
    )
}

// UNIMPLEMENTED: class TradeError: inheritance from Exception is not supported in v1 (core/general/market/market.py:136:0)

// UNIMPLEMENTED: function `_empty_state` has unannotated parameter(s): now (core/general/market/market.py:140:0)

// UNIMPLEMENTED: function `_clean_state` has unannotated parameter(s): raw, now (core/general/market/market.py:159:0)

// UNIMPLEMENTED: class MarketStore: inheritance from DirtyFlushMixin is not supported in v1 (core/general/market/market.py:202:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/market/market.py:524:0)

pub fn moving_average(values: Vec<f64>, window: i64) -> Vec<Option<f64>> {
    let mut result: Vec<Option<f64>> = vec![];
    for i in 0..(values.len() as i64) {
        if i + 1 < window {
            result.push(());
        } else {
            result.push(__truediv(
                (__xlate_index(
                    &values,
                    todo!("UNIMPLEMENTED: expression Slice is not supported in v1") as i64,
                )
                .into_iter()
                .sum::<i64>() as f64),
                (window as f64),
            ));
        }
    }
    result
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut logger = __XlateLogger::new("core.general.market.market");
        let mut JST = timezone(timedelta());
        let mut DAY_SOFT_CAP_LOG = (1.1 as f64).ln();
        let mut _DEFAULT_PATH =
            crate::core::support::data_paths::data_path("market.json".to_string());
        let mut _STRAY_PATH = data_paths.stray_path(
            std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .join("market.py"),
            "market.json",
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
