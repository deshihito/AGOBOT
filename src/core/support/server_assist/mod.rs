//! ProBot-compatible server assist features, grouped under /support.
//!
//! Each feature lives in ``core.support.server_assist.features`` and exports a
//! ``FEATURE`` object plus optional event hooks.  The small registry below lets
//! us add a feature without adding another top-level slash command.

pub mod cog;
pub mod features;
pub mod ui;

use std::collections::HashMap;

use serde_json::Value;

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
fn __str_of(v: &serde_json::Value) -> String {
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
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

// UNIMPLEMENTED: import `importlib` has no Rust mapping (core/support/server_assist/__init__.py:9:0)

// import logging (mapped)

// UNIMPLEMENTED: import `pkgutil` has no Rust mapping (core/support/server_assist/__init__.py:11:0)

// import dataclasses (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: project import `core.channel_safety` has unresolved symbol(s): is_hidden_channel (core/support/server_assist/__init__.py:15:0)

// project import `core.support` resolved via crate::

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.server_assist"))
}

pub const SECTION_PREFIX: &str = "assist_";

pub const FEATURE_PACKAGE: &str = "core.support.server_assist.features";

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Feature {
    pub key: String,
    pub label: String,
    pub description: String,
    pub order: i64,
    pub module_name: String,
}
impl std::fmt::Display for Feature {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "Feature(")?;
        write!(
            __f,
            "key='{}'",
            self.key.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "label='{}'",
            self.label.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "description='{}'",
            self.description.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "order={}", self.order)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "module_name='{}'",
            self.module_name.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ")")
    }
}
impl Feature {
    pub fn __xlate_placeholder() -> Self {
        Self {
            key: String::new(),
            label: String::new(),
            description: String::new(),
            order: 0i64,
            module_name: String::new(),
        }
    }
    pub fn new(
        key: String,
        label: String,
        description: String,
        order: i64,
        module_name: String,
    ) -> Self {
        Self {
            key,
            label,
            description,
            order,
            module_name,
        }
    }
    // UNIMPLEMENTED: return type of `build_view` cannot be determined uniquely from its return statements (core/support/server_assist/__init__.py:34:4)
}

pub fn section(key: String) -> String {
    format!("{}{}", SECTION_PREFIX, key)
}

pub fn get_settings(guild_id: i64, key: String) -> Value {
    crate::core::support::guild_settings::get_store().get(guild_id, section(key))
}

pub async fn update_settings(guild_id: i64, key: String, values: HashMap<String, Value>) -> Value {
    (todo!("UNIMPLEMENTED: keyword arguments are not supported")).await
}

pub fn has_manage_permission(interaction: &Value) -> bool {
    let mut permissions = {
        let _ = &interaction
            .get("user")
            .cloned()
            .unwrap_or(serde_json::to_value(&(())).unwrap());
        ()
    };
    {
        let _ = &permissions;
        false
    }
    || {
        let _ = &permissions;
        false
    }
}

pub fn as_int(value: &Value) -> Option<i64> {
    (if (value.is_boolean() || value.is_i64() || value.is_u64())
        && !({
            let _ = &{
                let __v = &(value);
                if let Some(__b) = __v.as_bool() {
                    __b as i64
                } else {
                    __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                }
            };
            false
        })
    {
        Some({
            let __v = &(value);
            if let Some(__b) = __v.as_bool() {
                __b as i64
            } else {
                __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
            }
        })
    } else {
        {
            let _ = (());
            None
        }
    })
    .map(|__x| (__x).as_i64().unwrap())
}

pub fn register_persistent_views(cog: &Value, failure_log: String, view_factories: Vec<Value>) {
    let mut add_view = {
        let _ = &cog
            .get("bot")
            .cloned()
            .unwrap_or(serde_json::to_value(&(())).unwrap());
        ()
    };
    if !({
        let _ = &add_view;
        false
    }) {
        return;
    }
    for factory in view_factories {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<()> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    add_view(factory(cog));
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
                                    __data_logger().exception(&format!("{}", failure_log));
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
}

pub fn usable_text_channels(guild: &Value) -> Vec<Value> {
    let mut me = guild
        .get("me")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    let mut channels = {
        let __v = (guild
            .get("text_channels")
            .cloned()
            .unwrap_or(serde_json::to_value(&(Vec::<serde_json::Value>::new())).unwrap()))
        .clone();
        if !(__v).is_empty() {
            __v
        } else {
            vec![]
        }
    }
    .iter()
    .cloned()
    .collect::<Vec<_>>();
    let mut usable: Vec<Value> = Vec::<serde_json::Value>::new();
    for channel in channels {
        if is_hidden_channel(channel) {
            continue;
        }
        if me.is_some() {
            // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (perms) escape into enclosing scope (core/support/server_assist/__init__.py:90:12)
        }
        usable.push(serde_json::to_value(&(channel.clone())).unwrap());
    }
    __xlate_slice_vec(&usable, None, Some(25 as i64), None)
}

pub fn can_assign_roles(interaction: &Value, guild: &Value, role_ids: Vec<i64>) -> bool {
    let mut permissions = {
        let _ = &interaction
            .get("user")
            .cloned()
            .unwrap_or(serde_json::to_value(&(())).unwrap());
        ()
    };
    if {
        let _ = &permissions;
        false
    } {
        return true;
    }
    if !({
        let _ = &permissions;
        false
    }) {
        return false;
    }
    let mut top_role = {
        let _ = &interaction
            .get("user")
            .cloned()
            .unwrap_or(serde_json::to_value(&(())).unwrap());
        ()
    };
    if top_role.is_none() {
        return true;
    }
    for role_id in role_ids {
        let mut role = if guild.is_some() {
            guild.get_role((role_id as i64))
        } else {
            ()
        };
        if role.is_none() {
            continue;
        }
        {
            __xlate_install_exc_hook();
            let mut __try_ret_7: Option<bool> = None;
            let mut __try_pend_8: Option<Box<dyn std::any::Any + Send>> = None;
            let mut __try_jump_5: u8 = 0;
            let __try_res_6 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<bool> {
                    if role >= top_role {
                        return Some(false);
                    }
                    None
                }));
            match __try_res_6 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_7 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "TypeError") {
                            let __h_res_9 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<bool> {
                                    {
                                        __try_jump_5 = 2;
                                        return None;
                                    }
                                    None
                                },
                            ));
                            match __h_res_9 {
                                Ok(__hr) => {
                                    __try_ret_7 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_8 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_8 = Some(__payload);
                        }
                    } else {
                        __try_pend_8 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_8 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_7 {
                return __v;
            }
            if __try_jump_5 == 1 {
                break;
            } else if __try_jump_5 == 2 {
                continue;
            }
        }
    }
    true
}

