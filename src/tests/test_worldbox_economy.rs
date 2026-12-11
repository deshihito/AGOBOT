//! AGO WORLD BOX 経済ブリッジ（Bot 側ワーカー）のテスト。
//!
//! kv / wallet / 原資ストア / 履歴記録は CirculationCog への注入と同じ
//! シームでフェイクに差し替える（実モジュールは discord / config を
//! import しないため、この環境でもそのまま検証できる）。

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

// import time (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_worldbox_economy.py:11:0)

// project import `core.general.circulation` resolved via crate::

pub const ME: &str = "611111111111111111";

pub const OTHER: &str = "622222222222222222";

pub const NEW_USER_BALANCE: i64 = 10000;

pub struct FakeKV {
    pub fail_load: bool,
    pub set_calls: i64,
}
impl FakeKV {
    pub fn new() -> Self {
        // UNIMPLEMENTED: annotated assignment target is unsupported (tests/test_worldbox_economy.py:22:8)
        // UNIMPLEMENTED: annotated assignment target is unsupported (tests/test_worldbox_economy.py:25:8)
        // UNIMPLEMENTED: annotated assignment target is unsupported (tests/test_worldbox_economy.py:26:8)
        Self {
            fail_load: false,
            set_calls: 0,
        }
    }
    // UNIMPLEMENTED: return type of `load_all` cannot be determined uniquely from its return statements (tests/test_worldbox_economy.py:28:4)
    // UNIMPLEMENTED: function `load_one` has unannotated parameter(s): key (tests/test_worldbox_economy.py:33:4)
    // UNIMPLEMENTED: function `set` has unannotated parameter(s): key, value (tests/test_worldbox_economy.py:36:4)
    // UNIMPLEMENTED: function `delete` has unannotated parameter(s): key (tests/test_worldbox_economy.py:42:4)
}

