//! !ai 用の OpenAI 互換 API プロバイダー切替。DSH は不要。

use std::collections::HashMap;

use std::collections::HashSet;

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
fn __xlate_parse_float(s: &str) -> f64 {
    match s.trim().parse::<f64>() {
        Ok(v) => v,
        Err(_) => __xlate_raise(
            "ValueError",
            format!("could not convert string to float: '{}'", s),
        ),
    }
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
#[derive(Clone, Debug)]
struct __XlateMatch {
    groups: Vec<Option<String>>,
    start: i64,
    end: i64,
}
impl __XlateMatch {
    fn group(&self, __i: i64) -> String {
        self.groups
            .get(__i as usize)
            .cloned()
            .flatten()
            .unwrap_or_default()
    }
    fn groups(&self) -> Vec<String> {
        self.groups
            .iter()
            .skip(1)
            .map(|__g| __g.clone().unwrap_or_default())
            .collect()
    }
    fn start(&self) -> i64 {
        self.start
    }
    fn end(&self) -> i64 {
        self.end
    }
    fn span(&self) -> (i64, i64) {
        (self.start, self.end)
    }
}
#[derive(Clone)]
struct __XlatePattern {
    re: regex::Regex,
}
impl __XlatePattern {
    fn new(__pat: &str) -> Self {
        let __translated = __pat.replace("(?P<", "(?<");
        Self {
            re: regex::Regex::new(&__translated).unwrap_or_else(|__e| panic!("re.error: {}", __e)),
        }
    }
    fn __captures(&self, __text: &str, __anchored: bool, __full: bool) -> Option<__XlateMatch> {
        let __caps = if __full {
            let __re = regex::Regex::new(&format!("^(?:{})$", self.re.as_str())).ok()?;
            __re.captures(__text)?
        } else if __anchored {
            let __re = regex::Regex::new(&format!("^(?:{})", self.re.as_str())).ok()?;
            __re.captures(__text)?
        } else {
            self.re.captures(__text)?
        };
        let __whole = __caps.get(0)?;
        let __groups: Vec<Option<String>> = (0..__caps.len())
            .map(|__i| __caps.get(__i).map(|__m| __m.as_str().to_string()))
            .collect();
        Some(__XlateMatch {
            groups: __groups,
            start: __text[..__whole.start()].chars().count() as i64,
            end: __text[..__whole.end()].chars().count() as i64,
        })
    }
    fn search(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, false, false)
    }
    fn match_(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, true, false)
    }
    fn fullmatch(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, false, true)
    }
    fn findall(&self, __text: &str) -> Vec<String> {
        if self.re.captures_len() > 1 {
            self.re
                .captures_iter(__text)
                .map(|__c| {
                    __c.get(1)
                        .map(|__m| __m.as_str().to_string())
                        .unwrap_or_default()
                })
                .collect()
        } else {
            self.re
                .find_iter(__text)
                .map(|__m| __m.as_str().to_string())
                .collect()
        }
    }
    fn findall_groups(&self, __text: &str) -> Vec<Vec<String>> {
        self.re
            .captures_iter(__text)
            .map(|__c| {
                (1..__c.len())
                    .map(|__i| {
                        __c.get(__i)
                            .map(|__m| __m.as_str().to_string())
                            .unwrap_or_default()
                    })
                    .collect()
            })
            .collect()
    }
    fn sub(&self, __repl: &str, __text: &str) -> String {
        let mut __translated = String::new();
        let mut __chars = __repl.chars().peekable();
        while let Some(__c) = __chars.next() {
            if __c == '\\' {
                match __chars.peek() {
                    Some(__d) if __d.is_ascii_digit() => {
                        __translated.push('$');
                        __translated.push(__chars.next().unwrap());
                    }
                    Some('g') => {
                        __chars.next();
                        if __chars.peek() == Some(&'<') {
                            __chars.next();
                            __translated.push('$');
                            while let Some(__n) = __chars.next() {
                                if __n == '>' {
                                    break;
                                }
                                __translated.push(__n);
                            }
                        } else {
                            __translated.push_str("$$g");
                        }
                    }
                    Some('\\') => {
                        __chars.next();
                        __translated.push_str("$$");
                    }
                    _ => __translated.push_str("$$"),
                }
            } else if __c == '$' {
                __translated.push_str("$$");
            } else {
                __translated.push(__c);
            }
        }
        self.re
            .replace_all(__text, __translated.as_str())
            .into_owned()
    }
    fn split(&self, __text: &str) -> Vec<String> {
        self.re.split(__text).map(|__s| __s.to_string()).collect()
    }
}

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import dataclasses (mapped)

