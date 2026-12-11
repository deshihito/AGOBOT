//! Poll panel with persistent vote select and close button.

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
    fn exception(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
}
fn __xlate_round_f64(__v: f64, __ndigits: Option<i64>) -> f64 {
    // Python round(): ties to even on the exact binary value.
    match __ndigits {
        None => {
            let __f = __v.floor();
            let __diff = __v - __f;
            if __diff < 0.5 {
                __f
            } else if __diff > 0.5 {
                __f + 1.0
            } else if (__f % 2.0).abs() == 0.0 {
                __f
            } else {
                __f + 1.0
            }
        }
        Some(__n) => {
            let __p = 10f64.powi(__n as i32);
            __xlate_round_f64(__v * __p, None) / __p
        }
    }
}
fn __xlate_divmod_i64(__a: i64, __b: i64) -> (i64, i64) {
    if __b == 0 {
        __xlate_raise(
            "ZeroDivisionError",
            "integer division or modulo by zero".to_string(),
        );
    }
    let __q = __floordiv(__a, __b);
    (__q, __a - __q * __b)
}
fn __xlate_ord(__s: &str) -> i64 {
    let mut __chars = __s.chars();
    match (__chars.next(), __chars.next()) {
        (Some(__c), None) => __c as i64,
        _ => __xlate_raise(
            "TypeError",
            format!(
                "ord() expected a character, but string of length {} found",
                __s.chars().count()
            ),
        ),
    }
}
fn __xlate_chr(__n: i64) -> String {
    match if (0..0x110000).contains(&__n) {
        char::from_u32(__n as u32)
    } else {
        None
    } {
        Some(__c) => __c.to_string(),
        None => __xlate_raise("ValueError", "chr() arg not in range(0x110000)".to_string()),
    }
}

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import logging (mapped)

// import time (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/server_assist/features/polls.py:9:0)

pub use crate::core::support::server_assist::Feature;
// UNIMPLEMENTED: project import `core.support.server_assist` has unresolved symbol(s): register_persistent_views, get_settings, update_settings, has_manage_permission (core/support/server_assist/features/polls.py:11:0)

pub use crate::core::support::server_assist::ui::notice_line;
// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistFeatureView, channel_label (core/support/server_assist/features/polls.py:12:0)

// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistChannelSelect, AssistToggleButton, required_field (core/support/server_assist/features/polls.py:13:0)

pub use crate::core::support::messages::ASSIST_MANAGE_REQUIRED;

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (core/support/server_assist/features/polls.py:15:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.server_assist.features.polls"))
}

pub const KEY: &str = "polls";

pub const MAX_OPTIONS: i64 = 10;

pub const MAX_VOTERS_PER_OPTION: i64 = 2000;

pub const CREATE_COOLDOWN: f64 = 60.0;

pub const VOTE_COOLDOWN: f64 = 2.0;

pub const REFRESH_COOLDOWN: f64 = 2.0;

pub fn __global__entries() -> &'static std::sync::Mutex<Option<KVStore>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<KVStore>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn __global__cache() -> &'static std::sync::Mutex<()> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn __data__last_create() -> &'static HashMap<(i64, i64), f64> {
    static DATA: std::sync::OnceLock<HashMap<(i64, i64), f64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

pub fn __data__last_vote() -> &'static HashMap<(i64, i64), f64> {
    static DATA: std::sync::OnceLock<HashMap<(i64, i64), f64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

pub fn __data__last_refresh() -> &'static HashMap<i64, f64> {
    static DATA: std::sync::OnceLock<HashMap<i64, f64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

pub fn reset_cache() {
    *__global__entries().lock().unwrap() = None;
    *__global__cache().lock().unwrap() = None;
    _locks.clear();
    __data__last_create().clear();
    __data__last_vote().clear();
    __data__last_refresh().clear();
}

