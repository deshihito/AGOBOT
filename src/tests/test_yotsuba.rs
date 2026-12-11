// import random (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_yotsuba.py:3:0)

pub use crate::core::game::yotsuba::yotsuba::WORDS;
// UNIMPLEMENTED: project import `core.game.yotsuba.yotsuba` has unresolved symbol(s): YotsubaGame, placed_words (tests/test_yotsuba.py:5:0)

pub const BOARDS: &[(i64, (&str, &str, &str, &str))] = &[
    (1, ("あ", "い", "う", "え")),
    (2, ("か", "き", "く", "け")),
    (3, ("さ", "し", "す", "せ")),
];

pub const DUMMY: (&str, &str, &str, &str) = ("た", "ち", "つ", "て");

// UNIMPLEMENTED: return type of `make_game` cannot be determined uniquely from its return statements (tests/test_yotsuba.py:11:0)

// UNIMPLEMENTED: class YotsubaGameTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_yotsuba.py:15:0)

pub fn main() {
    unittest.main();
}
