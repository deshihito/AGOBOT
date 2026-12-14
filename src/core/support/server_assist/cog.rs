//! Unified entry point for server assist features.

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

// ===== discord.py Cog/Bot registration runtime (2.7.1 metadata) =====
#[derive(Clone, Debug)]
#[allow(dead_code)]
struct __XlateCog {
    meta: serde_json::Value,
}
#[allow(dead_code)]
impl __XlateCog {
    fn new(meta: serde_json::Value) -> Self {
        Self { meta }
    }
    fn placeholder() -> Self {
        Self {
            meta: serde_json::Value::Null,
        }
    }
    fn get_qualified_name(&self) -> String {
        self.meta
            .get("qualified_name")
            .and_then(|__v| __v.as_str())
            .unwrap_or_default()
            .to_string()
    }
    fn get_description(&self) -> String {
        self.meta
            .get("description")
            .and_then(|__v| __v.as_str())
            .unwrap_or_default()
            .to_string()
    }
}
impl PartialEq for __XlateCog {
    fn eq(&self, __other: &Self) -> bool {
        self.meta == __other.meta
    }
}
impl std::fmt::Display for __XlateCog {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Cog {}>", self.get_qualified_name())
    }
}
// Merge a base Cog's registration metadata with a subclass's own:
// qualified_name/description come from the subclass; prefix and
// app commands are inherited and overridden by name (keeping the
// base position, as discord.py collects them through the MRO);
// listeners accumulate base-first.
#[allow(dead_code)]
fn __xlate_cog_meta_merge(
    __base: serde_json::Value,
    __own: serde_json::Value,
) -> serde_json::Value {
    if __base.is_null() {
        return __own;
    }
    let __merge_named = |__key: &str| -> serde_json::Value {
        let mut __out: Vec<serde_json::Value> = Vec::new();
        if let Some(__arr) = __base.get(__key).and_then(|__v| __v.as_array()) {
            __out.extend(__arr.iter().cloned());
        }
        if let Some(__arr) = __own.get(__key).and_then(|__v| __v.as_array()) {
            for __item in __arr {
                let __name = __item
                    .get("name")
                    .and_then(|__v| __v.as_str())
                    .unwrap_or_default();
                if let Some(__pos) = __out.iter().position(|__e| {
                    __e.get("name")
                        .and_then(|__v| __v.as_str())
                        .unwrap_or_default()
                        == __name
                }) {
                    __out[__pos] = __item.clone();
                } else {
                    __out.push(__item.clone());
                }
            }
        }
        serde_json::Value::Array(__out)
    };
    let mut __listeners: Vec<serde_json::Value> = Vec::new();
    if let Some(__arr) = __base.get("listeners").and_then(|__v| __v.as_array()) {
        __listeners.extend(__arr.iter().cloned());
    }
    if let Some(__arr) = __own.get("listeners").and_then(|__v| __v.as_array()) {
        __listeners.extend(__arr.iter().cloned());
    }
    let mut __m = serde_json::Map::new();
    __m.insert(
        "qualified_name".to_string(),
        __own
            .get("qualified_name")
            .cloned()
            .unwrap_or(serde_json::Value::Null),
    );
    __m.insert(
        "description".to_string(),
        __own
            .get("description")
            .cloned()
            .unwrap_or(serde_json::Value::Null),
    );
    __m.insert("commands".to_string(), __merge_named("commands"));
    __m.insert("app_commands".to_string(), __merge_named("app_commands"));
    __m.insert(
        "listeners".to_string(),
        serde_json::Value::Array(__listeners),
    );
    serde_json::Value::Object(__m)
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateCommandTree(std::rc::Rc<std::cell::RefCell<Vec<serde_json::Value>>>);
#[allow(dead_code)]
impl __XlateCommandTree {
    fn add_command(&self, __meta: serde_json::Value) {
        let __name = __meta
            .get("name")
            .and_then(|__v| __v.as_str())
            .unwrap_or_default()
            .to_string();
        let mut __cmds = self.0.borrow_mut();
        if __cmds.iter().any(|__c| {
            __c.get("name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                == __name
        }) {
            drop(__cmds);
            __xlate_raise(
                "CommandAlreadyRegistered",
                format!("Command '{}' already registered.", __name),
            );
        }
        __cmds.push(__meta);
    }
    fn remove_command(&self, __name: &str) -> Option<serde_json::Value> {
        let mut __cmds = self.0.borrow_mut();
        if let Some(__pos) = __cmds.iter().position(|__c| {
            __c.get("name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                == __name
        }) {
            Some(__cmds.remove(__pos))
        } else {
            None
        }
    }
    fn get_commands(&self) -> Vec<serde_json::Value> {
        self.0.borrow().clone()
    }
}
impl PartialEq for __XlateCommandTree {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateCommandTree {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateCommandTree {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<CommandTree commands={}>", self.0.borrow().len())
    }
}
#[allow(dead_code)]
struct __XlateBotInner {
    command_prefix: serde_json::Value,
    cogs: Vec<serde_json::Value>,
    commands: Vec<serde_json::Value>,
    app_commands: std::rc::Rc<std::cell::RefCell<Vec<serde_json::Value>>>,
    listeners: Vec<serde_json::Value>,
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateBot(std::rc::Rc<std::cell::RefCell<__XlateBotInner>>);
#[allow(dead_code)]
impl __XlateBot {
    fn new(command_prefix: serde_json::Value, help_command: bool) -> Self {
        let mut __commands: Vec<serde_json::Value> = Vec::new();
        if help_command {
            // discord.py's default help command, registered before
            // any cog command (oracle-measured metadata).
            let mut __m = serde_json::Map::new();
            __m.insert("name".to_string(), serde_json::json!("help"));
            __m.insert("aliases".to_string(), serde_json::json!([]));
            __m.insert("help".to_string(), serde_json::json!("Shows this message"));
            __m.insert("brief".to_string(), serde_json::Value::Null);
            __m.insert("description".to_string(), serde_json::json!(""));
            __m.insert("usage".to_string(), serde_json::Value::Null);
            __m.insert("hidden".to_string(), serde_json::json!(false));
            __m.insert("enabled".to_string(), serde_json::json!(true));
            __m.insert(
                "params".to_string(),
                serde_json::json!([{
                    "name": "command",
                    "annotation": "Optional[str]",
                    "required": false,
                    "has_default": true,
                    "default": null,
                }]),
            );
            __commands.push(serde_json::Value::Object(__m));
        }
        Self(std::rc::Rc::new(std::cell::RefCell::new(__XlateBotInner {
            command_prefix,
            cogs: Vec::new(),
            commands: __commands,
            app_commands: std::rc::Rc::new(std::cell::RefCell::new(Vec::new())),
            listeners: Vec::new(),
        })))
    }
    fn placeholder() -> Self {
        Self::new(serde_json::Value::Null, false)
    }
    fn add_cog(&self, __meta: serde_json::Value) {
        let __name = __meta
            .get("qualified_name")
            .and_then(|__v| __v.as_str())
            .unwrap_or_default()
            .to_string();
        let mut __b = self.0.borrow_mut();
        if __b.cogs.iter().any(|__c| {
            __c.get("qualified_name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                == __name
        }) {
            drop(__b);
            __xlate_raise(
                "ClientException",
                format!("Cog named '{}' already loaded", __name),
            );
        }
        if let Some(__arr) = __meta.get("commands").and_then(|__v| __v.as_array()) {
            __b.commands.extend(__arr.iter().cloned());
        }
        if let Some(__arr) = __meta.get("app_commands").and_then(|__v| __v.as_array()) {
            __b.app_commands.borrow_mut().extend(__arr.iter().cloned());
        }
        if let Some(__arr) = __meta.get("listeners").and_then(|__v| __v.as_array()) {
            for __l in __arr {
                let mut __m = serde_json::Map::new();
                __m.insert("cog".to_string(), serde_json::Value::String(__name.clone()));
                __m.insert("event".to_string(), __l.clone());
                __b.listeners.push(serde_json::Value::Object(__m));
            }
        }
        __b.cogs.push(__meta);
    }
    fn remove_cog(&self, __name: &str) -> Option<serde_json::Value> {
        let mut __b = self.0.borrow_mut();
        let __pos = __b.cogs.iter().position(|__c| {
            __c.get("qualified_name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                == __name
        })?;
        let __meta = __b.cogs.remove(__pos);
        if let Some(__arr) = __meta.get("commands").and_then(|__v| __v.as_array()) {
            let __names: Vec<String> = __arr
                .iter()
                .filter_map(|__c| {
                    __c.get("name")
                        .and_then(|__v| __v.as_str())
                        .map(|__s| __s.to_string())
                })
                .collect();
            __b.commands.retain(|__c| {
                !__names.contains(
                    &__c.get("name")
                        .and_then(|__v| __v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                )
            });
        }
        if let Some(__arr) = __meta.get("app_commands").and_then(|__v| __v.as_array()) {
            let __names: Vec<String> = __arr
                .iter()
                .filter_map(|__c| {
                    __c.get("name")
                        .and_then(|__v| __v.as_str())
                        .map(|__s| __s.to_string())
                })
                .collect();
            __b.app_commands.borrow_mut().retain(|__c| {
                !__names.contains(
                    &__c.get("name")
                        .and_then(|__v| __v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                )
            });
        }
        __b.listeners.retain(|__l| {
            __l.get("cog")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                != __name
        });
        Some(__meta)
    }
    fn get_cog_meta(&self, __name: &str) -> Option<serde_json::Value> {
        self.0
            .borrow()
            .cogs
            .iter()
            .find(|__c| {
                __c.get("qualified_name")
                    .and_then(|__v| __v.as_str())
                    .unwrap_or_default()
                    == __name
            })
            .cloned()
    }
    fn get_cogs(&self) -> serde_json::Value {
        let __b = self.0.borrow();
        let mut __m = serde_json::Map::new();
        for __c in &__b.cogs {
            let __name = __c
                .get("qualified_name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                .to_string();
            __m.insert(__name, __c.clone());
        }
        serde_json::Value::Object(__m)
    }
    fn get_command_prefix(&self) -> serde_json::Value {
        self.0.borrow().command_prefix.clone()
    }
    fn get_tree(&self) -> __XlateCommandTree {
        __XlateCommandTree(self.0.borrow().app_commands.clone())
    }
    fn registration_snapshot(&self) -> serde_json::Value {
        let __b = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("command_prefix".to_string(), __b.command_prefix.clone());
        __m.insert(
            "cogs".to_string(),
            serde_json::Value::Array(
                __b.cogs
                    .iter()
                    .map(|__c| {
                        __c.get("qualified_name")
                            .cloned()
                            .unwrap_or(serde_json::Value::Null)
                    })
                    .collect(),
            ),
        );
        __m.insert(
            "commands".to_string(),
            serde_json::Value::Array(__b.commands.clone()),
        );
        __m.insert(
            "app_commands".to_string(),
            serde_json::Value::Array(__b.app_commands.borrow().clone()),
        );
        __m.insert(
            "listeners".to_string(),
            serde_json::Value::Array(__b.listeners.clone()),
        );
        serde_json::Value::Object(__m)
    }
}
impl PartialEq for __XlateBot {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateBot {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateBot {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Bot cogs={}>", self.0.borrow().cogs.len())
    }
}
// Opaque transport values: only their identity as command
// callback parameters is modelled.
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
struct __XlateContext;
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
struct __XlateInteraction;
impl std::fmt::Display for __XlateContext {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Context>")
    }
}
impl std::fmt::Display for __XlateInteraction {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Interaction>")
    }
}

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `importlib` has no Rust mapping (core/support/server_assist/cog.py:4:0)

// UNIMPLEMENTED: import `inspect` has no Rust mapping (core/support/server_assist/cog.py:5:0)

// import logging (mapped)

// typing import (Any) (erased)

// import discord (subset mapped)

// import discord.ext (subset mapped)

// project import `core.support` resolved via crate::

pub use crate::core::support::panel_v2::as_panel_v2;
// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): edit_panel_v2 (core/support/server_assist/cog.py:13:0)

pub use crate::core::support::messages::feature_not_loaded;
pub use crate::core::support::messages::ASSIST_MANAGE_REQUIRED;

pub use crate::core::support::server_assist::discover_features;
pub use crate::core::support::server_assist::has_manage_permission;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.server_assist.cog"))
}

#[derive(Clone)]
pub struct ServerAssistCog {
    pub __base: __XlateCog,
    pub bot: __XlateBot,
    pub features: Vec<crate::core::support::server_assist::Feature>,
    pub by_key: HashMap<String, crate::core::support::server_assist::Feature>,
    pub modules: Value,
    pub _feature_tasks: Vec<Value>,
}
impl ServerAssistCog {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateCog::new({
                let mut __m = serde_json::Map::new();
                __m.insert(
                    "qualified_name".to_string(),
                    serde_json::Value::String("ServerAssistCog".to_string()),
                );
                __m.insert(
                    "description".to_string(),
                    serde_json::Value::String(
                        "Loads feature modules and forwards Discord events to them.".to_string(),
                    ),
                );
                __m.insert("commands".to_string(), serde_json::Value::Array(vec![]));
                __m.insert("app_commands".to_string(), serde_json::Value::Array(vec![]));
                __m.insert(
                    "listeners".to_string(),
                    serde_json::Value::Array(vec![
                        serde_json::Value::String("on_member_join".to_string()),
                        serde_json::Value::String("on_member_remove".to_string()),
                        serde_json::Value::String("on_raw_reaction_add".to_string()),
                        serde_json::Value::String("on_raw_reaction_remove".to_string()),
                        serde_json::Value::String("on_raw_message_delete".to_string()),
                        serde_json::Value::String("on_message_delete".to_string()),
                        serde_json::Value::String("on_guild_role_create".to_string()),
                        serde_json::Value::String("on_guild_role_delete".to_string()),
                        serde_json::Value::String("on_guild_channel_create".to_string()),
                        serde_json::Value::String("on_guild_channel_delete".to_string()),
                        serde_json::Value::String("on_invite_create".to_string()),
                        serde_json::Value::String("on_invite_delete".to_string()),
                        serde_json::Value::String("on_message".to_string()),
                        serde_json::Value::String("on_voice_state_update".to_string()),
                        serde_json::Value::String("on_interaction".to_string()),
                    ]),
                );
                serde_json::Value::Object(__m)
            }),
            bot: __XlateBot::placeholder(),
            features: Vec::new(),
            by_key: std::collections::HashMap::new(),
            modules: serde_json::Value::Null,
            _feature_tasks: Vec::new(),
        }
    }
    pub fn new(bot: __XlateBot) -> Self {
        let mut __this = Self::__xlate_placeholder();
        __this.bot = bot.clone();
        __this.features = discover_features(true);
        __this.by_key = __this
            .features
            .iter()
            .map(|feature| (((*feature).key).clone(), (*feature)))
            .collect::<std::collections::HashMap<_, _>>();
        __this.modules = serde_json::Value::Object(vec![].into_iter().collect());
        __this._feature_tasks = {
            let __src: Vec<String> = (vec![]);
            __src
                .into_iter()
                .map(|__x| serde_json::to_value(&(__x)).unwrap())
                .collect::<Vec<Value>>()
        };
        for feature in __this.features {
            {
                __xlate_install_exc_hook();
                let mut __try_ret_1: Option<()> = None;
                let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_0 =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                        __this.modules[feature.key] =
                            serde_json::to_value(&(importlib.import_module(feature.module_name)))
                                .unwrap();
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
                                let __h_res_3 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<()> {
                                        __data_logger().exception(&format!(
                                            "サーバーアシスト機能を読み込めませんでした: {}",
                                            feature.key
                                        ));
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
        }
        __this
    }
    pub fn __xlate_cog_meta(&self) -> serde_json::Value {
        self.__base.meta.clone()
    }
    pub fn get_qualified_name(&self) -> String {
        "ServerAssistCog".to_string()
    }
    pub fn get_description(&self) -> String {
        "Loads feature modules and forwards Discord events to them.".to_string()
    }
    pub async fn cog_load(&self) {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_5: Option<()> = None;
            let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_4 = __xlate_catch_future((async || -> Option<()> {
                (crate::core::support::guild_settings::get_store().ensure_loaded()).await;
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
                                || -> Option<()> {
                                    __data_logger().exception(&format!(
                                        "{}",
                                        "サーバーアシスト設定の読み込みに失敗しました"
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
        for module in self.modules.as_object().unwrap().values() {
            for name in {
                let __t = (("register_views".to_string(), "start_tasks".to_string()));
                vec![__t.0.clone(), __t.1.clone()].into_iter()
            } {
                let mut hook = getattr(module, name, ());
                if {
                    let _ = &hook;
                    false
                } {
                    {
                        __xlate_install_exc_hook();
                        let mut __try_ret_9: Option<()> = None;
                        let mut __try_pend_10: Option<Box<dyn std::any::Any + Send>> = None;
                        let __try_res_8 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<()> {
                                hook(self);
                                None
                            },
                        ));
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
                                                __data_logger().exception(&format!(
                                                    "サーバーアシストの {} に失敗しました",
                                                    name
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
                            return;
                        }
                    }
                }
            }
        }
    }
    pub async fn cog_unload(&self) {
        for task in self._feature_tasks {
            task.cancel();
        }
        for (key, module) in self.modules.as_object().unwrap().iter() {
            let mut hook = module
                .get("shutdown")
                .cloned()
                .unwrap_or(serde_json::to_value(&(())).unwrap());
            if !({
                let _ = &hook;
                false
            }) {
                continue;
            }
            {
                __xlate_install_exc_hook();
                let mut __try_ret_13: Option<()> = None;
                let mut __try_pend_14: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_12 = __xlate_catch_future((async || -> Option<()> {
                    let mut result = hook(self);
                    if inspect.isawaitable(result) {
                        (result).await;
                    }
                    None
                })())
                .await;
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
                                let __h_res_15 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<()> {
                                        __data_logger().exception(&format!(
                                            "サーバーアシストの shutdown に失敗しました: {}",
                                            key
                                        ));
                                        None
                                    }),
                                );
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
                    return;
                }
            }
        }
    }
    // UNIMPLEMENTED: return type of `show_panel_edit` cannot be determined uniquely from its return statements (core/support/server_assist/cog.py:63:4)
    // UNIMPLEMENTED: function `show_feature` has unannotated parameter(s): interaction (core/support/server_assist/cog.py:99:4)
    // UNIMPLEMENTED: function `show_feature_preset` has unannotated parameter(s): interaction (core/support/server_assist/cog.py:118:4)
    // UNIMPLEMENTED: function `_delegate` has unannotated parameter(s): interaction (core/support/server_assist/cog.py:148:4)
    // UNIMPLEMENTED: function `handle_level_rewards` has unannotated parameter(s): guild, member (core/support/server_assist/cog.py:156:4)
    // UNIMPLEMENTED: function `handle_temp_voice_action` has unannotated parameter(s): interaction (core/support/server_assist/cog.py:162:4)
    // UNIMPLEMENTED: function `handle_suggestion_create` has unannotated parameter(s): interaction (core/support/server_assist/cog.py:165:4)
    // UNIMPLEMENTED: function `handle_suggestion_vote` has unannotated parameter(s): interaction (core/support/server_assist/cog.py:168:4)
    // UNIMPLEMENTED: function `handle_application_create` has unannotated parameter(s): interaction (core/support/server_assist/cog.py:171:4)
    // UNIMPLEMENTED: function `handle_application_review` has unannotated parameter(s): interaction (core/support/server_assist/cog.py:174:4)
    // UNIMPLEMENTED: function `handle_poll_create` has unannotated parameter(s): interaction (core/support/server_assist/cog.py:176:4)
    // UNIMPLEMENTED: function `handle_poll_vote` has unannotated parameter(s): interaction, values (core/support/server_assist/cog.py:179:4)
    // UNIMPLEMENTED: function `handle_poll_close` has unannotated parameter(s): interaction (core/support/server_assist/cog.py:182:4)
    // UNIMPLEMENTED: function `handle_poll_refresh` has unannotated parameter(s): interaction (core/support/server_assist/cog.py:185:4)
    // UNIMPLEMENTED: function `handle_event_create` has unannotated parameter(s): interaction (core/support/server_assist/cog.py:188:4)
    // UNIMPLEMENTED: function `handle_event_rsvp` has unannotated parameter(s): interaction, choice (core/support/server_assist/cog.py:191:4)
    // UNIMPLEMENTED: function `handle_event_close` has unannotated parameter(s): interaction (core/support/server_assist/cog.py:194:4)
    // UNIMPLEMENTED: function `handle_event_refresh` has unannotated parameter(s): interaction (core/support/server_assist/cog.py:197:4)
    pub async fn _dispatch(&self, hook: String, args: Vec<Value>) {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_17: Option<()> = None;
            let mut __try_pend_18: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_16 = __xlate_catch_future((async || -> Option<()> {
                (crate::core::support::guild_settings::get_store().ensure_loaded()).await;
                None
            })())
            .await;
            match __try_res_16 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_17 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_19 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<()> {
                                    __data_logger().exception(&format!(
                                        "{}",
                                        "サーバーアシスト設定の読み直しに失敗しました"
                                    ));
                                    None
                                }),
                            );
                            match __h_res_19 {
                                Ok(__hr) => {
                                    __try_ret_17 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_18 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_18 = Some(__payload);
                        }
                    } else {
                        __try_pend_18 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_18 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_17 {
                return;
            }
        }
        for (key, module) in self.modules.as_object().unwrap().iter() {
            let mut callback = getattr(module, hook, ());
            if callback.is_none() {
                continue;
            }
            {
                __xlate_install_exc_hook();
                let mut __try_ret_21: Option<()> = None;
                let mut __try_pend_22: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_20 = __xlate_catch_future((async || -> Option<()> {
                    (callback(
                        self,
                        todo!("UNIMPLEMENTED: starred unpacking expression is unsupported"),
                    ))
                    .await;
                    None
                })())
                .await;
                match __try_res_20 {
                    Ok(__r) => {
                        if __r.is_some() {
                            __try_ret_21 = __r;
                        } else {
                        }
                    }
                    Err(__payload) => {
                        if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                            let __exc = __exc.clone();
                            if __xlate_exc_matches(&__exc, "Exception") {
                                let __h_res_23 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<()> {
                                        __data_logger().exception(&format!(
                                            "サーバーアシストの {} 処理に失敗しました: {}",
                                            hook, key
                                        ));
                                        None
                                    }),
                                );
                                match __h_res_23 {
                                    Ok(__hr) => {
                                        __try_ret_21 = __hr;
                                    }
                                    Err(__hp) => {
                                        __try_pend_22 = Some(__hp);
                                    }
                                }
                            } else {
                                __try_pend_22 = Some(__payload);
                            }
                        } else {
                            __try_pend_22 = Some(__payload);
                        }
                    }
                }
                if let Some(__p) = __try_pend_22 {
                    std::panic::resume_unwind(__p);
                }
                if let Some(__v) = __try_ret_21 {
                    return;
                }
            }
        }
    }
    // UNIMPLEMENTED: function `on_member_join` has unannotated parameter(s): member (core/support/server_assist/cog.py:220:4)
    // UNIMPLEMENTED: function `on_member_remove` has unannotated parameter(s): member (core/support/server_assist/cog.py:224:4)
    // UNIMPLEMENTED: function `on_raw_reaction_add` has unannotated parameter(s): payload (core/support/server_assist/cog.py:228:4)
    // UNIMPLEMENTED: function `on_raw_reaction_remove` has unannotated parameter(s): payload (core/support/server_assist/cog.py:232:4)
    // UNIMPLEMENTED: function `on_raw_message_delete` has unannotated parameter(s): payload (core/support/server_assist/cog.py:236:4)
    // UNIMPLEMENTED: function `on_message_delete` has unannotated parameter(s): message (core/support/server_assist/cog.py:240:4)
    // UNIMPLEMENTED: function `on_guild_role_create` has unannotated parameter(s): role (core/support/server_assist/cog.py:244:4)
    // UNIMPLEMENTED: function `on_guild_role_delete` has unannotated parameter(s): role (core/support/server_assist/cog.py:248:4)
    pub async fn on_guild_channel_create(&self, channel: GuildChannel) {
        (self._dispatch("on_guild_channel_create".to_string(), vec![channel])).await;
    }
    pub async fn on_guild_channel_delete(&self, channel: GuildChannel) {
        (self._dispatch("on_guild_channel_delete".to_string(), vec![channel])).await;
    }
    // UNIMPLEMENTED: function `on_invite_create` has unannotated parameter(s): invite (core/support/server_assist/cog.py:260:4)
    // UNIMPLEMENTED: function `on_invite_delete` has unannotated parameter(s): invite (core/support/server_assist/cog.py:264:4)
    // UNIMPLEMENTED: function `on_message` has unannotated parameter(s): message (core/support/server_assist/cog.py:268:4)
    // UNIMPLEMENTED: function `on_voice_state_update` has unannotated parameter(s): member, before, after (core/support/server_assist/cog.py:272:4)
    // UNIMPLEMENTED: function `on_interaction` has unannotated parameter(s): interaction (core/support/server_assist/cog.py:276:4)
}

pub async fn setup(bot: __XlateBot) {
    {
        let __bot = bot.clone();
        __bot.add_cog(ServerAssistCog::new(bot).__xlate_cog_meta())
    };
}

fn main() {}
