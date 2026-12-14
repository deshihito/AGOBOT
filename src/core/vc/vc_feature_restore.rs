//! VC 各機能（録音・カラオケ・文字起こし・ボイスチェンジャー）の再開用スナップショット。
//!
//! 音楽（core/vc/music/restore.py）は再生状態そのものを復元するが、こちらの4機能は
//! セッション途中のデータ（録音バッファ、歌唱履歴、発話バッファ、変換バッファ）が
//! プロセスと一緒に失われるため、復元できるのは「開始に必要な設定」だけである。
//! 各 cog は開始時（と設定変更時）にここへ再開用エントリを保存し、停止時の
//! cleanup で消す。再起動後は各 cog の ``restore_after_restart()`` がエントリを
//! 読み、人が VC に残っている場合に限り、同じ設定で新規セッションとして再開する。
//!
//! 保存先は core/vc/voice_restore.py の ``vc_features`` セクション
//! （キー ``"<guild_id>:<feature>"``、feature は core/vc/voice_session.py の機能名）。
//! 音楽スナップショットと同じく、永続化の失敗で機能自体を止めることはしない
//! （全て握ってログだけ残す）。

use std::collections::HashMap;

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

// from __future__ import annotations (compile-time only)

// import logging (mapped)

// import time (mapped)

// import types (SimpleNamespace mapped)

// typing import (Any) (erased)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.vc.vc_feature_restore"))
}

pub const SECTION: &str = "vc_features";

pub fn _key(guild_id: i64, feature: String) -> String {
    format!("{}:{}", ((guild_id) as i64), feature)
}

pub fn save_feature(feature: String, guild_id: i64, entry: &Value) {
    if voice_restore.is_none() {
        return;
    }
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<()> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                let mut store = crate::core::vc::voice_restore::get_store();
                let mut payload = serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null);
                payload["feature"] = serde_json::to_value(&(feature)).unwrap();
                payload["saved_at"] = serde_json::to_value(
                    &(std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_secs_f64()),
                )
                .unwrap();
                store.set_entry(SECTION.to_string(), _key(guild_id, feature), Some(payload));
                store.__base.maybe_flush();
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
                                __data_logger().debug(&format!(
                                    "guild {}: {} の再開用スナップショットの保存に失敗しました",
                                    guild_id, feature
                                ));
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

