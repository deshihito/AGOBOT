//! fastHTML（Bot 側: core/general/fast_html.py）のテスト。
//!
//! サーバーは実体を保存せず、Discord CDN の添付 URL を BOT_API_KEY で
//! HMAC 署名したトークンに包むだけ。その生成・検証ラウンドトリップ、
//! 改竄検知、待ちフローの分岐、無効化ボタンの挙動を、
//! Discord / 外部ネットワークに接続せず偽オブジェクトで確かめる。

use std::collections::HashMap;

fn __pymod(a: i64, b: i64) -> i64 {
    if b == 0 {
        __xlate_raise("ZeroDivisionError", "integer modulo by zero".to_string());
    }
    let r = a % b;
    if r != 0 && ((r < 0) != (b < 0)) {
        r + b
    } else {
        r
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

// import asyncio (mapped)

// UNIMPLEMENTED: import `base64` has no Rust mapping (tests/test_fast_html.py:10:0)

// UNIMPLEMENTED: import `hashlib` has no Rust mapping (tests/test_fast_html.py:11:0)

// UNIMPLEMENTED: import `hmac` has no Rust mapping (tests/test_fast_html.py:12:0)

// import json (mapped)

// import os (mapped)

// import time (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_fast_html.py:16:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_fast_html.py:17:0)

// project import `core.general` resolved via crate::

pub use crate::core::general::fast_html::fast_html_public_url;
pub use crate::core::general::fast_html::FastHtmlMixin;
// UNIMPLEMENTED: project import `core.general.fast_html` has unresolved symbol(s): FAST_HTML_MAX_BYTES, FAST_HTML_TTL_SECONDS, FastHtmlResultView, _fast_html_attachment, create_fast_html_token, fast_html_attachment_error, fast_html_cdn_url_ok (tests/test_fast_html.py:22:0)

pub fn _b64url_decode(text: String) -> Vec<u8> {
    base64.urlsafe_b64decode(format!(
        "{}{}",
        text,
        "=" * __pymod(-((text).chars().count() as i64), 4)
    ))
}

pub fn _verify_token(token: String, key: Vec<u8>) -> Value {
    let (mut version, mut payload_b64, mut sig_b64) = token
        .split(&".")
        .map(|__s| __s.to_string())
        .collect::<Vec<String>>();
    if version != "v1" {
        __xlate_raise("ValueError", format!("{}", "bad version"));
    }
    let mut expected = hmac
        .new(
            key,
            format!("{}.{}", version, payload_b64).encode("ascii"),
            hashlib.sha256,
        )
        .digest();
    if !(hmac.compare_digest(expected, _b64url_decode(sig_b64))) {
        __xlate_raise("ValueError", format!("{}", "bad signature"));
    }
    serde_json::from_str::<serde_json::Value>(&_b64url_decode(payload_b64)).unwrap()
}

// UNIMPLEMENTED: class _Att: field `filename` has no usable type annotation (from the __init__ parameter) (tests/test_fast_html.py:64:0)

// UNIMPLEMENTED: class _Msg: field `attachments` has no usable type annotation (from the __init__ parameter) (tests/test_fast_html.py:76:0)

// UNIMPLEMENTED: class AttachmentTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_fast_html.py:81:0)

pub struct _PinnedKey {}
impl _PinnedKey {
    pub fn setUp(&self) {
        self._env = patch.dict(
            os.environ,
            HashMap::from([("BOT_API_KEY".to_string(), "test-key")]),
        );
        self._env.start();
        self.addCleanup(self._env.stop);
    }
}

// UNIMPLEMENTED: class TokenTest: inheritance from _PinnedKey, unittest.TestCase is not supported in v1 (tests/test_fast_html.py:122:0)

// UNIMPLEMENTED: class _FakeUser: field `id` has no usable type annotation (from the __init__ parameter) (tests/test_fast_html.py:169:0)

// UNIMPLEMENTED: class _FakeChannel: field `id` has no usable type annotation (from the __init__ parameter) (tests/test_fast_html.py:174:0)

// UNIMPLEMENTED: class _FakeMessage: field `author` has no usable type annotation (from the __init__ parameter) (tests/test_fast_html.py:179:0)

// UNIMPLEMENTED: class _FakeInteraction: field `user` has no usable type annotation (from the __init__ parameter) (tests/test_fast_html.py:192:0)

// UNIMPLEMENTED: class _Harness: inheritance from FastHtmlMixin is not supported in v1 (tests/test_fast_html.py:201:0)

// UNIMPLEMENTED: class FlowTest: inheritance from _PinnedKey, unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_fast_html.py:212:0)

// UNIMPLEMENTED: function `_find_button` has unannotated parameter(s): view, name (tests/test_fast_html.py:303:0)

// UNIMPLEMENTED: class _ButtonInteraction: field `user` has no usable type annotation (from the __init__ parameter) (tests/test_fast_html.py:315:0)

// UNIMPLEMENTED: class ResultViewDeleteTest: inheritance from _PinnedKey, unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_fast_html.py:323:0)

// UNIMPLEMENTED: return type of `_ai_candidate_ids` cannot be determined uniquely from its return statements (tests/test_fast_html.py:358:0)

// UNIMPLEMENTED: class RegistryTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_fast_html.py:370:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        {
            let __k = "BOT_API_KEY".to_string();
            let __d = "test-key".to_string();
            match std::env::var(&__k) {
                Ok(__v) => __v,
                Err(_) => {
                    std::env::set_var(&__k, &__d);
                    __d
                }
            }
        };
        let mut CDN_URL = format!("{}{}", "https://cdn.discordapp.com/attachments/1234567890123456789/1234567890123456789/page.html?ex=6735abcd1234ef56&is=67345abc1234ef56&hm=", "a" * 64);
        let mut MEDIA_URL = format!("{}{}", "https://media.discordapp.net/attachments/1234567890123456789/1234567890123456789/page.html?ex=6735abcd&is=67345abc&hm=", "b" * 64);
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
