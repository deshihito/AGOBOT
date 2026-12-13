//! Authenticated client for the project's self-hosted PostgreSQL API.
//!
//! The small table/RPC builder intentionally preserves the call shape used by the
//! Discord cogs, but sends requests only to our own ``/v1`` API. It does not import
//! or depend on Supabase libraries or PostgREST.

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
struct __XlateLock {
    state: std::sync::Mutex<bool>,
    cv: std::sync::Condvar,
}
impl __XlateLock {
    fn new() -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            state: std::sync::Mutex::new(false),
            cv: std::sync::Condvar::new(),
        })
    }
    fn acquire(&self) -> bool {
        let mut g = self.state.lock().unwrap();
        while *g {
            g = self.cv.wait(g).unwrap();
        }
        *g = true;
        true
    }
    fn release(&self) {
        let mut g = self.state.lock().unwrap();
        if !*g {
            __xlate_raise("RuntimeError", "release unlocked lock".to_string());
        }
        *g = false;
        self.cv.notify_one();
    }
    fn locked(&self) -> bool {
        *self.state.lock().unwrap()
    }
}
struct __XlateRLock {
    state: std::sync::Mutex<(Option<std::thread::ThreadId>, usize)>,
    cv: std::sync::Condvar,
}
impl __XlateRLock {
    fn new() -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            state: std::sync::Mutex::new((None, 0)),
            cv: std::sync::Condvar::new(),
        })
    }
    fn acquire(&self) -> bool {
        let me = std::thread::current().id();
        let mut g = self.state.lock().unwrap();
        loop {
            match g.0 {
                None => {
                    *g = (Some(me), 1);
                    return true;
                }
                Some(owner) if owner == me => {
                    g.1 += 1;
                    return true;
                }
                _ => {
                    g = self.cv.wait(g).unwrap();
                }
            }
        }
    }
    fn release(&self) {
        let me = std::thread::current().id();
        let mut g = self.state.lock().unwrap();
        if g.0 != Some(me) {
            __xlate_raise(
                "RuntimeError",
                "cannot release un-acquired lock".to_string(),
            );
        }
        g.1 -= 1;
        if g.1 == 0 {
            g.0 = None;
            self.cv.notify_one();
        }
    }
    fn locked(&self) -> bool {
        self.state.lock().unwrap().0.is_some()
    }
    fn _is_owned(&self) -> bool {
        self.state.lock().unwrap().0 == Some(std::thread::current().id())
    }
}
struct __XlateLockGuard {
    lock: std::sync::Arc<__XlateLock>,
}
impl Drop for __XlateLockGuard {
    fn drop(&mut self) {
        self.lock.release();
    }
}
struct __XlateRLockGuard {
    lock: std::sync::Arc<__XlateRLock>,
}
impl Drop for __XlateRLockGuard {
    fn drop(&mut self) {
        self.lock.release();
    }
}

// from __future__ import annotations (compile-time only)

// import datetime (mapped)

// UNIMPLEMENTED: import `decimal` has no Rust mapping (core/support/api_client.py:10:0)

// import json (mapped)

// import os (mapped)

// import threading (mapped)

// import uuid (mapped)

// import dataclasses (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `requests` has no Rust mapping (core/support/api_client.py:18:0)