#[derive(Clone, Debug)]
pub struct FakeRPCError {
    pub message: String,
}
impl FakeRPCError {
    pub fn new(message: String) -> Self {
        Self { message }
    }
}
impl std::fmt::Display for FakeRPCError {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

pub struct FakeWallet {
    pub none_on_positive: bool,
    pub none_on_positive_once: bool,
    pub transfer_mode: String,
}
impl FakeWallet {
    // UNIMPLEMENTED: class variable `INSUFFICIENT` has no determinable type (tests/test_worldbox_economy.py:54:4)
    pub fn new() -> Self {
        // UNIMPLEMENTED: annotated assignment target is unsupported (tests/test_worldbox_economy.py:57:8)
        // UNIMPLEMENTED: annotated assignment target is unsupported (tests/test_worldbox_economy.py:58:8)
        Self {
            none_on_positive: false,
            none_on_positive_once: false,
            transfer_mode: "ok".to_string(),
        }
    }
    // UNIMPLEMENTED: function `_change_balance` has unannotated parameter(s): user_id, delta, require_funds, create_with (tests/test_worldbox_economy.py:63:4)
    // UNIMPLEMENTED: function `_transfer_atomic` has unannotated parameter(s): sender_id, receiver_id, amount (tests/test_worldbox_economy.py:82:4)
}

pub struct FakeEconomyStore {
    pub pool: i64,
    pub treasury: i64,
    pub pay_calls: i64,
}
impl FakeEconomyStore {
    pub fn new(pool: i64, treasury: i64) -> Self {
        Self {
            pool,
            treasury,
            pay_calls: 0,
        }
    }
    pub fn pay_house(&self, amount: i64) -> Value {
        self.pay_calls += 1;
        let mut paid = std::cmp::min(amount, self.pool + self.treasury);
        let mut from_pool = std::cmp::min(self.pool, paid);
        self.pool -= from_pool;
        self.treasury -= paid - from_pool;
        serde_json::json!({ "paid": paid, "pool": from_pool, "treasury": paid - from_pool })
    }
    // UNIMPLEMENTED: function `refund_house` has unannotated parameter(s): breakdown (tests/test_worldbox_economy.py:110:4)
    pub fn add_loss(&self, amount: i64) -> Value {
        let mut pool_part = ((amount as f64) * 0.7 as i64);
        self.pool += pool_part;
        self.treasury += amount - pool_part;
        serde_json::json!({ "pool": pool_part, "treasury": amount - pool_part })
    }
}

// UNIMPLEMENTED: class WorkerCase: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_worldbox_economy.py:121:0)

// UNIMPLEMENTED: class TestParseOp: inheritance from unittest.TestCase is not supported in v1 (tests/test_worldbox_economy.py:170:0)

// UNIMPLEMENTED: class TestSpend: inheritance from WorkerCase is not supported in v1 (tests/test_worldbox_economy.py:206:0)

// UNIMPLEMENTED: class TestEarn: inheritance from WorkerCase is not supported in v1 (tests/test_worldbox_economy.py:238:0)

// UNIMPLEMENTED: class TestTransfer: inheritance from WorkerCase is not supported in v1 (tests/test_worldbox_economy.py:374:0)

// UNIMPLEMENTED: class TestSteal: inheritance from WorkerCase is not supported in v1 (tests/test_worldbox_economy.py:423:0)

// UNIMPLEMENTED: class TestGamble: inheritance from WorkerCase is not supported in v1 (tests/test_worldbox_economy.py:470:0)

// UNIMPLEMENTED: class TestGamblePrepaid: inheritance from WorkerCase is not supported in v1 (tests/test_worldbox_economy.py:555:0)

// UNIMPLEMENTED: class TestQueueBehavior: inheritance from WorkerCase is not supported in v1 (tests/test_worldbox_economy.py:621:0)

// UNIMPLEMENTED: class TestAppliedLedger: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_worldbox_economy.py:691:0)

// UNIMPLEMENTED: class TestParseApplied: inheritance from unittest.TestCase is not supported in v1 (tests/test_worldbox_economy.py:896:0)

// UNIMPLEMENTED: class TestNextPollDelay: inheritance from unittest.TestCase is not supported in v1 (tests/test_worldbox_economy.py:914:0)

// UNIMPLEMENTED: class TestAdaptiveEconomyLoop: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_worldbox_economy.py:935:0)

pub fn test_apply_metric_aggregates_by_reason() {
    // UNIMPLEMENTED: project import `core.general.circulation.worldbox_economy` has unresolved symbol(s): apply_metric (tests/test_worldbox_economy.py:992:4)
    let mut rec = apply_metric(
        (),
        HashMap::from([
            ("kind".to_string(), "earn"),
            ("reason".to_string(), "shop_sale"),
        ]),
        120,
        5000,
    );
    if !(rec
        == serde_json::json!({ "earn": HashMap::from([("shop_sale".to_string(), 120)]), "spend": serde_json::json!({  }), "bankroll": 5000 }))
    {
        __xlate_raise("AssertionError", String::new());
    }
    rec = apply_metric(
        rec,
        HashMap::from([
            ("kind".to_string(), "earn"),
            ("reason".to_string(), "shop_sale"),
        ]),
        30,
        4800,
    );
    rec = apply_metric(
        rec,
        HashMap::from([
            ("kind".to_string(), "spend"),
            ("reason".to_string(), "arena_entry"),
        ]),
        50,
        4800,
    );
    rec = apply_metric(
        rec,
        serde_json::json!({ "kind": "gamble", "reason": "casino_slot", "amount": 200 }),
        450,
        (),
    );
    rec = apply_metric(
        rec,
        HashMap::from([
            ("kind".to_string(), "transfer"),
            ("reason".to_string(), "gift"),
        ]),
        999,
        (),
    );
    if !(rec["earn"]["shop_sale"] == 150) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(rec["spend"]["arena_entry"] == 50) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(rec["spend"]["casino_bet"] == 200) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(rec["earn"]["casino_payout"] == 450) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(!rec["earn"].contains(&"gift") && !rec["spend"].contains(&"gift")) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(rec["bankroll"] == 4800) {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_wbstate_lines_format() {
    // UNIMPLEMENTED: project import `core.support.worldbox.state` has unresolved symbol(s): build_state_lines (tests/test_worldbox_economy.py:1009:4)
    let mut lines = build_state_lines();
    let mut text = lines.join("\n");
    if !(text.contains("1,500")) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(text.contains("HP 80") && text.contains("剣士") && text.contains("ランク 3")) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(text.contains("計 9 個")) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(text.contains("world")) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(text.contains("テスト国")) {
        __xlate_raise("AssertionError", String::new());
    }
    let mut empty = build_state_lines();
    if !(empty.join("\n").contains("未プレイ")) {
        __xlate_raise("AssertionError", String::new());
    }
}

// UNIMPLEMENTED: class MatchingKV: inheritance from FakeKV is not supported in v1 (tests/test_worldbox_economy.py:1037:0)

// UNIMPLEMENTED: class CountingMetricsKV: inheritance from FakeKV is not supported in v1 (tests/test_worldbox_economy.py:1062:0)

// UNIMPLEMENTED: class TestPendingFastPath: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_worldbox_economy.py:1074:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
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
