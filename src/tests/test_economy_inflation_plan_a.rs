//! 経済インフレ対策A案（配当のバンクロール原資化）のテスト。
//!
//! 見るもの:
//! - EconomyPoolStore.pay_house の引き順（プール→国庫）・不足時キャップ・
//!   負にならないこと、refund_house の内訳復元、total_house_paid の加算と
//!   旧JSON（キー無し）との互換。
//! - 採掘ジャクポットの絶対上限（直下掘りの1.5倍の後にクランプ）。
//! - ダブルアップ倍率 1.6 の cashout 額。
//! - バンクロールが空のとき、各ゲームで「勝ってもベット分は戻る」ことと、
//!   wallet credit 失敗時にバンクロールが巻き戻ること。
//! - 保存則: シード付きで各ゲームを回し、全ユーザー残高＋プール＋国庫の
//!   合計が不変であること。
//! - tools/economy_reset の dry-run 非書込・apply 後の状態・冪等性・
//!   バックアップ/リストアの往復。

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

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_economy_inflation_plan_a.py:23:0)

// import pathlib (mapped)

// project import `core.game` resolved via crate::

// project import `core.game.gambling` resolved via crate::

// project import `core.general.circulation` resolved via crate::

// project import `core.general.items` resolved via crate::

// project import `cogs` resolved via crate::

// UNIMPLEMENTED: project import `cogs.game` has unresolved symbol(s): GamblingCog (tests/test_economy_inflation_plan_a.py:33:0)

pub use crate::core::game::gambling::cog::_double_status_text;

// project import `tools` resolved via crate::

// UNIMPLEMENTED: class _FakeWallet: field `balances` has no usable type annotation (from the __init__ parameter) (tests/test_economy_inflation_plan_a.py:42:0)

// UNIMPLEMENTED: class _CreditFailWallet: inheritance from _FakeWallet is not supported in v1 (tests/test_economy_inflation_plan_a.py:58:0)

// UNIMPLEMENTED: class _FakeBot: field `_cogs` has no usable type annotation (from the __init__ parameter) (tests/test_economy_inflation_plan_a.py:70:0)

// UNIMPLEMENTED: class _ScriptedRandom: inheritance from random.Random is not supported in v1 (tests/test_economy_inflation_plan_a.py:78:0)

// UNIMPLEMENTED: function _economy: return type annotation has no Rust equivalent in v1 (tests/test_economy_inflation_plan_a.py:108:0)

// UNIMPLEMENTED: function `_cog` has unannotated parameter(s): wallet, economy, rng, item_store (tests/test_economy_inflation_plan_a.py:115:0)

// UNIMPLEMENTED: function `_total` has unannotated parameter(s): wallet, economy (tests/test_economy_inflation_plan_a.py:126:0)

// UNIMPLEMENTED: class PayHouseTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_economy_inflation_plan_a.py:135:0)

pub struct _JackpotRng {
    pub _uniform_value: f64,
    pub _randoms: Vec<f64>,
}
impl _JackpotRng {
    pub fn new(uniform_value: f64) -> Self {
        Self {
            _uniform_value: uniform_value,
            _randoms: vec![0.99, 0.0],
        }
    }
    // UNIMPLEMENTED: function `randint` has unannotated parameter(s): a, b (tests/test_economy_inflation_plan_a.py:200:4)
    pub fn random(&self) -> f64 {
        if !(self._randoms).is_empty() {
            {
                let __i = 0;
                let __len = self._randoms.len() as i64;
                let __pos = if __i < 0 { __len + __i } else { __i };
                if __pos < 0 || __pos >= __len {
                    __xlate_raise("IndexError", "pop index out of range".to_string());
                }
                self._randoms.remove(__pos as usize)
            }
        } else {
            0.99
        }
    }
    // UNIMPLEMENTED: function `uniform` has unannotated parameter(s): a, b (tests/test_economy_inflation_plan_a.py:206:4)
}

// UNIMPLEMENTED: class JackpotCapTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_economy_inflation_plan_a.py:210:0)

// UNIMPLEMENTED: class DoubleMultiplierTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_economy_inflation_plan_a.py:237:0)

// UNIMPLEMENTED: class BankrollPayoutTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_economy_inflation_plan_a.py:254:0)

// UNIMPLEMENTED: class ConservationTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_economy_inflation_plan_a.py:362:0)

// UNIMPLEMENTED: class NewUserBalanceTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_economy_inflation_plan_a.py:410:0)

// UNIMPLEMENTED: class _FakeUsersIO: field `rows` has no usable type annotation (from the __init__ parameter) (tests/test_economy_inflation_plan_a.py:419:0)

// UNIMPLEMENTED: return type of `_reset_fixture` cannot be determined uniquely from its return statements (tests/test_economy_inflation_plan_a.py:435:0)

// UNIMPLEMENTED: class EconomyResetTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_economy_inflation_plan_a.py:456:0)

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
