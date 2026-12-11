//! ビンゴ（core/game/bingo/bingo.py）のテスト。

// import random (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_bingo.py:4:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_bingo.py:5:0)

pub use crate::core::game::bingo::bingo::format_card;
pub use crate::core::game::bingo::bingo::COLUMN_RANGES;
// UNIMPLEMENTED: project import `core.game.bingo.bingo` has unresolved symbol(s): BingoCard, BingoSession (tests/test_bingo.py:7:0)

// UNIMPLEMENTED: class CardTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_bingo.py:10:0)

// UNIMPLEMENTED: class SessionTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_bingo.py:63:0)

// UNIMPLEMENTED: class FakeMessage: field `content` has no usable type annotation (from the __init__ parameter) (tests/test_bingo.py:88:0)

// UNIMPLEMENTED: class FakeChannel: field `sent` has no usable type annotation (from the __init__ parameter) (tests/test_bingo.py:101:0)

// UNIMPLEMENTED: class DrawCycleTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_bingo.py:112:0)

pub fn main() {
    unittest.main();
}
