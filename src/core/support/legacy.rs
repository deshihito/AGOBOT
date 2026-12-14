//! スラッシュコマンドとプレフィックスコマンドの返信の違いを吸収する部品。
//!
//! - ``Responder``: commands.Context と discord.Interaction のどちらからでも同じ書き方で返信できる薄い包み。
//!   /music・/voice の実装関数（``_xxx_impl``）はこれを受け取る。
//!
//! 旧コマンド（/play・!rec など）から新しいコマンドへ案内する ``legacy`` デコレーターは、
//! 旧コマンドを削除したときに一緒に消した。モジュール名は import している場所が多いのでそのまま残している。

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

// import asyncio (mapped)

// import logging (mapped)

// typing import (Any, Optional) (erased)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.legacy"))
}

// UNIMPLEMENTED: function `is_interaction` has unannotated parameter(s): source (core/support/legacy.py:18:0)

pub const TRANSIENT_LOG_DELETE_AFTER_SECONDS: i64 = 15;

pub async fn _delete_message_later(message: &Value, delay: f64) {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<()> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 = __xlate_catch_future((async || -> Option<()> {
            (todo!("UNIMPLEMENTED: `asyncio.sleep()` requires an async runtime (tokio/async-std) and is unsupported")).await;
            (message.delete()).await;
            None
        })()).await;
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
                                __data_logger()
                                    .debug(&format!("{}", "メッセージの自動削除に失敗しました"));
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

pub fn schedule_message_delete(message: &Value, delay: f64) {
    todo!("UNIMPLEMENTED: `asyncio.ensure_future()` requires an async runtime (tokio/async-std) and is unsupported");
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct Responder {
    pub source: Option<Value>,
    pub is_interaction: bool,
}
impl Responder {
    pub fn __xlate_placeholder() -> Self {
        Self {
            source: None,
            is_interaction: false,
        }
    }
    pub fn new(source: Value) -> Self {
        let mut __this = Self {
            source: None,
            is_interaction: false,
        };
        __this.source = Some(source);
        __this.is_interaction = is_interaction(source);
        __this
    }
    pub fn guild(&mut self) {
        let _ = {
            let __xlate_default = serde_json::to_value(&(())).unwrap();
            (self.source)
                .as_ref()
                .and_then(|__v| __v.get("guild").cloned())
                .unwrap_or(__xlate_default)
        };
    }
    pub fn guild_id(&mut self) -> Option<i64> {
        let mut guild = self.guild();
        if guild.is_some() {
            guild.id
        } else {
            {
                let __xlate_default = serde_json::to_value(&(())).unwrap();
                (self.source)
                    .as_ref()
                    .and_then(|__v| __v.get("guild_id").cloned())
                    .unwrap_or(__xlate_default)
            }
        }
    }
    pub fn user(&mut self) {
        let _ = if self.is_interaction {
            {
                let __xlate_default = serde_json::to_value(&(())).unwrap();
                (self.source)
                    .as_ref()
                    .and_then(|__v| __v.get("user").cloned())
                    .unwrap_or(__xlate_default)
            }
        } else {
            {
                let __xlate_default = serde_json::to_value(&(())).unwrap();
                (self.source)
                    .as_ref()
                    .and_then(|__v| __v.get("author").cloned())
                    .unwrap_or(__xlate_default)
            }
        };
    }
    pub fn channel(&mut self) {
        let _ = {
            let __xlate_default = serde_json::to_value(&(())).unwrap();
            (self.source)
                .as_ref()
                .and_then(|__v| __v.get("channel").cloned())
                .unwrap_or(__xlate_default)
        };
    }
    pub fn voice_client(&mut self) {
        let mut guild = self.guild();
        let _ = if guild.is_some() {
            {
                let _ = &guild;
                ()
            }
        } else {
            ()
        };
    }
    pub fn attachments(&mut self) -> Vec<Value> {
        let mut message = {
            let __xlate_default = serde_json::to_value(&(())).unwrap();
            (self.source)
                .as_ref()
                .and_then(|__v| __v.get("message").cloned())
                .unwrap_or(__xlate_default)
        };
        {
            let __src: Vec<String> = (if !(self.is_interaction) {
                {
                    let __src: Vec<String> = ({
                        let __v = ({
                            let _ = &message;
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
                    }
                    .iter()
                    .cloned()
                    .collect::<Vec<_>>());
                    __src
                        .into_iter()
                        .map(|__x| serde_json::to_value(&(__x)).unwrap())
                        .collect::<Vec<Value>>()
                }
            } else {
                {
                    let __src: Vec<String> = (vec![]);
                    __src
                        .into_iter()
                        .map(|__x| serde_json::to_value(&(__x)).unwrap())
                        .collect::<Vec<Value>>()
                }
            });
            __src
                .into_iter()
                .map(|__x| serde_json::to_value(&(__x)).unwrap())
                .collect::<Vec<Value>>()
        }
    }
    pub fn is_done(&mut self) -> bool {
        self.is_interaction
            && (self.source)
                .as_ref()
                .and_then(|__v| __v.get("response"))
                .cloned()
                .unwrap_or(serde_json::Value::Null)
                .is_done()
    }
    pub async fn defer(&mut self, ephemeral: bool) {
        if self.is_interaction
            && !((self.source)
                .as_ref()
                .and_then(|__v| __v.get("response"))
                .cloned()
                .unwrap_or(serde_json::Value::Null)
                .is_done())
        {
            ((self.source)
                .as_ref()
                .and_then(|__v| __v.get("response"))
                .cloned()
                .unwrap_or(serde_json::Value::Null)
                .defer())
            .await;
        }
    }
    pub async fn send<__T0, __T1, __T2, __T3, __T4, __T5, __T6, __T7>(
        &mut self,
        __arg0: __T0,
        __arg1: __T1,
        __arg2: __T2,
        __arg3: __T3,
        __arg4: __T4,
        __arg5: __T5,
        __arg6: __T6,
        __arg7: __T7,
    ) {
        todo!("UNIMPLEMENTED: method `send` has unannotated parameter `embed`")
    }
}

fn main() {}
