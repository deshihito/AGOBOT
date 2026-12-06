//! ポーカー作り直し（A3）のテスト。
//!
//! - ベットラウンドの状態機械（コール一致・レイズの再オープン・オールイン）
//! - ポット分配（サイドポット・分割・端数・レーキ）と保存則
//! - チップ預かり台帳の読み書き
//! - バイイン／精算／未精算返金（偽 wallet 経由、コインが増殖しないこと）

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/tests/test_poker_table.py:8:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_poker_table.py:10:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_poker_table.py:12:0)

// UNIMPLEMENTED: import game_fakes (/home/hatch/workspace/BOT-xlate-src/tests/test_poker_table.py:17:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/tests/test_poker_table.py:18:0)

// UNIMPLEMENTED: import core.game.poker.cog (/home/hatch/workspace/BOT-xlate-src/tests/test_poker_table.py:19:0)

// UNIMPLEMENTED: import cogs.game (/home/hatch/workspace/BOT-xlate-src/tests/test_poker_table.py:20:0)

// UNIMPLEMENTED: import cogs.general (/home/hatch/workspace/BOT-xlate-src/tests/test_poker_table.py:21:0)

// UNIMPLEMENTED: function user: parameter `uid` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_poker_table.py:24:0)

// UNIMPLEMENTED: class BettingRoundTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_poker_table.py:28:0)

// UNIMPLEMENTED: class DistributePotTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_poker_table.py:81:0)

// UNIMPLEMENTED: class FakeWallet: field `balances` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_poker_table.py:141:0)

// UNIMPLEMENTED: class PokerMoneyTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_poker_table.py:163:0)

// UNIMPLEMENTED: class CustodyStoreTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_poker_table.py:241:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    sys.path.insert(0, (ROOT.to_string()));
    unittest::main();
}
