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

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:16:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:18:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:20:0)

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:22:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:23:0)

// UNIMPLEMENTED: import core.game (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:28:0)

// UNIMPLEMENTED: import core.game.gambling (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:29:0)

// UNIMPLEMENTED: import core.general.circulation (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:30:0)

// UNIMPLEMENTED: import core.general.items (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:31:0)

// UNIMPLEMENTED: import cogs (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:32:0)

// UNIMPLEMENTED: import cogs.game (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:33:0)

// UNIMPLEMENTED: import core.game.gambling.cog (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:34:0)

// UNIMPLEMENTED: import tools (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:35:0)

// UNIMPLEMENTED: class _FakeWallet: field `balances` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:42:0)

// UNIMPLEMENTED: class _CreditFailWallet: inheritance from _FakeWallet is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:58:0)

// UNIMPLEMENTED: class _FakeBot: field `_cogs` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:70:0)

// UNIMPLEMENTED: class _ScriptedRandom: inheritance from random.Random is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:78:0)

// UNIMPLEMENTED: function _economy: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:108:0)

// UNIMPLEMENTED: function _cog: parameter `wallet` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:115:0)

// UNIMPLEMENTED: function _total: parameter `wallet` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:126:0)

// UNIMPLEMENTED: class PayHouseTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:135:0)

// UNIMPLEMENTED: class _JackpotRng: field `_randoms` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:193:0)

// UNIMPLEMENTED: class JackpotCapTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:210:0)

// UNIMPLEMENTED: class DoubleMultiplierTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:237:0)

// UNIMPLEMENTED: class BankrollPayoutTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:254:0)

// UNIMPLEMENTED: class ConservationTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:362:0)

// UNIMPLEMENTED: class NewUserBalanceTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:410:0)

// UNIMPLEMENTED: class _FakeUsersIO: field `rows` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:419:0)

// UNIMPLEMENTED: function _reset_fixture: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:435:0)

// UNIMPLEMENTED: class EconomyResetTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_economy_inflation_plan_a.py:456:0)

fn main() {
    sys.path.insert(
        0,
        (std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf()
            .parent()
            .unwrap()
            .to_path_buf()
            .to_string()),
    );
    unittest::main();
}
