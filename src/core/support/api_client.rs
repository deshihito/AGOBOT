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

#[derive(Clone, Debug, PartialEq)]
pub struct APIResponse {}
impl std::fmt::Display for APIResponse {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "APIResponse(")?;
        write!(__f, ")")
    }
}
impl APIResponse {
    // UNIMPLEMENTED: dataclass field with non-literal default or unsupported annotation (core/support/api_client.py:26:4)
}

#[derive(Clone, Debug)]
pub struct APIError {
    pub message: String,
}
impl APIError {
    pub fn new(message: String) -> Self {
        Self { message }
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

// UNIMPLEMENTED: function `_json_default` has unannotated parameter(s): value (core/support/api_client.py:55:0)

pub struct _Query {
    pub client: APIClient,
}
impl _Query {
    pub fn new(client: APIClient, table: String) -> Self {
        // UNIMPLEMENTED: annotated assignment target is unsupported (core/support/api_client.py:68:8)
        Self { client }
    }
    // UNIMPLEMENTED: function select: return type annotation has no Rust equivalent in v1 (core/support/api_client.py:70:4)
    // UNIMPLEMENTED: function `insert` has unannotated parameter(s): values (core/support/api_client.py:74:4)
    // UNIMPLEMENTED: function `upsert` has unannotated parameter(s): values (core/support/api_client.py:78:4)
    // UNIMPLEMENTED: function `update` has unannotated parameter(s): values (core/support/api_client.py:82:4)
    // UNIMPLEMENTED: function delete: return type annotation has no Rust equivalent in v1 (core/support/api_client.py:86:4)
    // UNIMPLEMENTED: function `_filter` has unannotated parameter(s): value (core/support/api_client.py:90:4)
    // UNIMPLEMENTED: function `eq` has unannotated parameter(s): value (core/support/api_client.py:94:4)
    // UNIMPLEMENTED: function `neq` has unannotated parameter(s): value (core/support/api_client.py:97:4)
    // UNIMPLEMENTED: function `gt` has unannotated parameter(s): value (core/support/api_client.py:100:4)
    // UNIMPLEMENTED: function `gte` has unannotated parameter(s): value (core/support/api_client.py:103:4)
    // UNIMPLEMENTED: function `lt` has unannotated parameter(s): value (core/support/api_client.py:106:4)
    // UNIMPLEMENTED: function `lte` has unannotated parameter(s): value (core/support/api_client.py:109:4)
    // UNIMPLEMENTED: function like: return type annotation has no Rust equivalent in v1 (core/support/api_client.py:112:4)
    // UNIMPLEMENTED: function ilike: return type annotation has no Rust equivalent in v1 (core/support/api_client.py:115:4)
    // UNIMPLEMENTED: function `contains` has unannotated parameter(s): value (core/support/api_client.py:118:4)
    // UNIMPLEMENTED: function `is_` has unannotated parameter(s): value (core/support/api_client.py:121:4)
    // UNIMPLEMENTED: function `in_` has unannotated parameter(s): values (core/support/api_client.py:124:4)
    // UNIMPLEMENTED: function order: return type annotation has no Rust equivalent in v1 (core/support/api_client.py:127:4)
    // UNIMPLEMENTED: function limit: return type annotation has no Rust equivalent in v1 (core/support/api_client.py:131:4)
    // UNIMPLEMENTED: function range: return type annotation has no Rust equivalent in v1 (core/support/api_client.py:135:4)
    pub fn execute(&self) -> APIResponse {
        self.client._execute("/v1/query".to_string(), self.payload)
    }
}

pub struct _RPC {
    pub client: APIClient,
    pub name: String,
    pub params: Option<Value>,
}
impl _RPC {
    pub fn new(client: APIClient, name: String, params: Value) -> Self {
        let mut __this = Self {
            client: APIClient::new(
                String::new(),
                String::new(),
                serde_json::Value::Null,
                0.0f64,
            ),
            name: String::new(),
            params: None,
        };
        __this.client = client;
        __this.name = name;
        __this.params = Some(
            ({
                let __v = (params).clone();
                if __truthy(&__v) {
                    __v
                } else {
                    serde_json::json!({})
                }
            }),
        );
        __this
    }
    pub fn execute(&mut self) -> APIResponse {
        self.client._execute(
            "/v1/rpc".to_string(),
            serde_json::json!({ "name": self.name, "params": self.params }),
        )
    }
}

// UNIMPLEMENTED: class APIClient: field `base_url` has no usable type annotation (from the __init__ parameter) (core/support/api_client.py:157:0)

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

pub fn create_client_from_env(env: Option<HashMap<String, String>>) -> Option<APIClient> {
    env = if env.is_none() { os.environ } else { env };
    let mut base_url = env.get("BOT_API_BASE_URL") || !("").is_empty().strip();
    let mut api_key = env.get("BOT_API_KEY") || !("").is_empty().strip();
    if !(base_url) || !(api_key) {
        return None;
    }
    let mut timeout = (env.get("BOT_API_TIMEOUT", "10") as f64);
    Some(APIClient::new(base_url, api_key, timeout))
}

pub fn get_client() -> Option<APIClient> {
    let __lock_0 = {
        let __l = __data__lock();
        __l.acquire();
        __l
    };
    if !(_client_ready) {
        *__global__client().lock().unwrap() = create_client_from_env(None);
        let mut _client_ready = true;
    }
    return __global__client().lock().unwrap().clone();
    __lock_0.release();
}

pub fn _reset_for_tests() {
    let __lock_1 = {
        let __l = __data__lock();
        __l.acquire();
        __l
    };
    let (mut _client, mut _client_ready) = ((), false);
    __lock_1.release();
}

fn main() {}
