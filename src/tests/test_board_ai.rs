// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_board_ai.py:1:0)

// UNIMPLEMENTED: import `copy` has no Rust mapping (tests/test_board_ai.py:2:0)

// UNIMPLEMENTED: import `types` has runtime use (SimpleNamespace) and is not erased (tests/test_board_ai.py:3:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_board_ai.py:4:0)

// UNIMPLEMENTED: project import `core.game.othello.cog` has unresolved symbol(s): BLACK, WHITE, choose_ai_move, legal_moves, new_board (tests/test_board_ai.py:6:0)

// UNIMPLEMENTED: project import `cogs.game` has unresolved symbol(s): Shogi, ShogiMoveView, ShogiRenderer, ShogiSession, _shogi_candidates, make_labels (tests/test_board_ai.py:7:0)

pub use crate::core::game::shogi::cog::PAGE_NEXT_VALUE;
pub use crate::core::game::shogi::cog::PAGE_PREV_VALUE;
// UNIMPLEMENTED: project import `core.game.shogi.cog` has unresolved symbol(s): choose_ai_move, paginate_labels (tests/test_board_ai.py:8:0)

pub use crate::core::game::shogi::shogi_engine::Piece;
pub use crate::core::game::shogi::shogi_engine::ShogiGame;
// UNIMPLEMENTED: project import `core.game.shogi.shogi_engine` has unresolved symbol(s): Color, PieceType (tests/test_board_ai.py:9:0)

// UNIMPLEMENTED: class BoardAiTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_board_ai.py:12:0)

// UNIMPLEMENTED: class ShogiMoveFlowTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_board_ai.py:115:0)

// UNIMPLEMENTED: class ShogiPaginationTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_board_ai.py:229:0)

// UNIMPLEMENTED: class ShogiPageTurnTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_board_ai.py:272:0)

pub fn main() {
    unittest.main();
}
