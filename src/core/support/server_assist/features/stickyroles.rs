//! Sticky roles: restore a member's roles when they rejoin.

use std::collections::HashMap;

use serde_json::Value;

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

// import logging (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/server_assist/features/stickyroles.py:7:0)

pub use crate::core::support::server_assist::get_settings;
pub use crate::core::support::server_assist::update_settings;
pub use crate::core::support::server_assist::Feature;

pub use crate::core::support::server_assist::ui::notice_line;
pub use crate::core::support::server_assist::ui::AssistFeatureView;

// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): AssistChannelSelect, AssistToggleButton, required_field (core/support/server_assist/features/stickyroles.py:11:0)

pub use crate::core::support::messages::ASSIST_MANAGE_REQUIRED;

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (core/support/server_assist/features/stickyroles.py:13:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.server_assist.features.stickyroles"))
}

pub const KEY: &str = "stickyroles";

pub const MAX_ROLES: i64 = 25;

pub fn __global__entries() -> &'static std::sync::Mutex<Option<KVStore>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<KVStore>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn __global__cache() -> &'static std::sync::Mutex<Option<HashMap<String, Vec<i64>>>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<HashMap<String, Vec<i64>>>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn reset_cache() {
    *__global__entries().lock().unwrap() = None;
    *__global__cache().lock().unwrap() = None;
}

pub fn _store() -> KVStore {
    if __global__entries().lock().unwrap().clone().is_none() {
        *__global__entries().lock().unwrap() = Some(KVStore("server_assist_stickyroles"));
    }
    __global__entries().lock().unwrap().clone().unwrap()
}

pub async fn _cache_data() -> HashMap<String, Vec<i64>> {
    if __global__cache().lock().unwrap().clone().is_none() {
        *__global__cache().lock().unwrap() = Some(dict((_store().load_all()).await));
    }
    __global__cache().lock().unwrap().clone().unwrap()
}

pub fn _key(guild_id: i64, user_id: i64) -> String {
    format!("{}:{}", guild_id, user_id)
}

pub fn settings(guild_id: i64) -> Value {
    let mut raw = get_settings(guild_id, KEY.to_string());
    serde_json::Value::Object(
        vec![
            (
                ("enabled").to_string(),
                serde_json::to_value(
                    &(__truthy(&__get_or(
                        &raw,
                        "enabled",
                        serde_json::to_value(&(false)).unwrap(),
                    ))),
                )
                .unwrap(),
            ),
            (
                ("ignore_bots").to_string(),
                serde_json::to_value(
                    &(__truthy(&__get_or(
                        &raw,
                        "ignore_bots",
                        serde_json::to_value(&(true)).unwrap(),
                    ))),
                )
                .unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

pub fn _assignable_roles(guild: &Value, roles: Vec<Value>) -> Vec<Value> {
    let mut top = {
        let _ = &guild
            .get("me")
            .cloned()
            .unwrap_or(serde_json::to_value(&(())).unwrap());
        ()
    };
    let mut result: Vec<Value> = Vec::new();
    for role in roles {
        if role.is_none()
            || (role
                .get("is_default")
                .cloned()
                .unwrap_or(serde_json::to_value(&(|| false)).unwrap()))()
            || role
                .get("managed")
                .cloned()
                .unwrap_or(serde_json::to_value(&(false)).unwrap())
        {
            continue;
        }
        if top.is_some() {
            // UNIMPLEMENTED: `break`/`continue` inside `try`/`except` targeting an enclosing loop is unsupported (core/support/server_assist/features/stickyroles.py:71:12)
        }
        if !result.contains(&role) {
            result.push(role);
        }
    }
    __xlate_slice_vec(&result, None, Some(MAX_ROLES as i64), None)
}

pub async fn on_member_remove(cog: &Value, member: &Value) {
    let mut current = settings(member.guild.id);
    if !(__truthy(
        &(current)
            .get("enabled")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "enabled")))
            .clone(),
    )) || ({
        let __v = ((current)
            .get("ignore_bots")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "ignore_bots")))
            .clone())
        .clone();
        if __truthy(&__v) {
            member
                .get("bot")
                .cloned()
                .unwrap_or(serde_json::to_value(&(false)).unwrap())
        } else {
            __v
        }
    }) {
        return;
    }
    let mut roles = _assignable_roles(
        member.guild,
        {
            let __v = (member
                .get("roles")
                .cloned()
                .unwrap_or(serde_json::to_value(&(vec![])).unwrap()))
            .clone();
            if !__v.is_empty() {
                __v
            } else {
                vec![]
            }
        }
        .iter()
        .cloned()
        .collect::<Vec<_>>(),
    );
    let mut role_ids = roles
        .iter()
        .map(|role| ((*role).id as i64))
        .collect::<Vec<_>>();
    let mut cache = (_cache_data()).await;
    let mut key = _key(member.guild.id, member.id);
    if !(role_ids).is_empty() {
        cache.insert(key, role_ids);
        (_store().set(key, role_ids)).await;
    } else {
        cache.remove(&key).unwrap_or(());
        (_store().delete(key)).await;
    }
}

pub async fn on_member_join(cog: &Value, member: &Value) {
    let mut current = settings(member.guild.id);
    if !(__truthy(
        &(current)
            .get("enabled")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "enabled")))
            .clone(),
    )) || ({
        let __v = ((current)
            .get("ignore_bots")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "ignore_bots")))
            .clone())
        .clone();
        if __truthy(&__v) {
            member
                .get("bot")
                .cloned()
                .unwrap_or(serde_json::to_value(&(false)).unwrap())
        } else {
            __v
        }
    }) {
        return;
    }
    let mut cache = (_cache_data()).await;
    let mut key = _key(member.guild.id, member.id);
    let mut role_ids = cache.get(&key).cloned();
    if !((role_ids).is_some()) {
        return;
    }
    let mut roles = role_ids
        .into_iter()
        .map(|role_id| member.guild.get_role((role_id as i64)))
        .collect::<Vec<_>>();
    roles = _assignable_roles(member.guild, roles);
    // UNIMPLEMENTED: except handler for unmodeled exception `discord.Forbidden` is unsupported (inheritance hierarchy cannot be verified statically) (core/support/server_assist/features/stickyroles.py:108:4)
    cache.remove(&key).unwrap_or(());
    (_store().delete(key)).await;
}

// UNIMPLEMENTED: class StickySettingsView: inheritance from AssistFeatureView is not supported in v1 (core/support/server_assist/features/stickyroles.py:118:0)

pub fn build_view(cog: &Value, guild_id: i64) -> StickySettingsView {
    StickySettingsView::new(cog, guild_id)
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut FEATURE = Feature::new(
            KEY.to_string(),
            "ロール復元".to_string(),
            "退出したメンバーのロールを保存し、再参加時に戻します。".to_string(),
            130,
            "core.support.server_assist.features.stickyroles".to_string(),
        );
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