pub const API_NOT_CONFIGURED_MESSAGE: &str =
    "BOT_API_BASE_URL または BOT_API_KEY が設定されていません";

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct APIResponse {
    pub data: Value,
}
impl std::fmt::Display for APIResponse {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "APIResponse(")?;
        write!(__f, "data={:?}", self.data)?;
        write!(__f, ")")
    }
}
impl APIResponse {
    pub fn __xlate_placeholder() -> Self {
        Self {
            data: serde_json::Value::Null,
        }
    }
    pub fn new(data: &Value) -> Self {
        Self { data }
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct APIError {
    pub message: String,
}
impl APIError {
    pub fn new(message: String) -> Self {
        Self { message }
    }
    pub fn __xlate_placeholder() -> Self {
        Self {
            message: String::new(),
        }
    }
}
impl std::fmt::Display for APIError {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

pub const API_CONNECTION_ERROR_CODE: &str = "API_CONNECTION_ERROR";

pub fn is_connection_error(exc: BaseException) -> bool {
    todo!("UNIMPLEMENTED: isinstance target/class is not statically known")
        && exc.code == API_CONNECTION_ERROR_CODE
}

pub fn _json_default(value: &Value) -> Value {
    if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
        return value.isoformat();
    }
    if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
        return serde_json::to_value(
            &(if value == value.to_integral_value() {
                serde_json::to_value(&(value as i64)).unwrap()
            } else {
                serde_json::to_value(&(value as f64)).unwrap()
            }),
        )
        .unwrap();
    }
    if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
        return serde_json::to_value(&(__str_of(&value))).unwrap();
    }
    __xlate_raise(
        "TypeError",
        format!(
            "{}",
            format!(
                "Object of type {} is not JSON serializable",
                r#type(value).__name__
            )
        ),
    );
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct _Query {
    pub client: APIClient,
    pub payload: Value,
}
impl _Query {
    pub fn __xlate_placeholder() -> Self {
        Self {
            client: APIClient::__xlate_placeholder(),
            payload: serde_json::Value::Null,
        }
    }
    pub fn new(client: APIClient, table: String) -> Self {
        Self {
            client,
            payload: serde_json::Value::Object(
                vec![
                    (
                        ("table").to_string(),
                        serde_json::to_value(&(table)).unwrap(),
                    ),
                    (
                        ("action").to_string(),
                        serde_json::to_value(&("select")).unwrap(),
                    ),
                    (
                        ("columns").to_string(),
                        serde_json::to_value(&("*")).unwrap(),
                    ),
                    (
                        ("filters").to_string(),
                        serde_json::to_value(&(Vec::<serde_json::Value>::new())).unwrap(),
                    ),
                    (
                        ("order").to_string(),
                        serde_json::to_value(&(Vec::<serde_json::Value>::new())).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
        }
    }
    pub fn select(&self, columns: String, _kwargs: HashMap<String, Value>) -> _Query {
        self.payload["columns"] = serde_json::to_value(&(columns)).unwrap();
        self
    }
    pub fn insert(&self, values: &Value, _kwargs: HashMap<String, Value>) -> _Query {
        {
            (self.payload).as_object_mut().unwrap().insert(
                "action".to_string(),
                serde_json::to_value(&("insert")).unwrap(),
            );
            (self.payload)
                .as_object_mut()
                .unwrap()
                .insert("values".to_string(), (values).clone());
        };
        self
    }
    pub fn upsert(
        &self,
        values: &Value,
        on_conflict: Option<String>,
        _kwargs: HashMap<String, Value>,
    ) -> _Query {
        {
            (self.payload).as_object_mut().unwrap().insert(
                "action".to_string(),
                serde_json::to_value(&("upsert")).unwrap(),
            );
            (self.payload)
                .as_object_mut()
                .unwrap()
                .insert("values".to_string(), (values).clone());
            (self.payload).as_object_mut().unwrap().insert(
                "on_conflict".to_string(),
                serde_json::to_value(&(on_conflict)).unwrap(),
            );
        };
        self
    }
    pub fn update(&self, values: &Value, _kwargs: HashMap<String, Value>) -> _Query {
        {
            (self.payload).as_object_mut().unwrap().insert(
                "action".to_string(),
                serde_json::to_value(&("update")).unwrap(),
            );
            (self.payload)
                .as_object_mut()
                .unwrap()
                .insert("values".to_string(), (values).clone());
        };
        self
    }
    pub fn delete(&self, _kwargs: HashMap<String, Value>) -> _Query {
        self.payload["action"] = serde_json::to_value(&("delete")).unwrap();
        self
    }
    pub fn _filter(&self, column: String, operator: String, value: &Value) -> _Query {
        (self.payload)
            .get("filters")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "filters")))
            .clone()
            .push(serde_json::Value::Object(
                vec![
                    (
                        ("column").to_string(),
                        serde_json::to_value(&(column)).unwrap(),
                    ),
                    (
                        ("op").to_string(),
                        serde_json::to_value(&(operator)).unwrap(),
                    ),
                    (("value").to_string(), (value).clone()),
                ]
                .into_iter()
                .collect(),
            ));
        self
    }
    pub fn eq(&self, column: String, value: &Value) -> _Query {
        self._filter(column, "eq".to_string(), value)
    }
    pub fn neq(&self, column: String, value: &Value) -> _Query {
        self._filter(column, "neq".to_string(), value)
    }
    pub fn gt(&self, column: String, value: &Value) -> _Query {
        self._filter(column, "gt".to_string(), value)
    }
    pub fn gte(&self, column: String, value: &Value) -> _Query {
        self._filter(column, "gte".to_string(), value)
    }
    pub fn lt(&self, column: String, value: &Value) -> _Query {
        self._filter(column, "lt".to_string(), value)
    }
    pub fn lte(&self, column: String, value: &Value) -> _Query {
        self._filter(column, "lte".to_string(), value)
    }
    pub fn like(&self, column: String, value: String) -> _Query {
        self._filter(
            column,
            "like".to_string(),
            &(serde_json::to_value(&(value)).unwrap()),
        )
    }
    pub fn ilike(&self, column: String, value: String) -> _Query {
        self._filter(
            column,
            "ilike".to_string(),
            &(serde_json::to_value(&(value)).unwrap()),
        )
    }
    pub fn contains(&self, column: String, value: &Value) -> _Query {
        self._filter(column, "contains".to_string(), value)
    }
    pub fn is_(&self, column: String, value: &Value) -> _Query {
        self._filter(column, "is".to_string(), value)
    }
    pub fn in_(&self, column: String, values: Vec<Value>) -> _Query {
        self._filter(
            column,
            "in".to_string(),
            &(serde_json::to_value(&(values.iter().cloned().collect::<Vec<_>>())).unwrap()),
        )
    }
    pub fn order(&self, column: String, desc: bool, _kwargs: HashMap<String, Value>) -> _Query {
        (self.payload)
            .get("order")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "order")))
            .clone()
            .push(serde_json::Value::Object(
                vec![
                    (
                        ("column").to_string(),
                        serde_json::to_value(&(column)).unwrap(),
                    ),
                    (("desc").to_string(), serde_json::to_value(&(desc)).unwrap()),
                ]
                .into_iter()
                .collect(),
            ));
        self
    }
    pub fn limit(&self, count: i64, _kwargs: HashMap<String, Value>) -> _Query {
        self.payload["limit"] = serde_json::to_value(&(count as i64)).unwrap();
        self
    }
    pub fn range(&self, mut start: i64, mut end: i64, _kwargs: HashMap<String, Value>) -> _Query {
        let (mut start, mut end) = ((start as i64), (end as i64));
        if start < 0 || end < start {
            __xlate_raise(
                "ValueError",
                format!("{}", "range must have start >= 0 and end >= start"),
            );
        }
        self.payload["offset"] = serde_json::to_value(&(start)).unwrap();
        self.payload["limit"] = serde_json::to_value(&(end - start + 1)).unwrap();
        self
    }
    pub fn execute(&self) -> APIResponse {
        self.client
            ._execute("/v1/query".to_string(), &(self.payload))
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct _RPC {
    pub client: APIClient,
    pub name: String,
    pub params: Value,
}
impl _RPC {
    pub fn __xlate_placeholder() -> Self {
        Self {
            client: APIClient::__xlate_placeholder(),
            name: String::new(),
            params: serde_json::Value::Null,
        }
    }
    pub fn new(client: APIClient, name: String, params: Option<Value>) -> Self {
        let mut __this = Self {
            client: APIClient::__xlate_placeholder(),
            name: String::new(),
            params: serde_json::Value::Null,
        };
        __this.client = client;
        __this.name = name;
        __this.params = ({
            let __v = (params).clone();
            if (__v).as_ref().is_some_and(|__x| __truthy(__x)) {
                __v.unwrap()
            } else {
                serde_json::Value::Object(vec![].into_iter().collect())
            }
        });
        __this
    }
    pub fn execute(&mut self) -> APIResponse {
        self.client._execute(
            "/v1/rpc".to_string(),
            &(serde_json::Value::Object(
                vec![
                    (
                        ("name").to_string(),
                        serde_json::to_value(&(self.name)).unwrap(),
                    ),
                    (("params").to_string(), (self.params).clone()),
                ]
                .into_iter()
                .collect(),
            )),
        )
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct APIClient {
    pub base_url: String,
    pub api_key: String,
    pub timeout: f64,
}
impl APIClient {
    pub fn __xlate_placeholder() -> Self {
        Self {
            base_url: String::new(),
            api_key: String::new(),
            timeout: 0.0f64,
        }
    }
    pub fn new(base_url: String, api_key: String, timeout: f64) -> Self {
        Self {
            base_url: {
                let __chars = "/";
                base_url
                    .trim_end_matches(|__c: char| __chars.contains(__c))
                    .to_string()
            },
            api_key,
            timeout,
        }
    }
    pub fn table(&self, name: String) -> _Query {
        _Query::new(self, name)
    }
    pub fn rpc(&self, name: String, params: Option<Value>) -> _RPC {
        _RPC::new(self, name, params)
    }
    pub fn _execute(&self, path: String, payload: &Value) -> APIResponse {
        // UNIMPLEMENTED: except handler for unmodeled exception `requests.RequestException` is unsupported (inheritance hierarchy cannot be verified statically) (core/support/api_client.py:170:8)
        // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (body) escape into enclosing scope (core/support/api_client.py:186:8)
        if !(response.ok) {
            let mut detail =
                if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
                    body.get(
                        "detail",
                        serde_json::Value::Object(vec![].into_iter().collect()),
                    )
                } else {
                    serde_json::Value::Object(vec![].into_iter().collect())
                };
            if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
                let (mut message, mut code) = (detail, "API_ERROR".to_string());
            } else if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
                let mut message = format!("{}", detail.get("message", "DB API request failed"));
                let mut code = format!("{}", detail.get("code", "API_ERROR"));
            } else {
                let (mut message, mut code) = (
                    ("DB API request failed").to_string(),
                    "API_ERROR".to_string(),
                );
            }
            __xlate_raise("APIError|RuntimeError|Exception", format!("{}", message));
        }
        let mut data = if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
            body.get("data", vec![])
        } else {
            vec![]
        };
        APIResponse::new(data)
    }
}

