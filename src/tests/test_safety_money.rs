//! マネー系セーフティ修正（クラスタ3）の回帰テスト。
//!
//! 対象:
//! - E-2+E-6 claim_starter の prison チェックと flush 永続化
//! - B-2 公開マネーパネルに逮捕状態を出さない（本人へは ephemeral）
//! - B-8 PayModal 後の確認ステップ / E-8a WalletCog.pay の prison 再チェック
//! - E-1 アイテム売却・市場売却の flush-before-wallet
//! - E-5b 市場モーダルの NaN/inf 拒否
//! - E-5c アイテム購入の debit 後失敗時返金の戻り値確認

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import logging (mapped)

// import random (mapped)

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_safety_money.py:18:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `types` has runtime use (SimpleNamespace) and is not erased (tests/test_safety_money.py:20:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_safety_money.py:21:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_safety_money.py:25:0)

// project import `core.general.money_panel` resolved via crate::

// project import `core.general.money_panel` resolved via crate::

// project import `core.game.hub` resolved via crate::

// project import `core.general.items` resolved via crate::

// project import `core.general.market` resolved via crate::

// project import `cogs` resolved via crate::

// UNIMPLEMENTED: project import `cogs.general` has unresolved symbol(s): ItemsCog (tests/test_safety_money.py:33:0)

// UNIMPLEMENTED: project import `cogs.general` has unresolved symbol(s): MarketCog, TradeModal (tests/test_safety_money.py:34:0)

// UNIMPLEMENTED: project import `cogs.general` has unresolved symbol(s): MoneyPanelCog, status_embed (tests/test_safety_money.py:35:0)

// UNIMPLEMENTED: project import `core.general.panel` has unresolved symbol(s): PayConfirmView, PayModal (tests/test_safety_money.py:36:0)

pub use crate::core::support::messages::MARKET_INVALID_AMOUNT;

// UNIMPLEMENTED: class _FakeWallet: field `balances` has no usable type annotation (from the __init__ parameter) (tests/test_safety_money.py:44:0)

// UNIMPLEMENTED: class _FakeBot: field `_cogs` has no usable type annotation (from the __init__ parameter) (tests/test_safety_money.py:63:0)

// UNIMPLEMENTED: class _FakeResponse: field `sent` has no usable type annotation (from the __init__ parameter) (tests/test_safety_money.py:79:0)

// UNIMPLEMENTED: class _FakeFollowup: field `sent` has no usable type annotation (from the __init__ parameter) (tests/test_safety_money.py:99:0)

// UNIMPLEMENTED: class _FakeMessage: field `edits` has no usable type annotation (from the __init__ parameter) (tests/test_safety_money.py:107:0)

// UNIMPLEMENTED: class _FakeInteraction: field `user` has no usable type annotation (from the __init__ parameter) (tests/test_safety_money.py:115:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_safety_money.py:132:0)

// UNIMPLEMENTED: function `_button` has unannotated parameter(s): view, label (tests/test_safety_money.py:138:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_safety_money.py:145:0)

// UNIMPLEMENTED: class ClaimStarterSafetyTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_safety_money.py:164:0)

// UNIMPLEMENTED: class MoneyPanelPrisonDisplayTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_safety_money.py:214:0)

// UNIMPLEMENTED: class PayPrisonRecheckTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_safety_money.py:260:0)

// UNIMPLEMENTED: class _RecordingWalletCog: field `pay_calls` has no usable type annotation (from the __init__ parameter) (tests/test_safety_money.py:303:0)

// UNIMPLEMENTED: class PayConfirmFlowTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_safety_money.py:311:0)

// UNIMPLEMENTED: class FlushBeforeWalletTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_safety_money.py:375:0)

// UNIMPLEMENTED: class TradeModalFiniteTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_safety_money.py:440:0)

// UNIMPLEMENTED: class ItemBuyRefundFailureTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_safety_money.py:475:0)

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
    unittest.main();
}
