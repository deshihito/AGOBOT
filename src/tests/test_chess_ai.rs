// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_chess_ai.py:1:0)

// UNIMPLEMENTED: import `types` has runtime use (SimpleNamespace) and is not erased (tests/test_chess_ai.py:2:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_chess_ai.py:3:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_chess_ai.py:5:0)

// UNIMPLEMENTED: import `PIL` has no Rust mapping (tests/test_chess_ai.py:6:0)

// project import `core.game.chess.cog` resolved via crate::

// UNIMPLEMENTED: project import `cogs.game` has unresolved symbol(s): ASSET, START_BOARD, Chess, ChessGame, ChessMoveSelect, apply_move, build_sprites, in_check, move_label, next_ep_square, render_board, updated_castling (tests/test_chess_ai.py:9:0)

pub use crate::core::game::chess::cog::PAGE_NEXT_VALUE;
pub use crate::core::game::chess::cog::PAGE_PREV_VALUE;
// UNIMPLEMENTED: project import `core.game.chess.cog` has unresolved symbol(s): choose_ai_move, legal_moves, paginate_labels (tests/test_chess_ai.py:10:0)

// UNIMPLEMENTED: project import `cogs.game` has unresolved symbol(s): ChessDifficultySelect, ChessModeSelect, GameDetailView (tests/test_chess_ai.py:11:0)

// UNIMPLEMENTED: return type of `empty_board` cannot be determined uniquely from its return statements (tests/test_chess_ai.py:14:0)

// UNIMPLEMENTED: class ChessAiTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_chess_ai.py:18:0)

// UNIMPLEMENTED: class ChessBoardSetupTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_chess_ai.py:46:0)

// UNIMPLEMENTED: class ChessCastlingTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_chess_ai.py:79:0)

// UNIMPLEMENTED: class ChessEnPassantTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_chess_ai.py:123:0)

// UNIMPLEMENTED: class ChessEndgameTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_chess_ai.py:146:0)

// UNIMPLEMENTED: return type of `queen_board` cannot be determined uniquely from its return statements (tests/test_chess_ai.py:169:0)

// UNIMPLEMENTED: function `queen_destinations` has unannotated parameter(s): board (tests/test_chess_ai.py:177:0)

// UNIMPLEMENTED: class ChessPaginationTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_chess_ai.py:181:0)

// UNIMPLEMENTED: class ChessPageTurnTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_chess_ai.py:220:0)

pub fn main() {
    unittest.main();
}
