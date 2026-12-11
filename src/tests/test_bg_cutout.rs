//! 背景透過・絵文字/スタンプ化（core/general/bg_cutout.py）のテスト。
//!
//! 移行後のフロー: パネルで用途選択 → 署名付き一時リンク発行（発行者だけに
//! エフェメラルで提示）→ ブラウザ側で処理 → 結果が bot_kv 経由で戻り、
//! Bot が発行元チャンネルへ公開投稿する。ここでは Discord に接続せず
//! 偽オブジェクトで、トークンの署名・検証、発行フロー、結果ポーリングの
//! 計画と投稿を確かめる。ブラウザ側の処理仕様（寸法・サイズ上限・GIF）は
//! web/tests/bgcut.test.mjs 側で確かめる。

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
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
}

// import asyncio (mapped)

// import base64 (mapped)

// import io (mapped)

// import os (mapped)

// import sys (mapped)

// import time (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_bg_cutout.py:17:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_bg_cutout.py:19:0)

// project import `core.general` resolved via crate::

pub use crate::core::general::bg_cutout::create_bgcut_token;
pub use crate::core::general::bg_cutout::BgCutoutMixin;
pub use crate::core::general::bg_cutout::BG_CUTOUT_RESULTS_NAMESPACE;
// UNIMPLEMENTED: project import `core.general.bg_cutout` has unresolved symbol(s): BG_CUTOUT_TTL_SECONDS, bgcut_result_post_plan, bgcut_result_text, verify_bgcut_token (tests/test_bg_cutout.py:26:0)

pub const _TEST_KEY: &str = "test-bot-api-key";

// UNIMPLEMENTED: return type of `_with_key` cannot be determined uniquely from its return statements (tests/test_bg_cutout.py:39:0)

// UNIMPLEMENTED: class TokenTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_bg_cutout.py:45:0)

// UNIMPLEMENTED: class _FakeUser: field `id` has no usable type annotation (from the __init__ parameter) (tests/test_bg_cutout.py:120:0)

// UNIMPLEMENTED: class _FakeChannel: field `id` has no usable type annotation (from the __init__ parameter) (tests/test_bg_cutout.py:126:0)

// UNIMPLEMENTED: class _FakeInteraction: field `user` has no usable type annotation (from the __init__ parameter) (tests/test_bg_cutout.py:136:0)

// UNIMPLEMENTED: class _Harness: inheritance from BgCutoutMixin is not supported in v1 (tests/test_bg_cutout.py:148:0)

// UNIMPLEMENTED: class FlowTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_bg_cutout.py:154:0)

pub const _NOW: f64 = 1700100000.0;

// UNIMPLEMENTED: return type of `_record` cannot be determined uniquely from its return statements (tests/test_bg_cutout.py:221:0)

// UNIMPLEMENTED: class _FakeKv: field `records` has no usable type annotation (from the __init__ parameter) (tests/test_bg_cutout.py:244:0)

// UNIMPLEMENTED: class PostPlanTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_bg_cutout.py:257:0)

// UNIMPLEMENTED: class _FakeBot: field `_channel` has no usable type annotation (from the __init__ parameter) (tests/test_bg_cutout.py:280:0)

// UNIMPLEMENTED: class PollerTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_bg_cutout.py:291:0)

// UNIMPLEMENTED: class RegistryTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_bg_cutout.py:337:0)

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
        if !Vec::<String>::new().contains(&ROOT.to_string_lossy().into_owned()) {
            {
                let _ = 0;
                let _ = ROOT.to_string_lossy().into_owned();
            };
        }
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
