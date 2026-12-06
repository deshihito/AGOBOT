//! core/general/workshop/workshop.py（加工機・委託加工・ストリーク）と WorkshopCog のテスト。
//!
//! 見るもの: ティア定義と使い捨てモデルの価格（寿命まで回し切れば総生産 EV
//! が価格を上回る）、耐久の消費と寿命での消滅、恒久モデルからの移行、
//! 購入の保存則（コインと加工機の対応、残高不足で不変）、生産の lazy 決済と
//! 貯蔵上限、端数時間の持ち越し、レア率、ストリークの加算/上限/猶予リセット、
//! 委託加工（ロック→時間経過→claim、並行上限）、永続化ラウンドトリップ、
//! レジストリ登録（workshop は読み取り、状態変更系は AI blocked）。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/tests/test_workshop.py:10:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_workshop.py:12:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/tests/test_workshop.py:14:0)

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_workshop.py:16:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_workshop.py:17:0)

// UNIMPLEMENTED: import datetime (/home/hatch/workspace/BOT-xlate-src/tests/test_workshop.py:18:0)

// UNIMPLEMENTED: import core.general (/home/hatch/workspace/BOT-xlate-src/tests/test_workshop.py:23:0)

// UNIMPLEMENTED: import core.general.workshop (/home/hatch/workspace/BOT-xlate-src/tests/test_workshop.py:24:0)

// UNIMPLEMENTED: import core.general.items (/home/hatch/workspace/BOT-xlate-src/tests/test_workshop.py:25:0)

// UNIMPLEMENTED: import cogs (/home/hatch/workspace/BOT-xlate-src/tests/test_workshop.py:26:0)

// UNIMPLEMENTED: import cogs.general (/home/hatch/workspace/BOT-xlate-src/tests/test_workshop.py:27:0)

// UNIMPLEMENTED: function _item_store: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_workshop.py:32:0)

// UNIMPLEMENTED: function _ws_store: parameter `rng` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_workshop.py:36:0)

// UNIMPLEMENTED: class _ScriptedRandom: inheritance from random.Random is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_workshop.py:41:0)

// UNIMPLEMENTED: class TierDefinitionTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_workshop.py:54:0)

// UNIMPLEMENTED: class ProductionTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_workshop.py:103:0)

// UNIMPLEMENTED: class StreakTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_workshop.py:155:0)

// UNIMPLEMENTED: class CommissionTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_workshop.py:213:0)

// UNIMPLEMENTED: function _raw_store: parameter `machines` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_workshop.py:274:0)

// UNIMPLEMENTED: class DurabilityTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_workshop.py:283:0)

// UNIMPLEMENTED: class MigrationTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_workshop.py:356:0)

// UNIMPLEMENTED: class PersistenceTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_workshop.py:389:0)

// UNIMPLEMENTED: class _FakeWallet: field `balances` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_workshop.py:412:0)

// UNIMPLEMENTED: class _FakeBot: field `_cogs` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_workshop.py:427:0)

// UNIMPLEMENTED: class BuyMachineFlowTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_workshop.py:435:0)

// UNIMPLEMENTED: class RegistryTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_workshop.py:480:0)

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
    let mut T0 = datetime(2026, 1, 1, 9, 0);
    unittest::main();
}
