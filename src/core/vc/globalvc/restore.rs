use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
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
async fn __xlate_catch_future<T, F: std::future::Future<Output = T>>(
    __f: F,
) -> Result<T, Box<dyn std::any::Any + Send>> {
    __xlate_install_exc_hook();
    let mut __f = std::pin::pin!(__f);
    std::future::poll_fn(|__cx| {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| __f.as_mut().poll(__cx))) {
            Ok(std::task::Poll::Ready(__v)) => std::task::Poll::Ready(Ok(__v)),
            Ok(std::task::Poll::Pending) => std::task::Poll::Pending,
            Err(__payload) => std::task::Poll::Ready(Err(__payload)),
        }
    })
    .await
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
#[derive(Clone, Debug, PartialEq)]
struct __XlateNamespace {
    attrs: Vec<(String, serde_json::Value)>,
}
impl __XlateNamespace {
    fn new(attrs: Vec<(String, serde_json::Value)>) -> Self {
        Self { attrs }
    }
    fn get_attr(&self, name: &str) -> serde_json::Value {
        match self.attrs.iter().find(|(k, _)| k == name) {
            Some((_, v)) => v.clone(),
            None => __xlate_raise(
                "AttributeError",
                format!("'types.SimpleNamespace' object has no attribute '{}'", name),
            ),
        }
    }
    fn set_attr(&mut self, name: &str, value: serde_json::Value) {
        if let Some(e) = self.attrs.iter_mut().find(|(k, _)| k == name) {
            e.1 = value;
        } else {
            self.attrs.push((name.to_string(), value));
        }
    }
    fn py_repr(&self) -> String {
        fn val_repr(v: &serde_json::Value) -> String {
            match v {
                serde_json::Value::Null => "None".to_string(),
                serde_json::Value::Bool(b) => {
                    if *b {
                        "True".to_string()
                    } else {
                        "False".to_string()
                    }
                }
                serde_json::Value::String(s) => format!("'{}'", s),
                serde_json::Value::Array(a) => format!(
                    "[{}]",
                    a.iter().map(val_repr).collect::<Vec<_>>().join(", ")
                ),
                serde_json::Value::Object(o) => format!(
                    "{{{}}}",
                    o.iter()
                        .map(|(k, v)| format!("'{}': {}", k, val_repr(v)))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                other => other.to_string(),
            }
        }
        let parts: Vec<String> = self
            .attrs
            .iter()
            .map(|(k, v)| format!("{}={}", k, val_repr(v)))
            .collect();
        format!("namespace({})", parts.join(", "))
    }
}
impl std::fmt::Display for __XlateNamespace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.py_repr())
    }
}
impl serde::Serialize for __XlateNamespace {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(self.attrs.len()))?;
        for (k, v) in &self.attrs {
            map.serialize_entry(k, v)?;
        }
        map.end()
    }
}

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `array` has no Rust mapping (core/vc/globalvc/restore.py:2:0)

// import asyncio (mapped)

// import dataclasses (mapped)

// import io (mapped)

// import logging (mapped)

// import re (mapped)

// import sys (mapped)

// import threading (mapped)

// import time (mapped)

// import types (SimpleNamespace mapped)

// typing import (Optional) (erased)

// import discord (subset mapped)

// UNIMPLEMENTED: import `discord.opus` has no Rust mapping (core/vc/globalvc/restore.py:14:0)

// import discord.ext (subset mapped)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/globalvc/restore.py:16:0)

// project import `core.vc` resolved via crate::

pub use crate::core::support::legacy::Responder;

pub use crate::core::vc::voice_session::VoiceBusy;
// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): get_manager (core/vc/globalvc/restore.py:19:0)

pub use crate::core::vc::voice_recv_patch::patch_voice_recv_client;

pub use crate::core::support::messages::voice_connection_failed;
// UNIMPLEMENTED: project import `core.support.messages` has unresolved symbol(s): VOICE_NOT_JOINED (core/vc/globalvc/restore.py:21:0)

// UNIMPLEMENTED: project import `core.vc.voice_media` has unresolved symbol(s): add_audio_source, add_receive_sink, remove_audio_source, remove_receive_sink (core/vc/globalvc/restore.py:22:0)

pub use crate::core::vc::globalvc::common::*;

pub use crate::core::vc::globalvc::rooms::_clear_join;
pub use crate::core::vc::globalvc::rooms::_load_rooms;

