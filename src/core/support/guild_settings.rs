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

use std::collections::HashMap;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
fn __get_or(v: &serde_json::Value, k: &str, default: serde_json::Value) -> serde_json::Value {
    v.get(k).cloned().unwrap_or(default)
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
fn __xlate_slice_indices(
    __len: i64,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> Vec<usize> {
    let __step = __step.unwrap_or(1);
    if __step == 0 {
        __xlate_raise("ValueError", "slice step cannot be zero".to_string());
    }
    let (__lower, __upper) = if __step > 0 {
        (0i64, __len)
    } else {
        (-1i64, __len - 1)
    };
    let mut __start = match __lo {
        None => {
            if __step > 0 {
                __lower
            } else {
                __upper
            }
        }
        Some(mut __v) => {
            if __v < 0 {
                __v += __len;
                if __v < __lower {
                    __v = __lower;
                }
            } else if __v > __upper {
                __v = __upper;
            }
            __v
        }
    };
    let __stop = match __hi {
        None => {
            if __step > 0 {
                __upper
            } else {
                __lower
            }
        }
        Some(mut __v) => {
            if __v < 0 {
                __v += __len;
                if __v < __lower {
                    __v = __lower;
                }
            } else if __v > __upper {
                __v = __upper;
            }
            __v
        }
    };
    let mut __out = Vec::new();
    if __step > 0 {
        while __start < __stop {
            __out.push(__start as usize);
            __start += __step;
        }
    } else {
        while __start > __stop {
            __out.push(__start as usize);
            __start += __step;
        }
    }
    __out
}
fn __xlate_slice_vec<T: Clone>(
    __xs: &[T],
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> Vec<T> {
    __xlate_slice_indices(__xs.len() as i64, __lo, __hi, __step)
        .into_iter()
        .map(|__i| __xs[__i].clone())
        .collect()
}
fn __xlate_slice_str(
    __s: impl AsRef<str>,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    __xlate_slice_indices(__chars.len() as i64, __lo, __hi, __step)
        .into_iter()
        .map(|__i| __chars[__i])
        .collect()
}
fn __xlate_monotonic() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f64()
}
fn __xlate_time_sleep(secs: f64) {
    if secs < 0.0 {
        __xlate_raise(
            "ValueError",
            "sleep length must be non-negative".to_string(),
        );
    }
    std::thread::sleep(std::time::Duration::from_secs_f64(secs));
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

// import asyncio (mapped)

// import copy (mapped)

// import logging (mapped)

// import time (mapped)

// typing import (Any, Optional) (erased)

pub use crate::core::support::storage::KVStore;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.guild_settings"))
}

pub const NAMESPACE: &str = "guild_settings";

pub const RELOAD_INTERVAL: f64 = 60.0;

pub struct GuildSettings {
    pub kv: crate::core::support::storage::KVStore,
    pub _data: Value,
    pub _loaded: bool,
    pub _loaded_at: Option<f64>,
    pub _lock: Option<Lock>,
    pub _update_locks: HashMap<String, Lock>,
    pub reload_interval: f64,
}
impl GuildSettings {
    pub fn __xlate_placeholder() -> Self {
        Self {
            kv: KVStore::__xlate_placeholder(),
            _data: serde_json::Value::Null,
            _loaded: false,
            _loaded_at: None,
            _lock: None,
            _update_locks: std::collections::HashMap::new(),
            reload_interval: 0.0f64,
        }
    }
    pub fn new(kv: Option<KVStore>) -> Self {
        let mut __this = Self {
            kv: KVStore::__xlate_placeholder(),
            _data: serde_json::Value::Null,
            _loaded: false,
            _loaded_at: None,
            _lock: None,
            _update_locks: std::collections::HashMap::new(),
            reload_interval: 0.0f64,
        };
        __this.kv = {
            let __v = (kv).clone();
            if (__v).as_ref().is_some_and(|__x| true) {
                __v.unwrap()
            } else {
                todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature")
            }
        };
        __this._data = ({
            let _ = &__this;
            GuildSettings::_clean(&(__this.kv.load_local()))
        });
        __this._loaded = false;
        __this._loaded_at = None;
        __this._lock = None;
        __this._update_locks = HashMap::new();
        __this.reload_interval = RELOAD_INTERVAL;
        __this
    }
    pub fn _clean(data: &Value) -> Value {
        serde_json::Value::Object(
            {
                let __v = (data).clone();
                if __truthy(&(__v)) {
                    (__v).clone()
                } else {
                    serde_json::Value::Object(vec![].into_iter().collect())
                }
            }
            .as_object()
            .unwrap()
            .iter()
            .map(|(__k, __v)| (__k.clone(), __v.clone()))
            .collect::<Vec<(String, serde_json::Value)>>()
            .iter()
            .filter_map(|__comp_item| {
                let (k, v) = __comp_item.clone();
                if (v.is_object()) {
                    Some((format!("{}", k), (v).clone()))
                } else {
                    None
                }
            })
            .collect::<serde_json::Map<_, _>>(),
        )
    }
    pub fn _is_fresh(&mut self) -> bool {
        if !(self._loaded) || self._loaded_at.is_none() {
            return false;
        }
        __xlate_monotonic() - self._loaded_at < self.reload_interval
    }
    pub async fn ensure_loaded(&mut self) {
        if self._is_fresh() {
            return;
        }
        if self._lock.is_none() {
            self._lock = Some(todo!("UNIMPLEMENTED: `asyncio.Lock()` requires an async runtime (tokio/async-std) and is unsupported"));
        }
        // UNIMPLEMENTED: statement AsyncWith is not supported in v1 (core/support/guild_settings.py:65:8)
    }
    pub fn get(&mut self, guild_id: i64, section: String) -> Value {
        __get_or(
            &__get_or(
                &self._data,
                &format!("{}", guild_id),
                serde_json::Value::Object(vec![].into_iter().collect()),
            ),
            &section,
            serde_json::Value::Object(vec![].into_iter().collect()),
        )
        .clone()
    }
    pub fn all_sections(&mut self, section: String) -> Value {
        serde_json::Value::Object(
            self._data
                .as_object()
                .unwrap()
                .iter()
                .map(|(__k, __v)| (__k.clone(), __v.clone()))
                .collect::<Vec<(String, serde_json::Value)>>()
                .iter()
                .filter_map(|__comp_item| {
                    let (guild_id, sections) = __comp_item.clone();
                    if ({
                        let __v = &(__get(&sections, &section));
                        (__v.is_object())
                    }) {
                        Some((
                            guild_id,
                            ((sections)
                                .get(section.as_str())
                                .unwrap_or_else(|| {
                                    __xlate_raise("KeyError", format!("'{}'", section.as_str()))
                                })
                                .clone()
                                .clone())
                            .clone(),
                        ))
                    } else {
                        None
                    }
                })
                .collect::<serde_json::Map<_, _>>(),
        )
    }
    pub async fn _read_latest(&mut self, key: String) -> Value {
        // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (value) escape into enclosing scope (core/support/guild_settings.py:94:8)
        let mut latest = if todo!("UNIMPLEMENTED: isinstance target/class is not statically known")
        {
            copy.deepcopy(value)
        } else {
            serde_json::Value::Object(vec![].into_iter().collect())
        };
        if latest
            != __get_or(
                &self._data,
                &key,
                serde_json::Value::Object(vec![].into_iter().collect()),
            )
        {
            __data_logger().info(&format!(
                "サーバー設定 {} は外部で更新されていたため、最新に合わせて保存します",
                key
            ));
        }
        latest
    }
    pub async fn update(
        &mut self,
        guild_id: i64,
        section: String,
        background: bool,
        values: HashMap<String, Value>,
    ) -> Value {
        (self.ensure_loaded()).await;
        let mut key = format!("{}", guild_id);
        let mut lock = self._update_locks.get(&key).cloned();
        if lock.is_none() {
            // UNIMPLEMENTED: chained assignment (`a = b = ...`) is unsupported (core/support/guild_settings.py:121:12)
        }
        // UNIMPLEMENTED: statement AsyncWith is not supported in v1 (core/support/guild_settings.py:122:8)
    }
}

pub fn __global__store() -> &'static std::sync::Mutex<Option<GuildSettings>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<GuildSettings>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn get_store() -> GuildSettings {
    if __global__store().lock().unwrap().clone().is_none() {
        *__global__store().lock().unwrap() = Some(GuildSettings::new(None));
    }
    (__global__store().lock().unwrap().clone()).unwrap()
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
    let mut raw: Value = serde_json::Value::Null;
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<bool> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<bool> {
                raw = get_store().get(guild_id.unwrap(), AUTOPLAY_SECTION.to_string());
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
                            || -> Option<bool> {
                                return Some(
                                    AUTOPLAY_DEFAULTS
                                        .iter()
                                        .find(|(__k, _)| *__k == "enabled")
                                        .map(|(_, __v)| *__v)
                                        .unwrap_or_else(|| {
                                            __xlate_raise("KeyError", format!("{:?}", "enabled"))
                                        }),
                                );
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
            return __v;
        }
    }
    let mut value = __get(&raw, "enabled");
    (if (value.is_boolean()) {
        value.as_bool().unwrap()
    } else {
        AUTOPLAY_DEFAULTS
            .iter()
            .find(|(__k, _)| *__k == "enabled")
            .map(|(_, __v)| *__v)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "enabled")))
    })
    .as_bool()
    .unwrap()
}

