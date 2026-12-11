//! DeepAI Code ルート (core/general/ai/ai_deepai_code.py) の単体テスト。
//!
//! 上流への実リクエストは行わず、転送層 (_request / _resolve_lane) を差し替えて
//! ヘッダ構築・レーン探査・整形・エラー変換・目録パースを検証する。

use std::path::PathBuf;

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
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
}

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `hashlib` has no Rust mapping (tests/test_ai_deepai_code.py:8:0)

// UNIMPLEMENTED: import `importlib.util` has no Rust mapping (tests/test_ai_deepai_code.py:9:0)

// import os (mapped)

// import pathlib (mapped)

// import re (mapped)

// UNIMPLEMENTED: import `types` has runtime use (SimpleNamespace) and is not erased (tests/test_ai_deepai_code.py:13:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_ai_deepai_code.py:14:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_ai_deepai_code.py:15:0)

// project import `core.general.ai` resolved via crate::

pub const RAW_MACHINE_ID: &str = "ABCD-1234 Machine";

pub const MODELS_PAYLOAD: &[(&str, &[&[(&str, &str)]])] = &[(
    "data",
    &[
        &[
            ("id", "glm-5.3-flash"),
            ("name", "GLM 5.3 Flash"),
            ("input", &["text", "image"]),
            ("theosPerRequest", "0"),
            ("premier", false),
        ],
        &[
            ("id", "claude-opus-5-5"),
            ("name", "Claude Opus 5.5"),
            ("input", &["text"]),
            ("theosPerRequest", "15"),
            ("premier", true),
        ],
        &[
            ("id", "gpt-6-astra"),
            ("name", "GPT-6 Astra"),
            ("input", &["text", "image"]),
            ("theosPerRequest", "50"),
            ("api", "openai-responses"),
        ],
        &[
            ("id", "bare-model"),
            ("input", &["text"]),
            ("theosPerRequest", "3"),
        ],
    ],
)];

// UNIMPLEMENTED: function `load_cog` has unannotated parameter(s): name (tests/test_ai_deepai_code.py:36:0)

pub struct Typing {}
impl Typing {
    pub async fn __aenter__(&self) -> Typing {
        self
    }
    // UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_ai_deepai_code.py:49:4)
}

// UNIMPLEMENTED: class FakeResponse: field `status` has no usable type annotation (from the __init__ parameter) (tests/test_ai_deepai_code.py:53:0)

// UNIMPLEMENTED: class FakeSession: field `response` has no usable type annotation (from the __init__ parameter) (tests/test_ai_deepai_code.py:73:0)

// UNIMPLEMENTED: class DeepAICodeUnitTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_ai_deepai_code.py:86:0)

// UNIMPLEMENTED: class DeepAICodeAsyncTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_ai_deepai_code.py:178:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut ROOT = __xlate_index(
            &std::env::current_exe()
                .unwrap()
                .ancestors()
                .skip(1)
                .map(|__p| __p.to_path_buf())
                .collect::<Vec<std::path::PathBuf>>(),
            1 as i64,
        );
        let mut EXPECTED_FINGERPRINT = hashlib
            .sha256(vec![
                97u8, 98u8, 99u8, 100u8, 45u8, 49u8, 50u8, 51u8, 52u8, 109u8, 97u8, 99u8, 104u8,
                105u8, 110u8, 101u8,
            ])
            .hexdigest();
        unittest.main();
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