// UNIMPLEMENTED: project import `core.vc.globalvc.textlink` has unresolved symbol(s): _restore_text_links (core/vc/globalvc/restore.py:30:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.sio_globalVC")))
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct RestoreMixin {}
impl RestoreMixin {
    pub fn __xlate_placeholder() -> Self {
        Self {}
    }
    pub async fn restore_after_restart(&self) {
        _load_rooms();
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<()> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 = __xlate_catch_future((async || -> Option<()> {
                (_restore_text_links(self.bot)).await;
                None
            })())
            .await;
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
                                    __data_logger().exception(&format!(
                                        "{}",
                                        "グローバルVC: グロチャ連携の復旧に失敗しました"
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
        let mut joins: Value = serde_json::Value::Null;
        {
            __xlate_install_exc_hook();
            let mut __try_ret_5: Option<()> = None;
            let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_4 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    joins = crate::core::vc::voice_restore::get_store()
                        .section("gvc_joins".to_string());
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
                                    __data_logger().exception(&format!(
                                        "{}",
                                        "グローバルVC: 参加状態の読み込みに失敗しました"
                                    ));
                                    return Some(());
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
        for (guild_key, info) in joins.as_object().unwrap().iter() {
            let mut guild_id: i64 = 0i64;
            {
                __xlate_install_exc_hook();
                let mut __try_ret_10: Option<()> = None;
                let mut __try_pend_11: Option<Box<dyn std::any::Any + Send>> = None;
                let mut __try_jump_8: u8 = 0;
                let __try_res_9 =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                        guild_id = __xlate_parse_int(guild_key);
                        None
                    }));
                match __try_res_9 {
                    Ok(__r) => {
                        if __r.is_some() {
                            __try_ret_10 = __r;
                        } else {
                        }
                    }
                    Err(__payload) => {
                        if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                            let __exc = __exc.clone();
                            if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                                let __h_res_12 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<()> {
                                        {
                                            __try_jump_8 = 2;
                                            return None;
                                        }
                                        None
                                    }),
                                );
                                match __h_res_12 {
                                    Ok(__hr) => {
                                        __try_ret_10 = __hr;
                                    }
                                    Err(__hp) => {
                                        __try_pend_11 = Some(__hp);
                                    }
                                }
                            } else {
                                __try_pend_11 = Some(__payload);
                            }
                        } else {
                            __try_pend_11 = Some(__payload);
                        }
                    }
                }
                if let Some(__p) = __try_pend_11 {
                    std::panic::resume_unwind(__p);
                }
                if let Some(__v) = __try_ret_10 {
                    return;
                }
                if __try_jump_8 == 1 {
                    break;
                } else if __try_jump_8 == 2 {
                    continue;
                }
            }
            let mut restored: bool = false;
            {
                __xlate_install_exc_hook();
                let mut __try_ret_14: Option<()> = None;
                let mut __try_pend_15: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_13 = __xlate_catch_future((async || -> Option<()> {
                    restored = (self._restore_join(guild_id, info)).await;
                    None
                })())
                .await;
                match __try_res_13 {
                    Ok(__r) => {
                        if __r.is_some() {
                            __try_ret_14 = __r;
                        } else {
                        }
                    }
                    Err(__payload) => {
                        if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                            let __exc = __exc.clone();
                            if __xlate_exc_matches(&__exc, "Exception") {
                                let __h_res_16 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<()> {
                                        __data_logger().exception(&format!(
                                            "グローバルVC: guild {} の復旧に失敗しました",
                                            guild_key
                                        ));
                                        restored = false;
                                        None
                                    }),
                                );
                                match __h_res_16 {
                                    Ok(__hr) => {
                                        __try_ret_14 = __hr;
                                    }
                                    Err(__hp) => {
                                        __try_pend_15 = Some(__hp);
                                    }
                                }
                            } else {
                                __try_pend_15 = Some(__payload);
                            }
                        } else {
                            __try_pend_15 = Some(__payload);
                        }
                    }
                }
                if let Some(__p) = __try_pend_15 {
                    std::panic::resume_unwind(__p);
                }
                if let Some(__v) = __try_ret_14 {
                    return;
                }
            }
            if !(restored) {
                _clear_join(guild_id);
            }
        }
        {
            __xlate_install_exc_hook();
            let mut __try_ret_18: Option<()> = None;
            let mut __try_pend_19: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_17 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    crate::core::vc::voice_restore::get_store().flush();
                    None
                }));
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
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_20 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<()> {
                                    __data_logger().debug(&format!(
                                        "{}",
                                        "グローバルVC: 復旧後の保存に失敗しました"
                                    ));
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
                return;
            }
        }
    }
    pub async fn _restore_join(&self, guild_id: i64, info: &Value) -> bool {
        let mut guild = self.bot.get_guild(guild_id);
        if guild.is_none() {
            return false;
        }
        let mut room_name = __get(&info, "room_name");
        if !(__truthy(&(room_name)))
            || !crate::core::vc::globalvc::rooms::__global_ROOMS()
                .lock()
                .unwrap()
                .clone()
                .contains_key(&room_name)
        {
            __data_logger().info(&format!(
                "グローバルVC: guild {} のルーム {} は存在しないため復旧しません",
                guild_id, room_name
            ));
            return false;
        }
        let mut channel = ();
        if __truthy(&(__get(&info, "voice_channel_id"))) {
            channel = guild.get_channel(
                (info)
                    .get("voice_channel_id")
                    .unwrap_or_else(|| {
                        __xlate_raise("KeyError", format!("'{}'", "voice_channel_id"))
                    })
                    .clone(),
            );
        }
        if channel.is_none() {
            __data_logger().info(&format!(
                "グローバルVC: guild {} の復旧先 VC が見つからないため復旧しません",
                guild_id
            ));
            return false;
        }
        let mut members = {
            let __v = ({
                let _ = &channel;
                ()
            })
            .clone();
            if {
                let _ = (__v);
                false
            } {
                __v
            } else {
                vec![]
            }
        };
        if !(members.iter().any(|m| {
            !({
                let _ = &(*m);
                false
            })
        })) {
            __data_logger().info(&format!(
                "グローバルVC: guild {} の VC に人がいないため復旧しません",
                guild_id
            ));
            return false;
        }
        let mut text_channel = ();
        if __truthy(&(__get(&info, "text_channel_id"))) {
            text_channel = self.bot.get_channel(
                (info)
                    .get("text_channel_id")
                    .unwrap_or_else(|| {
                        __xlate_raise("KeyError", format!("'{}'", "text_channel_id"))
                    })
                    .clone(),
            );
        }
        let mut user = ();
        let mut user_id = __get(&info, "user_id");
        if __truthy(&(user_id)) {
            let mut get_member = getattr(guild, "get_member", ());
            user = if {
                let _ = &get_member;
                false
            } {
                get_member(user_id)
            } else {
                ()
            };
        }
        if user.is_none() {
            user = __XlateNamespace::new(vec![
                ("id".to_string(), {
                    let __v = (user_id).clone();
                    if __truthy(&(__v)) {
                        (__v).clone()
                    } else {
                        serde_json::to_value(&(0)).unwrap()
                    }
                }),
                ("name".to_string(), {
                    let __v = (__get(&info, "user_name")).clone();
                    if __truthy(&(__v)) {
                        (__v).clone()
                    } else {
                        serde_json::Value::String(("だれか").to_string())
                    }
                }),
                ("display_name".to_string(), {
                    let __v = (__get(&info, "user_name")).clone();
                    if __truthy(&(__v)) {
                        (__v).clone()
                    } else {
                        serde_json::Value::String(("だれか").to_string())
                    }
                }),
            ]);
        }
        {
            __xlate_install_exc_hook();
            let mut __try_ret_22: Option<bool> = None;
            let mut __try_pend_23: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_21 = __xlate_catch_future((async || -> Option<bool> {
                (self._connect_room(
                    guild,
                    channel,
                    user,
                    {
                        let __v = (text_channel).clone();
                        if {
                            let _ = (__v);
                            false
                        } {
                            __v
                        } else {
                            channel
                        }
                    },
                    room_name,
                ))
                .await;
                None
            })())
            .await;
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
                            let __h_res_24 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<bool> {
                                    __data_logger().warning(&format!("グローバルVC: guild {} のルーム {} へ再接続できないため復旧しません", guild_id, room_name));
                                    return Some(false);
                                    None
                                }),
                            );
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
                return __v;
            }
        }
        __data_logger().info(&format!(
            "グローバルVC: guild {} のルーム {} 参加を復旧しました",
            guild_id, room_name
        ));
        true
    }
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_26: Option<()> = None;
            let mut __try_pend_27: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_25 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    // UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/globalvc/restore.py:24:4)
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
                                    let mut np = ();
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
