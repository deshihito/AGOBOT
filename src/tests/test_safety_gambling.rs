//! ギャンブル系セーフティ修正（監査 E-1/E-5a/E-5c/E-8b/E-10/E-13）の回帰テスト。
//!
//! 見るもの:
//! - E-10: bj_duel の対戦中中断／タイムアウトは中断側の敗北（waiting の
//!   取り消しだけ全額返金）。両パネルから二重に決着しない。
//! - E-8b: 手動キャンセルは prison チェックで弾く。タイムアウトの自動
//!   決着はチェックを経ず敗北扱いで確定する。
//! - E-5a: スロット6ペナルティは残高までクランプされ負数にならない。
//! - E-5c: 開始系（slot/double/blackjack）の debit 後失敗時の返金は戻り値を
//!   確認し、返金失敗時は critical ログ＋運営連絡の文言が出る。
//! - E-1: _refund_orphaned は返金 credit の前にストアを flush する。
//! - E-13: GamblingStore の既定 RNG は SystemRandom。

use std::collections::HashMap;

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

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import json (mapped)

// import random (mapped)

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_safety_gambling.py:21:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_safety_gambling.py:23:0)

// project import `core.game.gambling` resolved via crate::

// project import `core.general.circulation` resolved via crate::

pub use crate::core::general::items::items::ItemError;

// project import `cogs` resolved via crate::

// project import `core.game.gambling.cog` resolved via crate::

// UNIMPLEMENTED: project import `cogs.game` has unresolved symbol(s): GamblingCog (tests/test_safety_gambling.py:32:0)

// UNIMPLEMENTED: class _ScriptedRandom: inheritance from random.Random is not supported in v1 (tests/test_safety_gambling.py:35:0)

// UNIMPLEMENTED: class _CardRng: field `_cards` has no usable type annotation (from the __init__ parameter) (tests/test_safety_gambling.py:51:0)

// UNIMPLEMENTED: class _FakeWallet: field `balances` has no usable type annotation (from the __init__ parameter) (tests/test_safety_gambling.py:64:0)

// UNIMPLEMENTED: class _RefundFailWallet: inheritance from _FakeWallet is not supported in v1 (tests/test_safety_gambling.py:80:0)

// UNIMPLEMENTED: class _FakeBot: field `_cogs` has no usable type annotation (from the __init__ parameter) (tests/test_safety_gambling.py:92:0)

// UNIMPLEMENTED: function `_cog` has unannotated parameter(s): wallet, rng, cards (tests/test_safety_gambling.py:100:0)

// UNIMPLEMENTED: function `_playing_duel` has unannotated parameter(s): wallet (tests/test_safety_gambling.py:114:0)

// UNIMPLEMENTED: class DefaultRngTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_safety_gambling.py:126:0)

// UNIMPLEMENTED: class CancelDuelStoreTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_safety_gambling.py:143:0)

// UNIMPLEMENTED: class CancelDuelCogTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_safety_gambling.py:185:0)

// UNIMPLEMENTED: class SlotPenaltyClampTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_safety_gambling.py:258:0)

pub fn _raise_item_error(_args: Vec<Value>, _kwargs: HashMap<String, Value>) {
    __xlate_raise(
        "ItemError",
        format!("{}", "開始できません（テスト用の失敗）"),
    );
}

// UNIMPLEMENTED: class StartRefundCheckTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_safety_gambling.py:290:0)

// UNIMPLEMENTED: class RefundOrphanedFlushOrderTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_safety_gambling.py:328:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        {
            let _ = 0;
            let _ = std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .to_string_lossy()
                .into_owned();
        };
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
