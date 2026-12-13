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

// UNIMPLEMENTED: import `functools` has no Rust mapping (core/vc/transcription/restore.py:3:0)

// import io (mapped)

// import logging (mapped)

// import os (mapped)

// import threading (mapped)

// import time (mapped)

// UNIMPLEMENTED: import `wave` has no Rust mapping (core/vc/transcription/restore.py:9:0)

// import collections (mapped)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/transcription/restore.py:11:0)

// import aiohttp (subset mapped)

// import discord (subset mapped)

// UNIMPLEMENTED: import `discord.opus` has no Rust mapping (core/vc/transcription/restore.py:14:0)

// import discord.ext (subset mapped)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/transcription/restore.py:16:0)

pub use crate::core::support::legacy::Responder;

// project import `core.general.ai` resolved via crate::

// project import `core.vc` resolved via crate::

pub use crate::core::vc::voice_session::VoiceBusy;
// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): get_manager (core/vc/transcription/restore.py:20:0)

pub use crate::core::vc::voice_recv_patch::patch_voice_recv_client;

// UNIMPLEMENTED: project import `core.support.messages` has unresolved symbol(s): voice_connection_failed (core/vc/transcription/restore.py:22:0)

// UNIMPLEMENTED: project import `core.vc.voice_media` has unresolved symbol(s): add_receive_sink, remove_receive_sink (core/vc/transcription/restore.py:23:0)

pub use crate::core::vc::transcription::speech_vad::SpeechDetector;

pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::LOADING;
pub use crate::core::support::emojis::LOUPE;
pub use crate::core::support::emojis::PAUSE;

pub use crate::core::vc::transcription::common::*;

// UNIMPLEMENTED: project import `core.vc.transcription.common` has unresolved symbol(s): we (core/vc/transcription/restore.py:32:0)

// UNIMPLEMENTED: project import `core.vc.transcription.sink` has unresolved symbol(s): TranscriptionSink (core/vc/transcription/restore.py:33:0)

pub use crate::core::support::panel_v2::as_embed_v2;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.sio_transcription")))
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct RestoreMixin {}
impl RestoreMixin {
    pub fn __xlate_placeholder() -> Self {
        Self {}
    }
    // UNIMPLEMENTED: function `_save_resume_snapshot` has unannotated parameter(s): voice_channel, text_channel, user, target_channel (core/vc/transcription/restore.py:40:4)
    pub async fn restore_after_restart(&self) {
        let mut entries =
            crate::core::vc::vc_feature_restore::feature_entries("transcribe".to_string());
        for (guild_id, snapshot) in entries.iter() {
            let mut restored: bool = false;
            {
                __xlate_install_exc_hook();
                let mut __try_ret_1: Option<()> = None;
                let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_0 = __xlate_catch_future((async || -> Option<()> {
                    restored = (self._restore_session(guild_id, &(snapshot))).await;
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
                                let __h_res_3 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<()> {
                                        __data_logger().exception(&format!(
                                            "guild {}: 文字起こしの自動再開に失敗しました",
                                            guild_id
                                        ));
                                        restored = false;
                                        None
                                    }),
                                );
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
            if !(restored) {
                crate::core::vc::vc_feature_restore::clear_feature(
                    "transcribe".to_string(),
                    guild_id,
                );
            }
        }
        crate::core::vc::vc_feature_restore::flush_store();
    }
    pub async fn _restore_session(&self, guild_id: i64, snapshot: &Value) -> bool {
        if !((crate::core::general::ai::sarashina::api_key())
            .as_ref()
            .is_some_and(|__x| !__x.is_empty()))
        {
            __data_logger().info(&format!(
                "guild {}: SARASHINA_API_KEY が無いため文字起こしを再開しません",
                guild_id
            ));
            return false;
        }
        let mut guild = self.bot.get_guild(guild_id);
        if guild.is_none() {
            return false;
        }
        let mut channel_id = __get(&snapshot, "voice_channel_id");
        let mut channel = if __truthy(&(channel_id)) {
            guild.get_channel(channel_id)
        } else {
            ()
        };
        if channel.is_none() {
            __data_logger().info(&format!(
                "guild {}: 復旧先の VC が見つからないため文字起こしを再開しません",
                guild_id
            ));
            return false;
        }
        if !(crate::core::vc::vc_feature_restore::has_humans(channel)) {
            __data_logger().info(&format!(
                "guild {}: VC に人がいないため文字起こしを再開しません",
                guild_id
            ));
            return false;
        }
        let mut settings = __get(&snapshot, "settings");
        if settings.is_none() {
            settings = serde_json::Value::Object(vec![].into_iter().collect());
        } else if !(settings.is_object()) {
            return false;
        }
        let mut target_id = {
            let __v = (__get(&settings, "target_channel_id")).clone();
            if __truthy(&(__v)) {
                __v
            } else {
                __get(&snapshot, "text_channel_id")
            }
        };
        let mut target_channel = if __truthy(&(target_id)) {
            self.bot.get_channel(target_id)
        } else {
            ()
        };
        if target_channel.is_none() {
            __data_logger().info(&format!(
                "guild {}: 送信先チャンネルが見つからないため文字起こしを再開しません",
                guild_id
            ));
            return false;
        }
        let mut notice_channel = ();
        if __truthy(&(__get(&snapshot, "text_channel_id"))) {
            notice_channel = self.bot.get_channel(
                (snapshot)
                    .get("text_channel_id")
                    .unwrap_or_else(|| {
                        __xlate_raise("KeyError", format!("'{}'", "text_channel_id"))
                    })
                    .clone(),
            );
        }
        if notice_channel.is_none() {
            notice_channel = target_channel;
        }
        if self.sessions.contains(&guild_id) {
            return false;
        }
        let mut user = crate::core::vc::vc_feature_restore::resolve_user(guild, snapshot);
        // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (vc) escape into enclosing scope (core/vc/transcription/restore.py:102:8)
        // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (webhook) escape into enclosing scope (core/vc/transcription/restore.py:110:8)
        let mut sink = TranscriptionSink::new(
            self.bot,
            vc,
            self._build_sender(guild_id, webhook, notice_channel),
        );
        add_receive_sink(vc, "transcribe", sink);
        // UNIMPLEMENTED: assignment target is unsupported (core/vc/transcription/restore.py:124:8)
        self._save_resume_snapshot(guild_id, channel, notice_channel, user, target_channel);
        {
            __xlate_install_exc_hook();
            let mut __try_ret_5: Option<bool> = None;
            let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_4 = __xlate_catch_future((async || -> Option<bool> {
                (notice_channel.send()).await;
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
                            let __h_res_7 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<bool> {
                                    __data_logger().debug(&format!(
                                        "{}",
                                        "文字起こし: 再開通知の送信に失敗しました"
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
        __data_logger().info(&format!("guild {}: 文字起こしを自動再開しました", guild_id));
        true
    }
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
                    // UNIMPLEMENTED: import `scipy.signal` has no Rust mapping (core/vc/transcription/restore.py:27:4)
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
                                    let mut resample_poly = ();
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