pub const WEATHER_SECTION: &str = "weather";

pub fn __data_WEATHER_DEFAULTS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::Value::Object(
            vec![
                (
                    ("default_area").to_string(),
                    serde_json::to_value(&(())).unwrap(),
                ),
                (
                    ("post_enabled").to_string(),
                    serde_json::to_value(&(false)).unwrap(),
                ),
                (
                    ("post_channel_id").to_string(),
                    serde_json::to_value(&(())).unwrap(),
                ),
                (
                    ("post_time").to_string(),
                    serde_json::to_value(&(())).unwrap(),
                ),
                (
                    ("posted_date").to_string(),
                    serde_json::to_value(&(())).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    })
}

pub fn weather_settings(guild_id: i64) -> Value {
    let mut raw = get_store().get(guild_id, WEATHER_SECTION.to_string());
    let mut result =
        serde_json::to_value(&(__data_WEATHER_DEFAULTS())).unwrap_or(serde_json::Value::Null);
    if __truthy(
        &({
            let __v = ({
                let __v = &(__get(&raw, "default_area"));
                (__v.is_string())
            })
            .clone();
            if __v {
                (raw)
                    .get("default_area")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "default_area")))
                    .clone()
            } else {
                serde_json::to_value(&(__v)).unwrap()
            }
        }),
    ) {
        result["default_area"] = serde_json::to_value(
            &((raw)
                .get("default_area")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "default_area")))
                .clone()),
        )
        .unwrap();
    }
    if ({
        let __v = &(__get(&raw, "post_enabled"));
        (__v.is_boolean())
    }) {
        result["post_enabled"] = serde_json::to_value(
            &((raw)
                .get("post_enabled")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "post_enabled")))
                .clone()),
        )
        .unwrap();
    }
    if ({
        let __v = &(__get(&raw, "post_channel_id"));
        (__v.is_boolean() || __v.is_i64() || __v.is_u64())
    }) {
        result["post_channel_id"] = serde_json::to_value(
            &((raw)
                .get("post_channel_id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "post_channel_id")))
                .clone()),
        )
        .unwrap();
    }
    if __truthy(
        &({
            let __v = ({
                let __v = &(__get(&raw, "post_time"));
                (__v.is_string())
            })
            .clone();
            if __v {
                (raw)
                    .get("post_time")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "post_time")))
                    .clone()
            } else {
                serde_json::to_value(&(__v)).unwrap()
            }
        }),
    ) {
        result["post_time"] = serde_json::to_value(
            &((raw)
                .get("post_time")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "post_time")))
                .clone()),
        )
        .unwrap();
    }
    if __truthy(
        &({
            let __v = ({
                let __v = &(__get(&raw, "posted_date"));
                (__v.is_string())
            })
            .clone();
            if __v {
                (raw)
                    .get("posted_date")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "posted_date")))
                    .clone()
            } else {
                serde_json::to_value(&(__v)).unwrap()
            }
        }),
    ) {
        result["posted_date"] = serde_json::to_value(
            &((raw)
                .get("posted_date")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "posted_date")))
                .clone()),
        )
        .unwrap();
    }
    result
}

