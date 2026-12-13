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

// import logging (mapped)

// import threading (mapped)

// import time (mapped)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/voicechanger/restore.py:5:0)

// import discord (subset mapped)

// UNIMPLEMENTED: import `discord.opus` has no Rust mapping (core/vc/voicechanger/restore.py:7:0)

// import discord.ext (subset mapped)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/voicechanger/restore.py:9:0)

pub use crate::core::support::legacy::Responder;

// project import `core.vc` resolved via crate::

pub use crate::core::support::messages::voice_connection_failed;
// UNIMPLEMENTED: project import `core.support.messages` has unresolved symbol(s): VOICE_NOT_JOINED (core/vc/voicechanger/restore.py:12:0)

pub use crate::core::vc::voice_session::VoiceBusy;
// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): get_manager (core/vc/voicechanger/restore.py:13:0)

pub use crate::core::support::emojis::CLOCK;
pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::MUSIC;
pub use crate::core::support::emojis::PAUSE;
pub use crate::core::support::emojis::THU;

// UNIMPLEMENTED: import `functools` has no Rust mapping (core/vc/voicechanger/restore.py:15:0)

pub use crate::core::vc::voicechanger::common::*;

pub use crate::core::vc::voicechanger::common::DEFAULT_TARGET_BUFFER_MS;
// UNIMPLEMENTED: project import `core.vc.voicechanger.common` has unresolved symbol(s): we (core/vc/voicechanger/restore.py:18:0)

// UNIMPLEMENTED: project import `core.vc.voicechanger.sink` has unresolved symbol(s): VoiceChangerSink (core/vc/voicechanger/restore.py:19:0)

pub use crate::core::support::panel_v2::as_embed_v2;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.sio_voicechanger")))
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct RestoreMixin {}
impl RestoreMixin {
    pub fn __xlate_placeholder() -> Self {
        Self {}
    }
    // UNIMPLEMENTED: function `_save_resume_snapshot` has unannotated parameter(s): voice_channel, text_channel, user, sink (core/vc/voicechanger/restore.py:26:4)
    pub async fn restore_after_restart(&self) {
        let mut entries =
            crate::core::vc::vc_feature_restore::feature_entries("changer".to_string());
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
                                            "guild {}: ボイスチェンジャーの自動再開に失敗しました",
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
                crate::core::vc::vc_feature_restore::clear_feature("changer".to_string(), guild_id);
            }
        }
        crate::core::vc::vc_feature_restore::flush_store();
    }
    pub async fn _restore_session(&self, guild_id: i64, snapshot: &Value) -> bool {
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
                "guild {}: 復旧先の VC が見つからないためボイスチェンジャーを再開しません",
                guild_id
            ));
            return false;
        }
        if !(crate::core::vc::vc_feature_restore::has_humans(channel)) {
            __data_logger().info(&format!(
                "guild {}: VC に人がいないためボイスチェンジャーを再開しません",
                guild_id
            ));
            return false;
        }
        if self.vc_sessions.contains(&guild_id) {
            return false;
        }
        let mut settings = __get(&snapshot, "settings");
        if settings.is_none() {
            settings = serde_json::Value::Object(vec![].into_iter().collect());
        } else if !(settings.is_object()) {
            return false;
        }
        let mut pitch: f64 = 0.0f64;
        {
            __xlate_install_exc_hook();
            let mut __try_ret_5: Option<bool> = None;
            let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_4 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<bool> {
                    pitch = ({
                        let __v = (__get(&settings, "semitones")).clone();
                        if __truthy(&(__v)) {
                            (__v).clone()
                        } else {
                            serde_json::to_value(&(0.0)).unwrap()
                        }
                    } as f64);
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
                        if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                            let __h_res_7 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<bool> {
                                    pitch = 0.0;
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
        let mut buffer = ();
        if __get(&settings, "target_buffer_ms").is_some()
            || __get(&settings, "max_buffer_ms").is_some()
        {
            let (mut target, mut resolved_max, mut error) = self._resolve_buffer(
                DEFAULT_TARGET_BUFFER_MS,
                __get(&settings, "target_buffer_ms"),
                __get(&settings, "max_buffer_ms"),
            );
            if error.is_none() {
                buffer = (target, resolved_max);
            }
        }
        let mut text_channel = ();
        if __truthy(&(__get(&snapshot, "text_channel_id"))) {
            text_channel = self.bot.get_channel(
                (snapshot)
                    .get("text_channel_id")
                    .unwrap_or_else(|| {
                        __xlate_raise("KeyError", format!("'{}'", "text_channel_id"))
                    })
                    .clone(),
            );
        }
        let mut user = crate::core::vc::vc_feature_restore::resolve_user(guild, snapshot);
        // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (vc) escape into enclosing scope (core/vc/voicechanger/restore.py:91:8)
        let mut sink = VoiceChangerSink::new(self.bot, vc, pitch);
        if buffer.is_some() {
            sink.audio_source.update_settings();
        }
        vc.listen(sink);
        // UNIMPLEMENTED: assignment target is unsupported (core/vc/voicechanger/restore.py:105:8)
        self._save_resume_snapshot(guild_id, channel, text_channel, user, sink);
        if text_channel.is_some() {
            {
                __xlate_install_exc_hook();
                let mut __try_ret_9: Option<bool> = None;
                let mut __try_pend_10: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_8 = __xlate_catch_future((async || -> Option<bool> {
                    (text_channel.send()).await;
                    None
                })())
                .await;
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
                                    std::panic::AssertUnwindSafe(|| -> Option<bool> {
                                        __data_logger().debug(&format!(
                                            "{}",
                                            "ボイスチェンジャー: 再開通知の送信に失敗しました"
                                        ));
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
                    return __v;
                }
            }
        }
        __data_logger().info(&format!(
            "guild {}: ボイスチェンジャーを自動再開しました",
            guild_id
        ));
        true
    }
}

fn main() {}
