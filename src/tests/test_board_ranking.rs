//! ボード系3種（オセロ・将棋・チェス）の勝敗記録（A2）のテスト。
//!
//! - 対人戦の勝者は core/game/hub/party_ranking.py のサーバー別ランキングに記録される
//! - CPU戦は対人戦と混ぜないため記録しない
//! - 引き分け（オセロの同数・チェスのステイルメイト相当）はどちらにも付けない

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_board_ranking.py:8:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_board_ranking.py:10:0)

// UNIMPLEMENTED: import game_fakes (/home/hatch/workspace/BOT-xlate-src/tests/test_board_ranking.py:15:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/tests/test_board_ranking.py:16:0)

// UNIMPLEMENTED: import core.game.chess.cog (/home/hatch/workspace/BOT-xlate-src/tests/test_board_ranking.py:17:0)

// UNIMPLEMENTED: import core.game.othello.cog (/home/hatch/workspace/BOT-xlate-src/tests/test_board_ranking.py:18:0)

// UNIMPLEMENTED: import core.game.shogi.cog (/home/hatch/workspace/BOT-xlate-src/tests/test_board_ranking.py:19:0)

// UNIMPLEMENTED: function fresh_ranking: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/tests/test_board_ranking.py:22:0)

// UNIMPLEMENTED: function user: parameter `uid` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_board_ranking.py:27:0)

// UNIMPLEMENTED: class RegistrationTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_board_ranking.py:31:0)

// UNIMPLEMENTED: class OthelloRecordTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_board_ranking.py:38:0)

// UNIMPLEMENTED: class ShogiRecordTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_board_ranking.py:68:0)

// UNIMPLEMENTED: class ChessRecordTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_board_ranking.py:88:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    sys.path.insert(0, (ROOT.to_string()));
    unittest::main();
}
