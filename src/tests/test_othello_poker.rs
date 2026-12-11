//! オセロ・ポーカーの基本ルールテスト。

// import sys (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_othello_poker.py:3:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `types` has runtime use (SimpleNamespace) and is not erased (tests/test_othello_poker.py:5:0)

// UNIMPLEMENTED: import `game_fakes` has no Rust mapping (tests/test_othello_poker.py:10:0)

// UNIMPLEMENTED: project import `cogs.game` has unresolved symbol(s): OthelloGame, OthelloMoveView, labelled_moves, play_move (tests/test_othello_poker.py:11:0)

// UNIMPLEMENTED: project import `core.game.othello.cog` has unresolved symbol(s): BLACK, WHITE, legal_moves, new_board, render_board_image (tests/test_othello_poker.py:12:0)

// UNIMPLEMENTED: project import `core.game.poker.cog` has unresolved symbol(s): evaluate (tests/test_othello_poker.py:13:0)

// UNIMPLEMENTED: import `PIL` has no Rust mapping (tests/test_othello_poker.py:14:0)

// UNIMPLEMENTED: class OthelloTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_othello_poker.py:17:0)

// UNIMPLEMENTED: class OthelloSelectTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_othello_poker.py:43:0)

// UNIMPLEMENTED: class PokerTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_othello_poker.py:126:0)

pub fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1 as usize];
    {
        let _ = 0;
        let _ = format!("{}", ROOT);
    };
    unittest.main();
}
