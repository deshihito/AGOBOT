//! core/general/workshop/workshop.py（加工機・委託加工・ストリーク）と WorkshopCog のテスト。
//!
//! 見るもの: ティア定義と使い捨てモデルの価格（寿命まで回し切れば総生産 EV
//! が価格を上回る）、耐久の消費と寿命での消滅、恒久モデルからの移行、
//! 購入の保存則（コインと加工機の対応、残高不足で不変）、生産の lazy 決済と
//! 貯蔵上限、端数時間の持ち越し、レア率、ストリークの加算/上限/猶予リセット、
//! 委託加工（ロック→時間経過→claim、並行上限）、永続化ラウンドトリップ、
//! レジストリ登録（workshop は読み取り、状態変更系は AI blocked）。

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import json (mapped)

// import random (mapped)

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_workshop.py:17:0)

// import datetime (mapped)

// import pathlib (mapped)

// project import `core.general` resolved via crate::

// project import `core.general.workshop` resolved via crate::

// project import `core.general.items` resolved via crate::

// project import `cogs` resolved via crate::

// UNIMPLEMENTED: project import `cogs.general` has unresolved symbol(s): WorkshopCog (tests/test_workshop.py:27:0)

// UNIMPLEMENTED: function _item_store: return type annotation has no Rust equivalent in v1 (tests/test_workshop.py:32:0)

// UNIMPLEMENTED: function `_ws_store` has unannotated parameter(s): rng (tests/test_workshop.py:36:0)

// UNIMPLEMENTED: class _ScriptedRandom: inheritance from random.Random is not supported in v1 (tests/test_workshop.py:41:0)

// UNIMPLEMENTED: class TierDefinitionTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_workshop.py:54:0)

// UNIMPLEMENTED: class ProductionTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_workshop.py:103:0)

// UNIMPLEMENTED: class StreakTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_workshop.py:155:0)

// UNIMPLEMENTED: class CommissionTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_workshop.py:213:0)

// UNIMPLEMENTED: function `_raw_store` has unannotated parameter(s): machines (tests/test_workshop.py:274:0)

// UNIMPLEMENTED: class DurabilityTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_workshop.py:283:0)

// UNIMPLEMENTED: class MigrationTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_workshop.py:356:0)

// UNIMPLEMENTED: class PersistenceTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_workshop.py:389:0)

// UNIMPLEMENTED: class _FakeWallet: field `balances` has no usable type annotation (from the __init__ parameter) (tests/test_workshop.py:412:0)

// UNIMPLEMENTED: class _FakeBot: field `_cogs` has no usable type annotation (from the __init__ parameter) (tests/test_workshop.py:427:0)

// UNIMPLEMENTED: class BuyMachineFlowTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_workshop.py:435:0)

// UNIMPLEMENTED: class RegistryTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_workshop.py:480:0)

pub fn main() {
    {
        let _ = 0;
        let _ = format!(
            "{}",
            std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
        );
    };
    let mut T0 = datetime(2026, 1, 1, 9, 0);
    unittest.main();
}