pub fn __data__lock() -> &'static std::sync::Arc<__XlateLock> {
    static DATA: std::sync::OnceLock<std::sync::Arc<__XlateLock>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLock::new())
}

pub fn __global__client() -> &'static std::sync::Mutex<Option<APIClient>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<APIClient>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub const _client_ready: bool = false;

pub fn create_client_from_env(mut env: Option<HashMap<String, String>>) -> Option<APIClient> {
    env = if env.is_none() {
        os.environ
    } else {
        env.clone().unwrap()
    };
    let mut base_url = env.get("BOT_API_BASE_URL") || !("").is_empty().strip();
    let mut api_key = env.get("BOT_API_KEY") || !("").is_empty().strip();
    if !(base_url) || !(api_key) {
        return { None };
    }
    let mut timeout = (env.get("BOT_API_TIMEOUT", "10") as f64);
    Some(APIClient::new(base_url, api_key, timeout))
}

pub fn get_client() -> Option<APIClient> {
    let __lock_0 = {
        let __l = (__data__lock()).clone();
        __l.acquire();
        __XlateLockGuard { lock: __l }
    };
    if !(_client_ready) {
        *__global__client().lock().unwrap() = create_client_from_env({ None });
        let mut _client_ready = true;
    }
    return __global__client().lock().unwrap().clone();
    drop(__lock_0);
}

pub fn _reset_for_tests() {
    let __lock_1 = {
        let __l = (__data__lock()).clone();
        __l.acquire();
        __XlateLockGuard { lock: __l }
    };
    let (mut _client, mut _client_ready) = ((), false);
    drop(__lock_1);
}

fn main() {}