pub fn update_settings(feature: String, guild_id: i64, settings: &Value) {
    if voice_restore.is_none() {
        return;
    }
    {
        __xlate_install_exc_hook();
        let mut __try_ret_5: Option<()> = None;
        let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_4 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                let mut store = crate::core::vc::voice_restore::get_store();
                let mut entry = store.get_entry(SECTION.to_string(), _key(guild_id, feature));
                if entry.is_none() {
                    return Some(());
                }
                entry.as_mut().unwrap()["settings"] = serde_json::to_value(
                    &(serde_json::to_value(&(settings)).unwrap_or(serde_json::Value::Null)),
                )
                .unwrap();
                entry.as_mut().unwrap()["saved_at"] = serde_json::to_value(
                    &(std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_secs_f64()),
                )
                .unwrap();
                store.set_entry(
                    SECTION.to_string(),
                    _key(guild_id, feature),
                    Some(entry.clone().unwrap()),
                );
                store.__base.maybe_flush();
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
                                __data_logger().debug(&format!(
                                    "guild {}: {} の設定スナップショットの更新に失敗しました",
                                    guild_id, feature
                                ));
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

pub fn clear_feature(feature: String, guild_id: i64) {
    if voice_restore.is_none() {
        return;
    }
    {
        __xlate_install_exc_hook();
        let mut __try_ret_9: Option<()> = None;
        let mut __try_pend_10: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_8 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                let mut store = crate::core::vc::voice_restore::get_store();
                store.set_entry(SECTION.to_string(), _key(guild_id, feature), { None });
                store.__base.maybe_flush();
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
                                __data_logger().debug(&format!(
                                    "guild {}: {} の再開用スナップショットの削除に失敗しました",
                                    guild_id, feature
                                ));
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

pub fn feature_entries(feature: String) -> HashMap<i64, Value> {
    if voice_restore.is_none() {
        return HashMap::new();
    }
    let mut section: Value = serde_json::Value::Null;
    {
        __xlate_install_exc_hook();
        let mut __try_ret_13: Option<HashMap<i64, Value>> = None;
        let mut __try_pend_14: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_12 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            || -> Option<HashMap<i64, Value>> {
                section = crate::core::vc::voice_restore::get_store().section(SECTION.to_string());
                None
            },
        ));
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
                            || -> Option<HashMap<i64, Value>> {
                                __data_logger().debug(&format!(
                                    "{} の再開用スナップショットの読み込みに失敗しました",
                                    feature
                                ));
                                return Some(HashMap::new());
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
            return __v;
        }
    }
    let mut suffix = format!(":{}", feature);
    let mut entries: HashMap<i64, Value> = HashMap::new();
    for (key, value) in section.as_object().unwrap().iter() {
        if (!(value.is_object()) || !(format!("{}", key).ends_with(&suffix))) {
            continue;
        }
        let mut guild_id: i64 = 0i64;
        {
            __xlate_install_exc_hook();
            let mut __try_ret_18: Option<HashMap<i64, Value>> = None;
            let mut __try_pend_19: Option<Box<dyn std::any::Any + Send>> = None;
            let mut __try_jump_16: u8 = 0;
            let __try_res_17 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<HashMap<i64, Value>> {
                    guild_id = __xlate_parse_int(&__xlate_slice_str(
                        &format!("{}", key),
                        None,
                        Some(-((suffix).chars().count() as i64) as i64),
                        None,
                    ));
                    None
                },
            ));
            match __try_res_17 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_18 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                            let __h_res_20 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<HashMap<i64, Value>> {
                                    {
                                        __try_jump_16 = 2;
                                        return None;
                                    }
                                    None
                                }),
                            );
                            match __h_res_20 {
                                Ok(__hr) => {
                                    __try_ret_18 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_19 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_19 = Some(__payload);
                        }
                    } else {
                        __try_pend_19 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_19 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_18 {
                return __v;
            }
            if __try_jump_16 == 1 {
                break;
            } else if __try_jump_16 == 2 {
                continue;
            }
        }
        entries.insert(guild_id, (value).clone());
    }
    entries
}

pub fn flush_store() {
    if voice_restore.is_none() {
        return;
    }
    {
        __xlate_install_exc_hook();
        let mut __try_ret_22: Option<()> = None;
        let mut __try_pend_23: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_21 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                crate::core::vc::voice_restore::get_store().flush();
                None
            }));
        match __try_res_21 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_22 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_24 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<()> {
                                __data_logger().debug(&format!(
                                    "{}",
                                    "再開用スナップショットの保存に失敗しました"
                                ));
                                None
                            },
                        ));
                        match __h_res_24 {
                            Ok(__hr) => {
                                __try_ret_22 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_23 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_23 = Some(__payload);
                    }
                } else {
                    __try_pend_23 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_23 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_22 {
            return;
        }
    }
}

// UNIMPLEMENTED: function `has_humans` has unannotated parameter(s): channel (core/vc/vc_feature_restore.py:115:0)

// UNIMPLEMENTED: function `resolve_user` has unannotated parameter(s): guild (core/vc/vc_feature_restore.py:121:0)

// UNIMPLEMENTED: function `build_entry` has unannotated parameter(s): user (core/vc/vc_feature_restore.py:133:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_26: Option<()> = None;
            let mut __try_pend_27: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_25 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    // project import `core.vc` resolved via crate::
                    None
                }));
            match __try_res_25 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_26 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_28 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<()> {
                                    let mut voice_restore = ();
                                    None
                                }),
                            );
                            match __h_res_28 {
                                Ok(__hr) => {
                                    __try_ret_26 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_27 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_27 = Some(__payload);
                        }
                    } else {
                        __try_pend_27 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_27 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_26 {
                return;
            }
        }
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