// UNIMPLEMENTED: function `weather_post_due` has unannotated parameter(s): now (core/support/guild_settings.py:207:0)

pub const NEWS_SECTION: &str = "news";

pub fn __data_NEWS_DEFAULTS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::Value::Object(
            vec![
                (
                    ("enabled").to_string(),
                    serde_json::to_value(&(false)).unwrap(),
                ),
                (
                    ("channel_id").to_string(),
                    serde_json::to_value(&(())).unwrap(),
                ),
                (
                    ("feeds").to_string(),
                    serde_json::to_value(&(vec![serde_json::Value::String(("top").to_string())]))
                        .unwrap(),
                ),
                (
                    ("seen").to_string(),
                    serde_json::to_value(&(Vec::<serde_json::Value>::new())).unwrap(),
                ),
                (
                    ("custom_feeds").to_string(),
                    serde_json::to_value(&(Vec::<serde_json::Value>::new())).unwrap(),
                ),
                (
                    ("custom_seen").to_string(),
                    serde_json::to_value(&(Vec::<serde_json::Value>::new())).unwrap(),
                ),
                (
                    ("custom_seeded").to_string(),
                    serde_json::to_value(&(Vec::<serde_json::Value>::new())).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    })
}

pub const NEWS_SEEN_LIMIT: i64 = 60;

