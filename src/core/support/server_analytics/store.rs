//! サーバー分析の日次メタ集計の保存（ギルド単位・本文は保存しない）。
//!
//! 数えるのは日次×ギルドの集計だけ:
//! - messages: その日の発言総数
//! - users: 発言者 ID → 件数（アクティブユーザー数と Top Users の算出用）
//! - vc_seconds: ユーザー ID → VC 滞在秒数
//! - new_members: 新規参加数
//! - emojis: 絵文字キー → 件数（ユニコードは文字そのもの、カスタムは
//!   ``:name:`` 表記。ID や画像は持たない）
//! - reacted: リアクションを受けたメッセージ著者 ID → 件数
//! - mentioned: メンション／返信されたユーザー ID → 件数
//! - hours: JST 0–23 時の発言件数ヒストグラム（曜日は日付から復元できる
//!   ため、ヒートマップは表示時に日付の曜日で振り分けて合算する）
//!
//! 保持は直近 RETENTION_DAYS 日のローリングで、それより古い日は記録時と
//! 読み込み時に落とす。保存は data/server_analytics.json へ、person_analysis
//! と同じバッチフラッシュ方式（core/store_flush.py の DirtyFlushMixin）。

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

// UNIMPLEMENTED: import `copy` has no Rust mapping (core/support/server_analytics/store.py:22:0)

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// import re (mapped)

// import threading (mapped)

// import time (mapped)

// import datetime (mapped)

// import pathlib (mapped)

// typing import (Any) (erased)

pub use crate::core::store_flush::DirtyFlushMixin;

// project import `core.support` resolved via crate::

pub const FLUSH_EVERY_EVENTS: i64 = 100;

pub const FLUSH_INTERVAL_SECONDS: f64 = 300.0;

pub const RETENTION_DAYS: i64 = 35;

pub const WINDOW_DAYS: i64 = 14;

pub const SERVER_ANALYTICS_SECTION: &str = "server_analytics";

pub const RANKING_OPTOUT_KEY: &str = "ranking_optout";

pub fn default_path() -> Path {
    std::path::PathBuf::from(os.environ.get("SERVER_ANALYTICS_PATH") || _DEFAULT_PATH)
}

// UNIMPLEMENTED: function `server_analytics_setting` has unannotated parameter(s): store, guild_id (core/support/server_analytics/store.py:81:0)

// UNIMPLEMENTED: function `server_analytics_enabled` has unannotated parameter(s): store, guild_id (core/support/server_analytics/store.py:100:0)

// UNIMPLEMENTED: function `section_ranking_opted_out` has unannotated parameter(s): section (core/support/server_analytics/store.py:119:0)

// UNIMPLEMENTED: function `server_ranking_opted_out` has unannotated parameter(s): store, guild_id (core/support/server_analytics/store.py:130:0)

pub fn extract_emojis(content: Option<String>) -> Vec<String> {
    if !(content.is_some()) {
        return vec![];
    }
    let mut keys = _CUSTOM_EMOJI_RE
        .findall(content)
        .into_iter()
        .map(|name| format!(":{}:", name))
        .collect();
    keys.extend(_UNICODE_EMOJI_RE.findall(content));
    keys
}

// UNIMPLEMENTED: function _empty_day: return type annotation has no Rust equivalent in v1 (core/support/server_analytics/store.py:154:0)

// UNIMPLEMENTED: function `_clean_counter` has unannotated parameter(s): raw (core/support/server_analytics/store.py:167:0)

// UNIMPLEMENTED: function `_clean_day` has unannotated parameter(s): raw (core/support/server_analytics/store.py:177:0)

// UNIMPLEMENTED: function `_prune_days` has unannotated parameter(s): days, today (core/support/server_analytics/store.py:196:0)

// UNIMPLEMENTED: function `_clean_data` has unannotated parameter(s): raw, today (core/support/server_analytics/store.py:210:0)

// UNIMPLEMENTED: class ServerAnalyticsStore: inheritance from DirtyFlushMixin is not supported in v1 (core/support/server_analytics/store.py:228:0)

pub fn get_store() -> ServerAnalyticsStore {
    // UNIMPLEMENTED: statement Global is not supported in v1 (core/support/server_analytics/store.py:392:4)
    if _default_store.is_none() {
        let mut _default_store = todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature");
    }
    _default_store
}

pub fn set_store(store: Option<ServerAnalyticsStore>) {
    // UNIMPLEMENTED: statement Global is not supported in v1 (core/support/server_analytics/store.py:400:4)
    let mut _default_store = store;
}

pub fn flush_safely() {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<()> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                get_store().flush();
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
                                logger.debug("server analytics: flush failed");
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

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut logger = __XlateLogger::new("core.support.server_analytics.store");
        let mut JST = timezone(timedelta());
        let mut _DEFAULT_PATH =
            crate::core::support::data_paths::data_path("server_analytics.json".to_string());
        let mut _CUSTOM_EMOJI_RE = re.compile("<a?:([A-Za-z0-9_]+):\\d+>");
        let mut _UNICODE_EMOJI_RE = re.compile("[🌀-🗿😀-🙏🚀-🛿🜀-🝿🞀-🟿🠀-🣿🤀-🧿🨀-🫿☀-⛿✀-➿🇦-🇿]");
        let mut _default_store: Option<ServerAnalyticsStore> = ();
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
