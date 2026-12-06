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

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_gambling.py:14:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_gambling.py:16:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_gambling.py:18:0)

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_gambling.py:20:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_gambling.py:21:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_gambling.py:23:0)

// UNIMPLEMENTED: import core.game.gambling (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_gambling.py:27:0)

// UNIMPLEMENTED: import core.general.circulation (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_gambling.py:28:0)

// UNIMPLEMENTED: import core.general.items.items (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_gambling.py:29:0)

// UNIMPLEMENTED: import cogs (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_gambling.py:30:0)

// UNIMPLEMENTED: import core.game.gambling.cog (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_gambling.py:31:0)

// UNIMPLEMENTED: import cogs.game (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_gambling.py:32:0)

// UNIMPLEMENTED: class _ScriptedRandom: inheritance from random.Random is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_gambling.py:35:0)

// UNIMPLEMENTED: class _CardRng: field `_cards` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_gambling.py:51:0)

// UNIMPLEMENTED: class _FakeWallet: field `balances` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_gambling.py:64:0)

// UNIMPLEMENTED: class _RefundFailWallet: inheritance from _FakeWallet is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_gambling.py:80:0)

// UNIMPLEMENTED: class _FakeBot: field `_cogs` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_gambling.py:92:0)

// UNIMPLEMENTED: function _cog: parameter `wallet` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_gambling.py:100:0)

// UNIMPLEMENTED: function _playing_duel: parameter `wallet` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_gambling.py:114:0)

// UNIMPLEMENTED: class DefaultRngTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_gambling.py:126:0)

// UNIMPLEMENTED: class CancelDuelStoreTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_gambling.py:143:0)

// UNIMPLEMENTED: class CancelDuelCogTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_gambling.py:185:0)

// UNIMPLEMENTED: class SlotPenaltyClampTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_gambling.py:258:0)

// UNIMPLEMENTED: function _raise_item_error: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_gambling.py:286:0)

// UNIMPLEMENTED: class StartRefundCheckTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_gambling.py:290:0)

// UNIMPLEMENTED: class RefundOrphanedFlushOrderTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_gambling.py:328:0)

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