pub const MAX_CUSTOM_FEEDS: i64 = 3;

pub fn news_settings(guild_id: i64) -> Value {
    let mut raw = get_store().get(guild_id, NEWS_SECTION.to_string());
    let mut result =
        serde_json::to_value(&(__data_NEWS_DEFAULTS())).unwrap_or(serde_json::Value::Null);
    result["feeds"] = serde_json::to_value(
        &({
            let __v = ((__data_NEWS_DEFAULTS())
                .get("feeds")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "feeds")))
                .clone());
            let mut __items: Vec<Value> = Vec::new();
            if let Some(__o) = __v.as_object() {
                __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
            } else if let Some(__a) = __v.as_array() {
                __items = __a.clone();
            } else if let Some(__s) = __v.as_str() {
                __items = __s
                    .chars()
                    .map(|__c| Value::String(__c.to_string()))
                    .collect();
            }
            __items.into_iter()
        }
        .collect::<Vec<_>>()),
    )
    .unwrap();
    result["seen"] = serde_json::Value::Array(vec![]);
    result["custom_feeds"] = serde_json::Value::Array(vec![]);
    result["custom_seen"] = serde_json::Value::Array(vec![]);
    result["custom_seeded"] = serde_json::Value::Array(vec![]);
    if ({
        let __v = &(__get(&raw, "enabled"));
        (__v.is_boolean())
    }) {
        result["enabled"] = serde_json::to_value(
            &((raw)
                .get("enabled")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "enabled")))
                .clone()),
        )
        .unwrap();
    }
    if ({
        let __v = &(__get(&raw, "channel_id"));
        (__v.is_boolean() || __v.is_i64() || __v.is_u64())
    }) {
        result["channel_id"] = serde_json::to_value(
            &((raw)
                .get("channel_id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "channel_id")))
                .clone()),
        )
        .unwrap();
    }
    let mut feeds = __get(&raw, "feeds");
    if (feeds.is_array()) {
        let mut cleaned = feeds
            .as_array()
            .unwrap()
            .clone()
            .iter()
            .filter(|key| {
                __truthy(
                    &({
                        let __v = ({
                            let __v = &(**key);
                            (__v.is_string())
                        })
                        .clone();
                        if __v {
                            (**key)
                        } else {
                            serde_json::to_value(&(__v)).unwrap()
                        }
                    }),
                )
            })
            .map(|key| (*key).clone())
            .collect::<Vec<_>>();
        if !(cleaned).is_empty() {
            result["feeds"] = serde_json::to_value(&(cleaned)).unwrap();
        }
    }
    let mut seen = __get(&raw, "seen");
    if (seen.is_array()) {
        result["seen"] = serde_json::to_value(
            &(__xlate_slice_vec(
                &seen
                    .as_array()
                    .unwrap()
                    .clone()
                    .iter()
                    .filter(|link| {
                        __truthy(
                            &({
                                let __v = ({
                                    let __v = &(**link);
                                    (__v.is_string())
                                })
                                .clone();
                                if __v {
                                    (**link)
                                } else {
                                    serde_json::to_value(&(__v)).unwrap()
                                }
                            }),
                        )
                    })
                    .map(|link| (*link).clone())
                    .collect::<Vec<_>>(),
                Some(-NEWS_SEEN_LIMIT as i64),
                None,
                None,
            )),
        )
        .unwrap();
    }
    let mut raw_feeds = __get(&raw, "custom_feeds");
    if (raw_feeds.is_array()) {
        let mut cleaned_feeds: Vec<Value> = Vec::new();
        for entry in raw_feeds.as_array().unwrap().clone() {
            if !(entry.is_object()) {
                continue;
            }
            let mut name = __get(&entry, "name");
            let mut url = __get(&entry, "url");
            if (name.is_string())
                && !(name.as_str().unwrap().to_string().trim().to_string()).is_empty()
                && (url.is_string())
                && (url.as_str().unwrap().to_string().starts_with(&"https://")
                    || url.as_str().unwrap().to_string().starts_with(&"http://"))
            {
                cleaned_feeds.push(serde_json::Value::Object(
                    vec![
                        (
                            ("name").to_string(),
                            serde_json::to_value(
                                &(__xlate_slice_str(
                                    &name.as_str().unwrap().to_string().trim().to_string(),
                                    None,
                                    Some(50 as i64),
                                    None,
                                )),
                            )
                            .unwrap(),
                        ),
                        (
                            ("url").to_string(),
                            serde_json::to_value(
                                &(__xlate_slice_str(
                                    &url.as_str().unwrap().to_string().trim().to_string(),
                                    None,
                                    Some(500 as i64),
                                    None,
                                )),
                            )
                            .unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                ));
            }
            if ((cleaned_feeds).len() as i64) >= MAX_CUSTOM_FEEDS {
                break;
            }
        }
        result["custom_feeds"] = serde_json::to_value(&(cleaned_feeds)).unwrap();
    }
    let mut custom_seen = __get(&raw, "custom_seen");
    if (custom_seen.is_array()) {
        result["custom_seen"] = serde_json::to_value(
            &(__xlate_slice_vec(
                &custom_seen
                    .as_array()
                    .unwrap()
                    .clone()
                    .iter()
                    .filter(|link| {
                        __truthy(
                            &({
                                let __v = ({
                                    let __v = &(**link);
                                    (__v.is_string())
                                })
                                .clone();
                                if __v {
                                    (**link)
                                } else {
                                    serde_json::to_value(&(__v)).unwrap()
                                }
                            }),
                        )
                    })
                    .map(|link| (*link).clone())
                    .collect::<Vec<_>>(),
                Some(-NEWS_SEEN_LIMIT as i64),
                None,
                None,
            )),
        )
        .unwrap();
    }
    let mut custom_seeded = __get(&raw, "custom_seeded");
    if (custom_seeded.is_array()) {
        result["custom_seeded"] = serde_json::to_value(
            &(__xlate_slice_vec(
                &custom_seeded
                    .as_array()
                    .unwrap()
                    .clone()
                    .iter()
                    .filter(|u| {
                        __truthy(
                            &({
                                let __v = ({
                                    let __v = &(**u);
                                    (__v.is_string())
                                })
                                .clone();
                                if __v {
                                    (**u)
                                } else {
                                    serde_json::to_value(&(__v)).unwrap()
                                }
                            }),
                        )
                    })
                    .map(|u| (*u).clone())
                    .collect::<Vec<_>>(),
                None,
                Some(MAX_CUSTOM_FEEDS as i64),
                None,
            )),
        )
        .unwrap();
    }
    result
}

fn main() {}
