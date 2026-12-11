//! 逮捕（prison）の単一の置き場。
//!
//! 原典（パンBot）の prison を AGO の仕様に載せたもの。発生条件は
//! 原典に合わせ、ブロック範囲と期間はユーザーの定義（2026-11-06）に
//! 従う:
//!
//! - 逮捕時間は 30 分〜1 時間の帯に統一する（ユーザー指示 2026-11-06）。
//!   警棒の反撃と泥帽の失敗は 30 分、大警棒と大泥帽の失敗は 60 分
//!   （原典は警棒 5 分／泥帽 6 時間だったが、帯の指示で置き換えた）
//! - 逮捕中はマネージャンルの実行系アクションが一切できない（それ以外の
//!   機能は通常どおり）
//! - 脱獄（ユーザー検討を受けて Maxwell が設計、2026-11-06）: 逮捕中のみ
//!   マネーパネルから試みられる。10 分に 1 回まで、成功率 30% で成功すれば
//!   即時釈放、失敗すると残り時間が 10 分延びる（ただし逮捕開始から
//!   通算 60 分を超えない）
//!
//! 原典の prison_state はメモリ上の辞書で再起動で消えたが、AGO では
//! 再起動耐性の方針（「切れても死なない」）に合わせ JSON に永続化する。
//! 保存は core/general/circulation/steal.py と同じ流儀: 専用 JSON（既定 data/prison.json、
//! 環境変数 PRISON_DATA_PATH で変更可）にメモリ主体＋バッチフラッシュ
//! ＋原子差し替え。期限切れは読み取り時に lazy に解除する。
//!
//! ブロックの適用は二層: /general の dispatch 入口（マネージャンルの
//! 実行系アクション）と、各 cog の execute_* の先頭（マネーパネル経由や
//! パネル内ボタンなど dispatch を通らない実行も漏れないように）。
//! 表示専用（残高・ランキング・パネルを開くこと）は逮捕中でも可能。

fn __truediv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
    }
    a / b
}
fn __pymod_f64(__a: f64, __b: f64) -> f64 {
    if __b == 0.0 {
        __xlate_raise("ZeroDivisionError", "float modulo".to_string());
    }
    let __r = __a % __b;
    if __r != 0.0 && ((__r < 0.0) != (__b < 0.0)) {
        __r + __b
    } else {
        __r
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

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `copy` has no Rust mapping (core/game/hub/prison.py:31:0)

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// import random (mapped)

// import threading (mapped)

// import time (mapped)

// import datetime (mapped)

// import pathlib (mapped)

// typing import (Any) (erased)

pub use crate::core::store_flush::DirtyFlushMixin;

// project import `core.support` resolved via crate::

// UNIMPLEMENTED: project import `core.general.items.items` has unresolved symbol(s): JST (core/game/hub/prison.py:44:0)

pub const BATON_PRISON_MINUTES: i64 = 30;

pub const DAI_BATON_PRISON_MINUTES: i64 = 60;

pub const MUD_HAT_PRISON_MINUTES: i64 = 30;

pub const DAI_MUD_HAT_PRISON_MINUTES: i64 = 60;

pub const MAX_PRISON_MINUTES: i64 = 60;

pub const JAILBREAK_INTERVAL_MINUTES: i64 = 10;

pub const JAILBREAK_SUCCESS_RATE: f64 = 0.3;

pub const JAILBREAK_FAIL_EXTRA_MINUTES: i64 = 10;

pub const FLUSH_EVERY_EVENTS: i64 = 20;

pub const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

// UNIMPLEMENTED: function _empty_state: return type annotation has no Rust equivalent in v1 (core/game/hub/prison.py:85:0)

// UNIMPLEMENTED: function `_clean_state` has unannotated parameter(s): raw (core/game/hub/prison.py:89:0)

pub fn default_path() -> Path {
    std::path::PathBuf::from(std::env::var(&"PRISON_DATA_PATH").ok() || _DEFAULT_PATH)
}

// UNIMPLEMENTED: class PrisonStore: inheritance from DirtyFlushMixin is not supported in v1 (core/game/hub/prison.py:122:0)

pub fn shared_store() -> PrisonStore {
    // UNIMPLEMENTED: statement Global is not supported in v1 (core/game/hub/prison.py:334:4)
    if _shared_store.is_none() {
        // UNIMPLEMENTED: `with` context manager is unsupported (core/game/hub/prison.py:336:8)
    }
    _shared_store
}

pub fn format_remaining(seconds: f64) -> String {
    seconds = (0.0).max((seconds as f64));
    if seconds < 60.0 {
        return "1分未満".to_string();
    }
    let mut minutes = (__truediv(seconds, 60.0).floor() as i64)
        + (if (__pymod_f64(seconds, 60.0) != 0.0) {
            1
        } else {
            0
        });
    if minutes >= 60 {
        return todo!("UNIMPLEMENTED: f-string format specifiers are not supported in v1");
    }
    format!("約{}分", minutes)
}

// UNIMPLEMENTED: function `block_message` has unannotated parameter(s): now (core/game/hub/prison.py:353:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut logger = __XlateLogger::new("core.game.hub.prison");
        let mut _DEFAULT_PATH =
            crate::core::support::data_paths::data_path("prison.json".to_string());
        let mut _STRAY_PATH = data_paths.stray_path(
            std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .join("prison.py"),
            "prison.json",
        );
        let mut _shared_store: Option<PrisonStore> = ();
        let mut _shared_lock = __XlateLock::new();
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