// UNIMPLEMENTED: import `decimal` has no Rust mapping (core/general/ai/ai_provider_router.py:6:0)

// import logging (mapped)

// import os (mapped)

// import re (mapped)

// import time (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `aiohttp` has no Rust mapping (core/general/ai/ai_provider_router.py:13:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.general.ai.ai_provider_router"))
}

pub const AUTO_MODEL: &str = "ai/auto";

pub const COOLDOWN_SECONDS: i64 = 60;

pub const REQUEST_BUDGET_SECONDS: i64 = 90;

pub const BASE_URLS: &[(&str, &str)] = &[
    ("groq", "https://api.groq.com/openai/v1"),
    (
        "gemini",
        "https://generativelanguage.googleapis.com/v1beta/openai",
    ),
    ("openrouter", "https://openrouter.ai/api/v1"),
    ("cerebras", "https://api.cerebras.ai/v1"),
    ("sambanova", "https://api.sambanova.ai/v1"),
    ("deepseek", "https://api.deepseek.com/v1"),
    ("mistral", "https://api.mistral.ai/v1"),
    ("together", "https://api.together.xyz/v1"),
    ("fireworks", "https://api.fireworks.ai/inference/v1"),
    ("nvidia_nim", "https://integrate.api.nvidia.com/v1"),
    ("openai", "https://api.openai.com/v1"),
    ("apinex", "https://api.apinex.bond/v1"),
    ("numes", "https://api.numes.ai/api/v1"),
];

