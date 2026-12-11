//! Authenticated client for the project's self-hosted PostgreSQL API.
//!
//! The small table/RPC builder intentionally preserves the call shape used by the
//! Discord cogs, but sends requests only to our own ``/v1`` API. It does not import
//! or depend on Supabase libraries or PostgREST.

use std::collections::HashMap;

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
        std::panic::set_hook(Box::new(move |info| {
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
        if target == "BaseException" {
            return true;
        }
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.as_str();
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

// UNIMPLEMENTED: import `uuid` has no Rust mapping (core/support/api_client.py:14:0)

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

// UNIMPLEMENTED: class APIError: inheritance from RuntimeError is not supported in v1 (core/support/api_client.py:29:0)

pub const API_CONNECTION_ERROR_CODE: &str = "API_CONNECTION_ERROR";

pub fn is_connection_error(exc: BaseException) -> bool {
    isinstance(exc, APIError) && exc.code == API_CONNECTION_ERROR_CODE
}

// UNIMPLEMENTED: function `_json_default` has unannotated parameter(s): value (core/support/api_client.py:55:0)

// UNIMPLEMENTED: class _Query: field `client` has no usable type annotation (from the __init__ parameter) (core/support/api_client.py:65:0)

// UNIMPLEMENTED: class _RPC: field `client` has no usable type annotation (from the __init__ parameter) (core/support/api_client.py:147:0)

// UNIMPLEMENTED: class APIClient: field `base_url` has no usable type annotation (from the __init__ parameter) (core/support/api_client.py:157:0)

pub const _client_ready: bool = false;

pub fn create_client_from_env(env: Option<HashMap<String, String>>) -> Option<APIClient> {
    env = if env.is_none() { os.environ } else { env };
    let mut base_url = env.get("BOT_API_BASE_URL") || !("").is_empty().strip();
    let mut api_key = env.get("BOT_API_KEY") || !("").is_empty().strip();
    if !(base_url) || !(api_key) {
        return None;
    }
    let mut timeout = (env.get("BOT_API_TIMEOUT", "10") as f64);
    Some(APIClient::new(base_url, api_key))
}

pub fn get_client() -> Option<APIClient> {
    // UNIMPLEMENTED: statement Global is not supported in v1 (core/support/api_client.py:220:4)
    // UNIMPLEMENTED: `with` context manager is unsupported (core/support/api_client.py:221:4)
}

pub fn _reset_for_tests() {
    // UNIMPLEMENTED: statement Global is not supported in v1 (core/support/api_client.py:229:4)
    // UNIMPLEMENTED: `with` context manager is unsupported (core/support/api_client.py:230:4)
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _lock = __XlateLock::new();
        let mut _client: Option<APIClient> = ();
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
