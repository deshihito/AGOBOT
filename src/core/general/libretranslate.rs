//! Small async client for a self-hosted LibreTranslate instance.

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

// from __future__ import annotations (compile-time only)

// import os (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `aiohttp` has no Rust mapping (core/general/libretranslate.py:7:0)

#[derive(Clone, Debug, serde::Serialize)]
pub struct LibreTranslateError {
    pub message: String,
}
impl LibreTranslateError {
    pub fn new(message: String) -> Self {
        Self { message }
    }
    pub fn __xlate_placeholder() -> Self {
        Self {
            message: String::new(),
        }
    }
}
impl std::fmt::Display for LibreTranslateError {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct LibreTranslateClient {
    pub base_url: String,
    pub api_key: Option<String>,
    pub timeout: Option<Value>,
}
impl LibreTranslateClient {
    pub fn __xlate_placeholder() -> Self {
        Self {
            base_url: String::new(),
            api_key: None,
            timeout: None,
        }
    }
    pub fn new(base_url: Option<String>, api_key: Option<String>, timeout: f64) -> Self {
        let mut __this = Self {
            base_url: String::new(),
            api_key: None,
            timeout: None,
        };
        __this.base_url = {
            let __chars = "/";
            {
                let __v = (base_url).clone();
                if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                    __v.unwrap()
                } else {
                    std::env::var(&"LIBRETRANSLATE_URL")
                        .unwrap_or_else(|_| "http://127.0.0.1:18080".to_string())
                }
            }
            .trim_end_matches(|__c: char| __chars.contains(__c))
            .to_string()
        };
        __this.api_key = if api_key.is_some() {
            Some(api_key.clone().unwrap())
        } else {
            Some(std::env::var(&"LIBRETRANSLATE_API_KEY").unwrap_or_else(|_| "".to_string()))
        };
        __this.timeout = Some(serde_json::to_value(&(aiohttp.ClientTimeout())).unwrap());
        __this
    }
    pub async fn translate(
        &mut self,
        text: String,
        source: String,
        target: String,
        fmt: String,
    ) -> String {
        let mut payload: Value = serde_json::Value::Object(
            vec![
                (("q").to_string(), serde_json::to_value(&(text)).unwrap()),
                (
                    ("source").to_string(),
                    serde_json::to_value(&(source)).unwrap(),
                ),
                (
                    ("target").to_string(),
                    serde_json::to_value(&(target)).unwrap(),
                ),
                (
                    ("format").to_string(),
                    serde_json::to_value(&(fmt)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        if (self.api_key).as_ref().is_some_and(|__x| !__x.is_empty()) {
            payload["api_key"] = serde_json::to_value(&(self.api_key)).unwrap();
        }
        // UNIMPLEMENTED: except handler for unmodeled exception `aiohttp.ClientError` is unsupported (inheritance hierarchy cannot be verified statically) (core/general/libretranslate.py:31:8)
        let mut translated =
            if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
                data.get("translatedText")
            } else {
                ()
            };
        if !(todo!("UNIMPLEMENTED: isinstance target/class is not statically known")) {
            __xlate_raise(
                "LibreTranslateError|RuntimeError|Exception",
                format!(
                    "{}",
                    format!("LibreTranslate returned an invalid response: {}", data)
                ),
            );
        }
        translated
    }
    pub async fn health(&mut self) -> bool {
        // UNIMPLEMENTED: except handler for unmodeled exception `aiohttp.ClientError` is unsupported (inheritance hierarchy cannot be verified statically) (core/general/libretranslate.py:47:8)
        unreachable!();
    }
}

fn main() {}