pub fn _store() -> KVStore {
    if __global__entries().lock().unwrap().clone().is_none() {
        *__global__entries().lock().unwrap() = Some(KVStore("server_assist_polls"));
    }
    __global__entries().lock().unwrap().clone().unwrap()
}

// UNIMPLEMENTED: function _cache_data: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/polls.py:60:0)

// UNIMPLEMENTED: function `_put_entry` has unannotated parameter(s): entry (core/support/server_assist/features/polls.py:67:0)

// UNIMPLEMENTED: function _lock: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/polls.py:75:0)

// UNIMPLEMENTED: function settings: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/polls.py:79:0)

// UNIMPLEMENTED: function build_panel_embed: return type annotation has no Rust equivalent in v1 (core/support/server_assist/features/polls.py:93:0)

// UNIMPLEMENTED: function `_normalized_votes` has unannotated parameter(s): entry (core/support/server_assist/features/polls.py:104:0)

pub fn _bar(count: i64, maximum: i64) -> String {
    if maximum <= 0 {
        return "".to_string();
    }
    let mut filled = if (count != 0) {
        __xlate_round_f64(__truediv((count as f64), (maximum as f64)) * 10.0, None) as i64
    } else {
        0
    };
    filled = std::cmp::max(0, std::cmp::min(10, filled));
    format!("{}{}", "█" * filled, "░" * (10 - filled))
}

// UNIMPLEMENTED: function `build_embed` has unannotated parameter(s): entry (core/support/server_assist/features/polls.py:123:0)

// UNIMPLEMENTED: class PollPanelView: inheritance from discord.ui.View is not supported in v1 (core/support/server_assist/features/polls.py:151:0)

// UNIMPLEMENTED: class PollVoteSelect: inheritance from discord.ui.Select is not supported in v1 (core/support/server_assist/features/polls.py:162:0)

// UNIMPLEMENTED: class PollCloseButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/polls.py:191:0)

// UNIMPLEMENTED: class PollRefreshButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/polls.py:203:0)

// UNIMPLEMENTED: class PollVoteView: inheritance from discord.ui.View is not supported in v1 (core/support/server_assist/features/polls.py:215:0)

// UNIMPLEMENTED: function `register_views` has unannotated parameter(s): cog (core/support/server_assist/features/polls.py:224:0)

// UNIMPLEMENTED: class PollCreateModal: inheritance from discord.ui.Modal is not supported in v1 (core/support/server_assist/features/polls.py:228:0)

// UNIMPLEMENTED: function `handle_create` has unannotated parameter(s): cog, interaction (core/support/server_assist/features/polls.py:303:0)

// UNIMPLEMENTED: function `handle_vote` has unannotated parameter(s): cog, interaction (core/support/server_assist/features/polls.py:312:0)

// UNIMPLEMENTED: function `handle_close` has unannotated parameter(s): cog, interaction (core/support/server_assist/features/polls.py:376:0)

// UNIMPLEMENTED: function `handle_refresh` has unannotated parameter(s): cog, interaction (core/support/server_assist/features/polls.py:413:0)

// UNIMPLEMENTED: class PollMultipleButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/polls.py:438:0)

// UNIMPLEMENTED: class PollPanelButton: inheritance from discord.ui.Button is not supported in v1 (core/support/server_assist/features/polls.py:459:0)

// UNIMPLEMENTED: class PollSettingsView: inheritance from AssistFeatureView is not supported in v1 (core/support/server_assist/features/polls.py:481:0)

// UNIMPLEMENTED: function `build_view` has unannotated parameter(s): cog (core/support/server_assist/features/polls.py:509:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut FEATURE = Feature::new(
            KEY,
            "投票",
            "質問と選択肢から投票を作り、結果をその場で集計します。",
            70,
            "core.support.server_assist.features.polls".to_string(),
        );
        // UNIMPLEMENTED: annotated assignment `_locks` has an unsupported type annotation (core/support/server_assist/features/polls.py:37:0)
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