pub fn __data__cooldown_until() -> &'static HashMap<String, f64> {
    static DATA: std::sync::OnceLock<HashMap<String, f64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Route {
    pub name: String,
    pub model: String,
    pub base_url: String,
    pub api_key: String,
}
impl std::fmt::Display for Route {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "Route(")?;
        write!(
            __f,
            "name='{}'",
            self.name.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "model='{}'",
            self.model.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "base_url='{}'",
            self.base_url.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "api_key='{}'",
            self.api_key.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ")")
    }
}
impl Route {
    pub fn __xlate_placeholder() -> Self {
        Self {
            name: String::new(),
            model: String::new(),
            base_url: String::new(),
            api_key: String::new(),
        }
    }
    pub fn new(name: String, model: String, base_url: String, api_key: String) -> Self {
        Self {
            name,
            model,
            base_url,
            api_key,
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Answer {
    pub text: String,
    pub provider: String,
    pub model: String,
}
impl std::fmt::Display for Answer {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "Answer(")?;
        write!(
            __f,
            "text='{}'",
            self.text.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "provider='{}'",
            self.provider.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "model='{}'",
            self.model.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ")")
    }
}
impl Answer {
    pub fn __xlate_placeholder() -> Self {
        Self {
            text: String::new(),
            provider: String::new(),
            model: String::new(),
        }
    }
    pub fn new(text: String, provider: String, model: String) -> Self {
        Self {
            text,
            provider,
            model,
        }
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct ProviderHTTPError {
    pub message: String,
}
impl ProviderHTTPError {
    pub fn new(message: String) -> Self {
        Self { message }
    }
    pub fn __xlate_placeholder() -> Self {
        Self {
            message: String::new(),
        }
    }
}
impl std::fmt::Display for ProviderHTTPError {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct ModelNotAllowedError {
    pub message: String,
}
impl ModelNotAllowedError {
    pub fn new(message: String) -> Self {
        Self { message }
    }
    pub fn __xlate_placeholder() -> Self {
        Self {
            message: String::new(),
        }
    }
}
impl std::fmt::Display for ModelNotAllowedError {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

pub fn logical_model() -> String {
    std::env::var(&"AI_ROUTED_MODEL")
        .unwrap_or_else(|_| "".to_string())
        .trim()
        .to_string()
}

pub fn routes() -> Vec<Route> {
    let mut order = std::env::var(&"AI_PROVIDER_ORDER").unwrap_or_else(|_| "".to_string());
    let mut result: Vec<Route> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for raw_name in order
        .split(&",")
        .map(|__s| __s.to_string())
        .collect::<Vec<String>>()
    {
        let mut name = raw_name
            .trim()
            .to_string()
            .to_lowercase()
            .replace(&"-", &"_");
        if !((__XlatePattern::new(&"[a-z][a-z0-9_]*").fullmatch(&{
            let __v = (name).clone();
            if !(__v).is_empty() {
                __v
            } else {
                "".to_string()
            }
        }))
        .as_ref()
        .is_some_and(|__x| true))
            || seen.contains(&name)
        {
            continue;
        }
        if name.as_str() == "logfare" {
            continue;
        }
        {
            seen.insert(serde_json::to_value(&(name)).unwrap());
        };
        let mut prefix = format!("AI_{}", name.to_uppercase());
        let mut key = {
            let __v = (std::env::var(&format!("{}_API_KEY", prefix))
                .unwrap_or_else(|_| "".to_string())
                .trim()
                .to_string())
            .clone();
            if !(__v).is_empty() {
                __v
            } else {
                std::env::var(&format!("{}_API_KEY", name.to_uppercase()))
                    .unwrap_or_else(|_| "".to_string())
                    .trim()
                    .to_string()
            }
        };
        let mut model = {
            let __v = (std::env::var(&format!("{}_MODEL", prefix))
                .unwrap_or_else(|_| "".to_string())
                .trim()
                .to_string())
            .clone();
            if !(__v).is_empty() {
                __v
            } else {
                logical_model()
            }
        };
        let mut base_url = {
            let __v = (std::env::var(&format!("{}_BASE_URL", prefix))
                .unwrap_or_else(|_| "".to_string())
                .trim()
                .to_string())
            .clone();
            if !(__v).is_empty() {
                __v
            } else {
                BASE_URLS
                    .iter()
                    .find(|(__k, _)| *__k == name.as_str())
                    .map(|(_, __v)| *__v)
                    .unwrap_or("")
                    .to_string()
            }
        };
        if !({
            let __v = (key).clone();
            if !(__v).is_empty() {
                {
                    let __v = (model).clone();
                    if !(__v).is_empty() {
                        base_url
                    } else {
                        __v
                    }
                }
            } else {
                __v
            }
        })
        .is_empty()
        {
            result.push(Route::new(
                name,
                model,
                {
                    let __chars = "/";
                    base_url
                        .trim_end_matches(|__c: char| __chars.contains(__c))
                        .to_string()
                },
                key,
            ));
        }
    }
    result
}

pub fn enabled() -> bool {
    !(routes()).is_empty()
}

pub async fn fetch_kiosapi_models() -> Vec<Value> {
    let mut key = {
        let __v = (std::env::var(&"AI_KIOSAPI_API_KEY")
            .unwrap_or_else(|_| "".to_string())
            .trim()
            .to_string())
        .clone();
        if !(__v).is_empty() {
            __v
        } else {
            std::env::var(&"KIOSAPI_API_KEY")
                .unwrap_or_else(|_| "".to_string())
                .trim()
                .to_string()
        }
    };
    if !(!(key).is_empty()) {
        return Vec::<serde_json::Value>::new();
    }
    let mut base_url = {
        let __chars = "/";
        std::env::var(&"AI_KIOSAPI_BASE_URL")
            .unwrap_or_else(|_| "https://kiosapi.com/v1".to_string())
            .trim()
            .to_string()
            .trim_end_matches(|__c: char| __chars.contains(__c))
            .to_string()
    };
    // UNIMPLEMENTED: statement AsyncWith is not supported in v1 (core/general/ai/ai_provider_router.py:106:4)
    {
        let mut __v = payload
            .get("data", vec![])
            .into_iter()
            .filter(|model| {
                todo!("UNIMPLEMENTED: isinstance target/class is not statically known")
                    && todo!("UNIMPLEMENTED: isinstance target/class is not statically known")
                    && model["id"].strip()
            })
            .map(|model| model)
            .clone();
        let __kf = |model| model["id"].lower();
        __v.sort_by(|__a, __b| {
            __kf(__a)
                .partial_cmp(&__kf(__b))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        if false {
            __v.reverse();
        }
        __v
    }
}

pub async fn fetch_apinex_free_models() -> Vec<Value> {
    let mut key = {
        let __v = (std::env::var(&"AI_APINEX_API_KEY")
            .unwrap_or_else(|_| "".to_string())
            .trim()
            .to_string())
        .clone();
        if !(__v).is_empty() {
            __v
        } else {
            std::env::var(&"APINEX_API_KEY")
                .unwrap_or_else(|_| "".to_string())
                .trim()
                .to_string()
        }
    };
    if !(!(key).is_empty()) {
        return Vec::<serde_json::Value>::new();
    }
    let mut base_url = {
        let __chars = "/";
        std::env::var(&"AI_APINEX_BASE_URL")
            .unwrap_or_else(|_| "https://api.apinex.bond/v1".to_string())
            .trim()
            .to_string()
            .trim_end_matches(|__c: char| __chars.contains(__c))
            .to_string()
    };
    // UNIMPLEMENTED: statement AsyncWith is not supported in v1 (core/general/ai/ai_provider_router.py:127:4)
    {
        let mut __v = payload
            .get("data", vec![])
            .into_iter()
            .filter(|model| {
                todo!("UNIMPLEMENTED: isinstance target/class is not statically known")
                    && todo!("UNIMPLEMENTED: isinstance target/class is not statically known")
                    && model["id"].startswith("free/")
                    && model["id"].strip()
            })
            .map(|model| model)
            .clone();
        let __kf = |model| model["id"].lower();
        __v.sort_by(|__a, __b| {
            __kf(__a)
                .partial_cmp(&__kf(__b))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        if false {
            __v.reverse();
        }
        __v
    }
}

pub const _NUMES_PRICE_FIELDS: (&str, &str, &str, &str, &str, &str, &str) = (
    "prompt",
    "completion",
    "request",
    "image",
    "audio",
    "input_cache_read",
    "input_cache_write",
);

pub fn _numes_is_free(model: &Value) -> bool {
    let mut pricing = __get(&model, "pricing");
    if !(pricing.is_object()) {
        return false;
    }
    if !pricing.get("prompt").is_some() || !pricing.get("completion").is_some() {
        return false;
    }
    for field in {
        let __t = (_NUMES_PRICE_FIELDS);
        vec![
            __t.0.clone(),
            __t.1.clone(),
            __t.2.clone(),
            __t.3.clone(),
            __t.4.clone(),
            __t.5.clone(),
            __t.6.clone(),
        ]
        .into_iter()
    } {
        if !pricing.get(field).is_some() {
            continue;
        }
        // UNIMPLEMENTED: except handler for unmodeled exception `InvalidOperation` is unsupported (inheritance hierarchy cannot be verified statically) (core/general/ai/ai_provider_router.py:161:8)
    }
    true
}

pub async fn fetch_numes_models() -> Vec<Value> {
    let mut key = {
        let __v = (std::env::var(&"AI_NUMES_API_KEY")
            .unwrap_or_else(|_| "".to_string())
            .trim()
            .to_string())
        .clone();
        if !(__v).is_empty() {
            __v
        } else {
            std::env::var(&"NUMES_API_KEY")
                .unwrap_or_else(|_| "".to_string())
                .trim()
                .to_string()
        }
    };
    if !(!(key).is_empty()) {
        return Vec::<serde_json::Value>::new();
    }
    let mut base_url = {
        let __chars = "/";
        std::env::var(&"AI_NUMES_BASE_URL")
            .unwrap_or_else(|_| "https://api.numes.ai/api/v1".to_string())
            .trim()
            .to_string()
            .trim_end_matches(|__c: char| __chars.contains(__c))
            .to_string()
    };
    // UNIMPLEMENTED: statement AsyncWith is not supported in v1 (core/general/ai/ai_provider_router.py:180:4)
    {
        let mut __v = payload
            .get("data", vec![])
            .into_iter()
            .filter(|model| {
                todo!("UNIMPLEMENTED: isinstance target/class is not statically known")
                    && todo!("UNIMPLEMENTED: isinstance target/class is not statically known")
                    && model["id"].strip()
                    && _numes_is_free(model)
            })
            .map(|model| model)
            .clone();
        let __kf = |model| model["id"].lower();
        __v.sort_by(|__a, __b| {
            __kf(__a)
                .partial_cmp(&__kf(__b))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        if false {
            __v.reverse();
        }
        __v
    }
}

pub async fn _ensure_numes_free_model(model: String) {
    // UNIMPLEMENTED: `await` inside `try`/`except` is unsupported (Rust catch_unwind closure cannot be async) (core/general/ai/ai_provider_router.py:201:4)
    if !catalog
        .into_iter()
        .map(|item| item["id"])
        .collect::<std::collections::HashSet<_>>()
        .contains(&model)
    {
        __xlate_raise("ModelNotAllowedError|RuntimeError|Exception", format!("{}", format!("モデル `{}` は AGO では使えません。Numes は free ティア（価格が 0 のモデル）だけ利用できます。`/general` の「チャットAIモデルを設定」で選び直してください。", model)));
    }
}

pub fn supported_reasoning_efforts(provider: String, model: String) -> Vec<String> {
    if provider.to_lowercase().as_str() != "apinex" {
        return Vec::<String>::new();
    }
    let mut model_id = {
        let __s = &model.to_lowercase();
        __s.strip_prefix(&"free/").unwrap_or(__s).to_string()
    };
    let mut supported_families = (
        "deepseek-".to_string(),
        "deepseek/".to_string(),
        "gemini-".to_string(),
        "gemini/".to_string(),
        "claude-".to_string(),
        "claude/".to_string(),
        "gpt-".to_string(),
        "gpt/".to_string(),
        "glm-".to_string(),
        "glm/".to_string(),
        "grok-".to_string(),
    );
    if model_id.starts_with(&supported_families) {
        return vec!["low".to_string(), "medium".to_string(), "high".to_string()];
    }
    Vec::<String>::new()
}

pub fn supports_images(provider: String, model: String, metadata: Option<Value>) -> bool {
    let mut name = provider.to_lowercase();
    if name.as_str() == "apinex" {
        let mut model_id = {
            let __s = &model.to_lowercase();
            __s.strip_prefix(&"free/").unwrap_or(__s).to_string()
        };
        let mut documented = (
            "gemini-3.8-flash".to_string(),
            "gemini-3.1-pro".to_string(),
            "claude-sonnet-5.5".to_string(),
            "claude-opus-5.5".to_string(),
            "gpt-5.6-luna".to_string(),
            "gpt-5.6-sol".to_string(),
            "gpt-6-luna".to_string(),
            "gpt-6-astra".to_string(),
        );
        return {
            let __t = (documented);
            vec![
                __t.0.clone(),
                __t.1.clone(),
                __t.2.clone(),
                __t.3.clone(),
                __t.4.clone(),
                __t.5.clone(),
                __t.6.clone(),
                __t.7.clone(),
            ]
            .into_iter()
        }
        .any(|candidate| {
            model_id == (*candidate) || model_id.starts_with(&format!("{}{}", (*candidate), "-"))
        });
    }
    if !((metadata).as_ref().map_or(false, |__v| (__v.is_object()))) {
        return false;
    }
    let mut chat = {
        let __v = (match &(metadata) {
            Some(__xlate_dict) => __get(&__xlate_dict, "chat_capabilities"),
            None => __xlate_raise(
                "AttributeError",
                "'NoneType' object has no attribute 'get'".to_string(),
            ),
        })
        .clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::Value::Object(vec![].into_iter().collect())
        }
    };
    let mut upstream = {
        let __v = (match &(metadata) {
            Some(__xlate_dict) => __get(&__xlate_dict, "upstream_metadata"),
            None => __xlate_raise(
                "AttributeError",
                "'NoneType' object has no attribute 'get'".to_string(),
            ),
        })
        .clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::Value::Object(vec![].into_iter().collect())
        }
    };
    let mut modality_values = (
        match &(metadata) {
            Some(__xlate_dict) => __get(&__xlate_dict, "input_modalities"),
            None => __xlate_raise(
                "AttributeError",
                "'NoneType' object has no attribute 'get'".to_string(),
            ),
        },
        match &(metadata) {
            Some(__xlate_dict) => __get(&__xlate_dict, "modalities"),
            None => __xlate_raise(
                "AttributeError",
                "'NoneType' object has no attribute 'get'".to_string(),
            ),
        },
        if (chat.is_object()) {
            Some((__get(&chat, "input_modalities")).clone())
        } else {
            {
                let _ = (());
                None
            }
        },
        if (upstream.is_object()) {
            Some((__get(&upstream, "input_modalities")).clone())
        } else {
            {
                let _ = (());
                None
            }
        },
    );
    modality_values.into_iter().any(|values| {
        todo!("UNIMPLEMENTED: isinstance target/class is not statically known")
            && (*values).into_iter().any(|value| {
                std::collections::HashSet::from([
                    "image".to_string(),
                    "images".to_string(),
                    "vision".to_string(),
                ])
                .contains(&format!("{}", (*value)).to_lowercase())
            })
    })
}

pub async fn chat_with_model(
    provider: String,
    model: String,
    messages: Vec<Value>,
    max_tokens: i64,
    mut reasoning_effort: Option<String>,
) -> Answer {
    let mut name = provider
        .trim()
        .to_string()
        .to_lowercase()
        .replace(&"-", &"_");
    let mut prefix = format!("AI_{}", name.to_uppercase());
    let mut key = {
        let __v = (std::env::var(&format!("{}_API_KEY", prefix))
            .unwrap_or_else(|_| "".to_string())
            .trim()
            .to_string())
        .clone();
        if !(__v).is_empty() {
            __v
        } else {
            std::env::var(&format!("{}_API_KEY", name.to_uppercase()))
                .unwrap_or_else(|_| "".to_string())
                .trim()
                .to_string()
        }
    };
    let mut base_url = {
        let __v = (std::env::var(&format!("{}_BASE_URL", prefix))
            .unwrap_or_else(|_| "".to_string())
            .trim()
            .to_string())
        .clone();
        if !(__v).is_empty() {
            __v
        } else {
            BASE_URLS
                .iter()
                .find(|(__k, _)| *__k == name.as_str())
                .map(|(_, __v)| *__v)
                .unwrap_or(if name.as_str() == "kiosapi" {
                    "https://kiosapi.com/v1"
                } else {
                    ""
                })
                .to_string()
        }
    };
    if !(!(key).is_empty()) || !(!(base_url).is_empty()) || !(!(model).is_empty()) {
        __xlate_raise(
            "RuntimeError",
            format!("{}", "指定プロバイダーの設定がありません"),
        );
    }
    if name.as_str() == "numes" {
        (_ensure_numes_free_model(model)).await;
    } else if name.as_str() == "apinex" && !(model.starts_with(&"free/")) {
        __xlate_raise("ModelNotAllowedError|RuntimeError|Exception", format!("{}", format!("モデル `{}` は AGO では使えません。APInex は Free カテゴリ（`free/` 始まり）のモデルだけ利用できます。`/general` の「チャットAIモデルを設定」で選び直してください。", model)));
    }
    if !supported_reasoning_efforts(name, model).contains(&((reasoning_effort).unwrap())) {
        reasoning_effort = {
            let _ = (());
            None
        };
    }
    let mut route = Route::new(
        name,
        model,
        {
            let __chars = "/";
            base_url
                .trim_end_matches(|__c: char| __chars.contains(__c))
                .to_string()
        },
        key,
    );
    let mut text = (_call(route, messages, max_tokens, reasoning_effort)).await;
    Answer::new(text, name, model)
}

pub fn _retry_after(value: Option<String>) -> f64 {
    let mut seconds: f64 = 0.0f64;
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<f64> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<f64> {
                seconds = if value.is_some() {
                    __xlate_parse_float(&value.clone().unwrap())
                } else {
                    ((COOLDOWN_SECONDS) as f64)
                };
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
                    if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                        let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<f64> {
                                seconds = ((COOLDOWN_SECONDS) as f64);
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
    std::cmp::max(1, (seconds).min(300))
}

pub async fn _call(
    route: Route,
    messages: Vec<Value>,
    max_tokens: i64,
    reasoning_effort: Option<String>,
) -> String {
    let mut headers = serde_json::Value::Object(
        vec![
            (
                ("Authorization").to_string(),
                serde_json::to_value(&(format!("Bearer {}", route.api_key))).unwrap(),
            ),
            (
                ("Content-Type").to_string(),
                serde_json::to_value(&("application/json")).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    );
    let mut payload: Value = serde_json::Value::Object(
        vec![
            (
                ("model").to_string(),
                serde_json::to_value(&(route.model)).unwrap(),
            ),
            (
                ("messages").to_string(),
                serde_json::to_value(&(messages)).unwrap(),
            ),
            (
                ("max_tokens").to_string(),
                serde_json::to_value(&(max_tokens)).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    );
    if ({
        let __v = (reasoning_effort).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            Some(
                serde_json::to_value(
                    &(std::collections::HashSet::from([
                        "low".to_string(),
                        "medium".to_string(),
                        "high".to_string(),
                    ])
                    .contains(&reasoning_effort.clone().unwrap())),
                )
                .unwrap(),
            )
        } else {
            (__v).map(|__x| serde_json::to_value(&(__x)).unwrap())
        }
    })
    .as_ref()
    .is_some_and(|__x| __truthy(__x))
    {
        payload["reasoning_effort"] =
            serde_json::to_value(&(reasoning_effort.clone().unwrap())).unwrap();
    }
    // UNIMPLEMENTED: statement AsyncWith is not supported in v1 (core/general/ai/ai_provider_router.py:299:4)
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (content) escape into enclosing scope (core/general/ai/ai_provider_router.py:309:4)
    if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
        let mut content = (content
            .into_iter()
            .filter(|part| {
                todo!("UNIMPLEMENTED: isinstance target/class is not statically known")
                    && todo!("UNIMPLEMENTED: isinstance target/class is not statically known")
            })
            .map(|part| part.get("text", "")))
        .collect::<Vec<_>>()
        .join("\n");
    }
    let mut text = format!("{}", content || !("").is_empty())
        .trim()
        .to_string();
    if !(!(text).is_empty()) {
        __xlate_raise("RuntimeError", format!("{}", "回答本文が空です"));
    }
    text
}

pub async fn chat(messages: Vec<Value>, max_tokens: i64) -> Answer {
    let mut configured = routes();
    if !(!(configured).is_empty()) {
        __xlate_raise(
            "RuntimeError",
            format!("{}", "利用可能なAIプロバイダーが設定されていません"),
        );
    }
    let mut deadline = __xlate_monotonic() + (REQUEST_BUDGET_SECONDS as f64);
    for route in configured {
        if __data__cooldown_until()
            .get(&route.name)
            .cloned()
            .unwrap_or(((0) as f64))
            > __xlate_monotonic()
        {
            continue;
        }
        let mut remaining = deadline - __xlate_monotonic();
        if remaining <= 0.0 {
            break;
        }
        // UNIMPLEMENTED: except handler for unmodeled exception `aiohttp.ClientError` is unsupported (inheritance hierarchy cannot be verified statically) (core/general/ai/ai_provider_router.py:335:8)
    }
    __xlate_raise(
        "RuntimeError",
        format!("{}", "全AIプロバイダーが応答できませんでした"),
    );
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut TIMEOUT = aiohttp.ClientTimeout();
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