pub fn format_template(template: String, member: &Value, guild: &Value) -> String {
    let mut text = if __truthy(
        &({
            let __v = ({
                let _ = &template;
                true
            })
            .clone();
            if __v {
                serde_json::to_value(&(template.trim().to_string())).unwrap()
            } else {
                serde_json::to_value(&(__v)).unwrap()
            }
        }),
    ) {
        template
    } else {
        "".to_string()
    };
    let mut values = serde_json::Value::Object(
        vec![
            (
                ("{user}").to_string(),
                serde_json::to_value(
                    &({
                        let __v = (member
                            .get("mention")
                            .cloned()
                            .unwrap_or(serde_json::to_value(&(())).unwrap()))
                        .clone();
                        if {
                            let _ = (__v);
                            false
                        } {
                            __v
                        } else {
                            format!(
                                "<@{}>",
                                member
                                    .get("id")
                                    .cloned()
                                    .unwrap_or(serde_json::to_value(&(0)).unwrap())
                            )
                        }
                    }),
                )
                .unwrap(),
            ),
            (
                ("{name}").to_string(),
                serde_json::to_value(
                    &({
                        let __v = (member
                            .get("display_name")
                            .cloned()
                            .unwrap_or(serde_json::to_value(&(())).unwrap()))
                        .clone();
                        if {
                            let _ = (__v);
                            false
                        } {
                            __v
                        } else {
                            member
                                .get("name")
                                .cloned()
                                .unwrap_or(serde_json::to_value(&("メンバー")).unwrap())
                        }
                    }),
                )
                .unwrap(),
            ),
            (
                ("{id}").to_string(),
                serde_json::to_value(
                    &(format!(
                        "{}",
                        member
                            .get("id")
                            .cloned()
                            .unwrap_or(serde_json::to_value(&("")).unwrap())
                    )),
                )
                .unwrap(),
            ),
            (
                ("{server}").to_string(),
                serde_json::to_value(
                    &(guild
                        .get("name")
                        .cloned()
                        .unwrap_or(serde_json::to_value(&("サーバー")).unwrap())),
                )
                .unwrap(),
            ),
            (
                ("{count}").to_string(),
                serde_json::to_value(
                    &(format!("{}", {
                        let __v = (guild
                            .get("member_count")
                            .cloned()
                            .unwrap_or(serde_json::to_value(&("")).unwrap()))
                        .clone();
                        if !(__v).is_empty() {
                            __v
                        } else {
                            ""
                        }
                    })),
                )
                .unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    );
    for (placeholder, value) in values.as_object().unwrap().iter() {
        text = text.replace(&placeholder, &__str_of(&value));
    }
    __xlate_slice_str(&text, None, Some(2000 as i64), None)
}

pub fn __global__features() -> &'static std::sync::Mutex<Option<Vec<Feature>>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<Vec<Feature>>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn discover_features(refresh: bool) -> Vec<Feature> {
    if __global__features().lock().unwrap().clone().is_some() && !(refresh) {
        return __global__features()
            .lock()
            .unwrap()
            .clone()
            .into_iter()
            .collect::<Vec<_>>();
    }
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (_features, package) escape into enclosing scope (core/support/server_assist/__init__.py:151:4)
    let mut found: Vec<Feature> = Vec::<Feature>::new();
    for info in {
        let mut __v = pkgutil.iter_modules(package.__path__).clone();
        let __kf = |item| item.name;
        __v.sort_by(|__a, __b| {
            __kf(__a)
                .partial_cmp(&__kf(__b))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        if false {
            __v.reverse();
        }
        __v
    } {
        if info.name.startswith("_") {
            continue;
        }
        let mut module_name = format!("{}.{}", FEATURE_PACKAGE, info.name);
        // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (feature, module) escape into enclosing scope (core/support/server_assist/__init__.py:163:8)
    }
    *__global__features().lock().unwrap() = Some({
        let mut __v = found.clone();
        let __kf = |item| (item.order, item.label);
        __v.sort_by(|__a, __b| {
            __kf(__a)
                .partial_cmp(&__kf(__b))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        if false {
            __v.reverse();
        }
        __v
    });
    __global__features()
        .lock()
        .unwrap()
        .clone()
        .into_iter()
        .collect::<Vec<_>>()
}

pub fn find_feature(key: String) -> Option<Feature> {
    for feature in discover_features(false) {
        if feature.key == key {
            return Some(feature);
        }
    }
    {
        None
    }
}

fn main() {}
