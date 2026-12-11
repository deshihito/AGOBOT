//! サーバーごとの保存済み設定（以前は /setup で決めていたもの）。
//!
//! core/support/storage.py（Supabase の bot_kv、namespace "guild_settings"）に、サーバーごとに 1 件
//! ``{"<section>": {...}}`` の形で保存する。Supabase が使えないときはローカルの bot_kv.json に保存される。
//!
//! 読むときはメモリ上の写しから同期的に読む（``get``）。保存先からの読み直しは、最初に必要になったときと、
//! 前回の読み直しから ``RELOAD_INTERVAL`` 秒が過ぎたときに ``await ensure_loaded()`` で行う。
//! Web ダッシュボードから書き換えた設定も、この再読込で遅くとも間隔分だけ遅れて届く。
//! 保存（``update``）のときは間隔を待たず、そのギルドの最新を読み直してから変更を重ねる。
//! 古い写しを丸ごと書き戻して Web 側の保存を巻き戻さないため。
//!
//!     store = get_store()
//!     await store.ensure_loaded()
//!     store.get(guild_id, "auth")                 # -> {"role_id": ..., ...}
//!     await store.update(guild_id, "auth", role_id=123)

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

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// UNIMPLEMENTED: import `copy` has no Rust mapping (core/support/guild_settings.py:20:0)

// import logging (mapped)

// import time (mapped)

// typing import (Any, Optional) (erased)

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (core/support/guild_settings.py:25:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.guild_settings"))
}

pub const NAMESPACE: &str = "guild_settings";

pub const RELOAD_INTERVAL: f64 = 60.0;

// UNIMPLEMENTED: class GuildSettings: field `kv` has no usable type annotation (from the __init__ parameter) (core/support/guild_settings.py:35:0)

pub fn __global__store() -> &'static std::sync::Mutex<Option<GuildSettings>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<GuildSettings>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn get_store() -> GuildSettings {
    if __global__store().lock().unwrap().clone().is_none() {
        *__global__store().lock().unwrap() = Some(GuildSettings::new(None));
    }
    __global__store().lock().unwrap().clone().unwrap()
}

pub fn set_store(store: Option<GuildSettings>) {
    *__global__store().lock().unwrap() = store;
}

pub const AUTOPLAY_SECTION: &str = "autoplay";

pub const AUTOPLAY_DEFAULTS: &[(&str, bool)] = &[("enabled", true)];

pub fn autoplay_enabled(guild_id: Option<i64>) -> bool {
    if guild_id.is_none() {
        return AUTOPLAY_DEFAULTS
            .iter()
            .find(|(__k, _)| *__k == "enabled")
            .map(|(_, __v)| *__v)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "enabled")));
    }
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (raw) escape into enclosing scope (core/support/guild_settings.py:171:4)
    let mut value = raw.get("enabled");
    if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
        value
    } else {
        AUTOPLAY_DEFAULTS
            .iter()
            .find(|(__k, _)| *__k == "enabled")
            .map(|(_, __v)| *__v)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "enabled")))
    }
}

pub const WEATHER_SECTION: &str = "weather";

pub fn __data_WEATHER_DEFAULTS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| serde_json::json!({ "default_area": (), "post_enabled": false, "post_channel_id": (), "post_time": (), "posted_date": () }))
}

// UNIMPLEMENTED: function weather_settings: return type annotation has no Rust equivalent in v1 (core/support/guild_settings.py:190:0)

// UNIMPLEMENTED: function `weather_post_due` has unannotated parameter(s): now (core/support/guild_settings.py:207:0)

pub const NEWS_SECTION: &str = "news";

pub fn __data_NEWS_DEFAULTS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| serde_json::json!({ "enabled": false, "channel_id": (), "feeds": vec!["top".to_string()], "seen": vec![], "custom_feeds": vec![], "custom_seen": vec![], "custom_seeded": vec![] }))
}

pub const NEWS_SEEN_LIMIT: i64 = 60;

pub const MAX_CUSTOM_FEEDS: i64 = 3;

// UNIMPLEMENTED: function news_settings: return type annotation has no Rust equivalent in v1 (core/support/guild_settings.py:246:0)

fn main() {}
