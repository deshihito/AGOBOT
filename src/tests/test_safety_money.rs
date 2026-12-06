//! マネー系セーフティ修正（クラスタ3）の回帰テスト。
//!
//! 対象:
//! - E-2+E-6 claim_starter の prison チェックと flush 永続化
//! - B-2 公開マネーパネルに逮捕状態を出さない（本人へは ephemeral）
//! - B-8 PayModal 後の確認ステップ / E-8a WalletCog.pay の prison 再チェック
//! - E-1 アイテム売却・市場売却の flush-before-wallet
//! - E-5b 市場モーダルの NaN/inf 拒否
//! - E-5c アイテム購入の debit 後失敗時返金の戻り値確認

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:11:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:13:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:14:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:15:0)

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:17:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:18:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:20:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:21:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:25:0)

// UNIMPLEMENTED: import core.general.money_panel (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:27:0)

// UNIMPLEMENTED: import core.general.money_panel (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:28:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:29:0)

// UNIMPLEMENTED: import core.general.items (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:30:0)

// UNIMPLEMENTED: import core.general.market (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:31:0)

// UNIMPLEMENTED: import cogs (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:32:0)

// UNIMPLEMENTED: import cogs.general (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:33:0)

// UNIMPLEMENTED: import cogs.general (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:34:0)

// UNIMPLEMENTED: import cogs.general (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:35:0)

// UNIMPLEMENTED: import core.general.panel (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:36:0)

// UNIMPLEMENTED: import core.support.messages (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:37:0)

// UNIMPLEMENTED: class _FakeWallet: field `balances` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:44:0)

// UNIMPLEMENTED: class _FakeBot: field `_cogs` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:63:0)

// UNIMPLEMENTED: class _FakeResponse: field `sent` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:79:0)

// UNIMPLEMENTED: class _FakeFollowup: field `sent` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:99:0)

// UNIMPLEMENTED: class _FakeMessage: field `edits` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:107:0)

// UNIMPLEMENTED: class _FakeInteraction: field `user` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:115:0)

// UNIMPLEMENTED: function _user: parameter `user_id` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:132:0)

// UNIMPLEMENTED: function _button: parameter `view` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:138:0)

// UNIMPLEMENTED: function _panel_cog: parameter `tmp` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:145:0)

// UNIMPLEMENTED: class ClaimStarterSafetyTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:164:0)

// UNIMPLEMENTED: class MoneyPanelPrisonDisplayTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:214:0)

// UNIMPLEMENTED: class PayPrisonRecheckTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:260:0)

// UNIMPLEMENTED: class _RecordingWalletCog: field `pay_calls` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:303:0)

// UNIMPLEMENTED: class PayConfirmFlowTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:311:0)

// UNIMPLEMENTED: class FlushBeforeWalletTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:375:0)

// UNIMPLEMENTED: class TradeModalFiniteTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:440:0)

// UNIMPLEMENTED: class ItemBuyRefundFailureTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_money.py:475:0)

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
