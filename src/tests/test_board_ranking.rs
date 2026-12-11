//! ボード系3種（オセロ・将棋・チェス）の勝敗記録（A2）のテスト。
//!
//! - 対人戦の勝者は core/game/hub/party_ranking.py のサーバー別ランキングに記録される
//! - CPU戦は対人戦と混ぜないため記録しない
//! - 引き分け（オセロの同数・チェスのステイルメイト相当）はどちらにも付けない

// import sys (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_board_ranking.py:8:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `types` has runtime use (SimpleNamespace) and is not erased (tests/test_board_ranking.py:10:0)

// UNIMPLEMENTED: import `game_fakes` has no Rust mapping (tests/test_board_ranking.py:15:0)

// project import `core.game.hub` resolved via crate::

// project import `core.game.chess.cog` resolved via crate::

// project import `core.game.othello.cog` resolved via crate::

// project import `core.game.shogi.cog` resolved via crate::

pub fn fresh_ranking() -> PartyRanking {
    party_ranking._shared = party_ranking.PartyRanking();
    crate::core::game::hub::party_ranking::shared()
}

// UNIMPLEMENTED: function `user` has unannotated parameter(s): uid (tests/test_board_ranking.py:27:0)

// UNIMPLEMENTED: class RegistrationTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_board_ranking.py:31:0)

// UNIMPLEMENTED: class OthelloRecordTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_board_ranking.py:38:0)

// UNIMPLEMENTED: class ShogiRecordTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_board_ranking.py:68:0)

// UNIMPLEMENTED: class ChessRecordTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_board_ranking.py:88:0)

pub fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1 as usize];
    {
        let _ = 0;
        let _ = format!("{}", ROOT);
    };
    unittest.main();
}
