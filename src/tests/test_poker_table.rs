//! ポーカー作り直し（A3）のテスト。
//!
//! - ベットラウンドの状態機械（コール一致・レイズの再オープン・オールイン）
//! - ポット分配（サイドポット・分割・端数・レーキ）と保存則
//! - チップ預かり台帳の読み書き
//! - バイイン／精算／未精算返金（偽 wallet 経由、コインが増殖しないこと）

// import random (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_poker_table.py:10:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `types` has runtime use (SimpleNamespace) and is not erased (tests/test_poker_table.py:12:0)

// UNIMPLEMENTED: import `game_fakes` has no Rust mapping (tests/test_poker_table.py:17:0)

// project import `core.game.hub` resolved via crate::

// project import `core.game.poker.cog` resolved via crate::

// UNIMPLEMENTED: project import `cogs.game` has unresolved symbol(s): BettingRound, PokerTable, distribute_pot, settle_hand (tests/test_poker_table.py:20:0)

// UNIMPLEMENTED: project import `cogs.general` has unresolved symbol(s): INSUFFICIENT, NEW_USER_BALANCE (tests/test_poker_table.py:21:0)

// UNIMPLEMENTED: function `user` has unannotated parameter(s): uid (tests/test_poker_table.py:24:0)

// UNIMPLEMENTED: class BettingRoundTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_poker_table.py:28:0)

// UNIMPLEMENTED: class DistributePotTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_poker_table.py:81:0)

// UNIMPLEMENTED: class FakeWallet: field `balances` has no usable type annotation (from the __init__ parameter) (tests/test_poker_table.py:141:0)

// UNIMPLEMENTED: class PokerMoneyTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_poker_table.py:163:0)

// UNIMPLEMENTED: class CustodyStoreTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_poker_table.py:241:0)

pub fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1 as usize];
    {
        let _ = 0;
        let _ = format!("{}", ROOT);
    };
    unittest.main();
}
