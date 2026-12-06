//! じゃんけんの賭け金預かり台帳（data/janken_escrow.json）のテスト。
//!
//! ポーカーのチップ台帳と同じ考え方: 徴収のたびに台帳へ同期記録し、
//! 精算前にプロセスが再起動したら起動時返金 (_refund_orphaned) で全額戻る。
//! 再起動は「新しい cog インスタンス + ディスクから読み直した台帳」で模擬する。

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_janken_escrow.py:8:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_janken_escrow.py:9:0)

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_janken_escrow.py:11:0)

// UNIMPLEMENTED: import game_fakes (/home/hatch/workspace/BOT-xlate-src/tests/test_janken_escrow.py:13:0)

// UNIMPLEMENTED: import core.game.janken.cog (/home/hatch/workspace/BOT-xlate-src/tests/test_janken_escrow.py:14:0)

// UNIMPLEMENTED: import cogs.general (/home/hatch/workspace/BOT-xlate-src/tests/test_janken_escrow.py:15:0)

// UNIMPLEMENTED: class FakeWallet: field `balances` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_janken_escrow.py:18:0)

// UNIMPLEMENTED: class JankenEscrowTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_janken_escrow.py:42:0)

fn main() {
    unittest::main();
}
