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

// UNIMPLEMENTED: import `array` has no Rust mapping (core/vc/globalvc/textlink.py:2:0)

// import asyncio (mapped)

// import dataclasses (mapped)

// import io (mapped)

// import logging (mapped)

// import re (mapped)

// import sys (mapped)

// import threading (mapped)

// import time (mapped)

// import types (types) (erased)

// typing import (Optional) (erased)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/globalvc/textlink.py:13:0)

// UNIMPLEMENTED: import `discord.opus` has no Rust mapping (core/vc/globalvc/textlink.py:14:0)

// import discord.ext (subset mapped)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/globalvc/textlink.py:16:0)

// project import `core.vc` resolved via crate::

pub use crate::core::support::legacy::Responder;

pub use crate::core::vc::voice_session::VoiceBusy;
// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): get_manager (core/vc/globalvc/textlink.py:19:0)

pub use crate::core::vc::voice_recv_patch::patch_voice_recv_client;

pub use crate::core::support::messages::voice_connection_failed;
// UNIMPLEMENTED: project import `core.support.messages` has unresolved symbol(s): VOICE_NOT_JOINED (core/vc/globalvc/textlink.py:21:0)

// UNIMPLEMENTED: project import `core.vc.voice_media` has unresolved symbol(s): add_audio_source, add_receive_sink, remove_audio_source, remove_receive_sink (core/vc/globalvc/textlink.py:22:0)

pub use crate::core::vc::globalvc::common::*;

// project import `core.vc.globalvc.rooms` resolved via crate::

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.sio_globalVC")))
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct TextLink {
    pub guild_id: i64,
    pub channel_id: i64,
}
impl std::fmt::Display for TextLink {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "TextLink(")?;
        write!(__f, "guild_id={}", self.guild_id)?;
        write!(__f, ", ")?;
        write!(__f, "channel_id={}", self.channel_id)?;
        write!(__f, ")")
    }
}
impl TextLink {
    pub fn __xlate_placeholder() -> Self {
        Self {
            guild_id: 0i64,
            channel_id: 0i64,
        }
    }
    pub fn new(guild_id: i64, channel_id: i64) -> Self {
        Self {
            guild_id,
            channel_id,
        }
    }
    // UNIMPLEMENTED: dataclass field with non-literal default or unsupported annotation (core/vc/globalvc/textlink.py:38:4)
}

pub fn __global_ROOM_TEXT_LINKS() -> &'static std::sync::Mutex<HashMap<String, Vec<TextLink>>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<HashMap<String, Vec<TextLink>>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

pub fn __global_CHANNEL_TO_ROOM() -> &'static std::sync::Mutex<HashMap<i64, String>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<HashMap<i64, String>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

pub fn _text_link_to_dict(link: TextLink) -> Value {
    let mut webhook = link.webhook;
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (webhook_url) escape into enclosing scope (core/vc/globalvc/textlink.py:50:4)
    serde_json::Value::Object(
        vec![
            (
                ("guild_id").to_string(),
                serde_json::to_value(&(link.guild_id)).unwrap(),
            ),
            (
                ("channel_id").to_string(),
                serde_json::to_value(&(link.channel_id)).unwrap(),
            ),
            (
                ("webhook_id").to_string(),
                serde_json::to_value(&(getattr(webhook, "id", ()))).unwrap(),
            ),
            (
                ("webhook_url").to_string(),
                serde_json::to_value(&(webhook_url)).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

pub fn _persist_text_links() {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<()> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                let mut store = crate::core::vc::voice_restore::get_store();
                store.set_section(
                    "gvc_text_links".to_string(),
                    &(serde_json::Value::Object(
                        __global_ROOM_TEXT_LINKS()
                            .lock()
                            .unwrap()
                            .clone()
                            .iter()
                            .map(|(__k, __v)| (__k.clone(), __v.clone()))
                            .collect::<Vec<_>>()
                            .iter()
                            .filter_map(|__comp_item| {
                                let (name, links) = __comp_item.clone();
                                if !(links).is_empty() {
                                    Some((
                                        name,
                                        (serde_json::Value::Object(
                                            vec![(
                                                ("links").to_string(),
                                                serde_json::to_value(
                                                    &(links
                                                        .iter()
                                                        .map(|link| _text_link_to_dict((*link)))
                                                        .collect::<Vec<_>>()),
                                                )
                                                .unwrap(),
                                            )]
                                            .into_iter()
                                            .collect(),
                                        ))
                                        .clone(),
                                    ))
                                } else {
                                    None
                                }
                            })
                            .collect::<serde_json::Map<_, _>>(),
                    )),
                );
                store.flush();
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
                                    "{}",
                                    "グローバルVC: グロチャ連携の保存に失敗しました"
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

// UNIMPLEMENTED: function `_restore_text_links` has unannotated parameter(s): bot (core/vc/globalvc/textlink.py:75:0)

pub async fn _remove_text_link(channel_id: i64, delete_webhook: bool) -> Option<String> {
    let mut room_name = {
        let __ga0 = channel_id;
        let __ga1 = ();
        let mut __g = __global_CHANNEL_TO_ROOM().lock().unwrap();
        __g.remove(&__ga0).unwrap_or(__ga1)
    };
    if room_name.is_none() {
        return { None };
    }
    let mut links = __global_ROOM_TEXT_LINKS()
        .lock()
        .unwrap()
        .clone()
        .get(&room_name.clone().unwrap())
        .cloned()
        .unwrap_or(vec![]);
    for link in links.into_iter().collect::<Vec<_>>() {
        if link.channel_id == channel_id {
            links.remove(link);
            if delete_webhook {
                {
                    __xlate_install_exc_hook();
                    let mut __try_ret_5: Option<Option<String>> = None;
                    let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
                    let __try_res_4 = __xlate_catch_future((async || -> Option<Option<String>> {
                        (link.webhook.delete()).await;
                        None
                    })())
                    .await;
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
                                    let __h_res_7 =
                                        std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                            || -> Option<Option<String>> {
                                                __data_logger().debug(&format!(
                                                    "{}",
                                                    "webhook 削除失敗 (無視)"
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
                        return __v;
                    }
                }
            }
        }
    }
    if !(links) {
        {
            let __ga0 = room_name.clone().unwrap();
            let __ga1 = ();
            let mut __g = __global_ROOM_TEXT_LINKS().lock().unwrap();
            __g.remove(&__ga0).unwrap_or(__ga1)
        };
    }
    _persist_text_links();
    Some(room_name.clone().unwrap())
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_9: Option<()> = None;
            let mut __try_pend_10: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_8 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    // UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/globalvc/textlink.py:24:4)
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
                            let __h_res_11 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<()> {
                                    let mut np = ();
                                    None
                                }),
                            );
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
