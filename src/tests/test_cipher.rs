// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_cipher.py:2:0)

pub use crate::core::game::cipher::cipher::MAX_ROUNDS;
pub use crate::core::game::cipher::cipher::WORDS;
// UNIMPLEMENTED: project import `core.game.cipher.cipher` has unresolved symbol(s): ALL_CODES, CipherGame (tests/test_cipher.py:4:0)

pub const KEYWORDS: &[(i64, &[&str])] = &[
    (0, &["あ", "い", "う", "え"]),
    (1, &["か", "き", "く", "け"]),
];

// UNIMPLEMENTED: return type of `make_game` cannot be determined uniquely from its return statements (tests/test_cipher.py:9:0)

// UNIMPLEMENTED: function `wrong_code` has unannotated parameter(s): actual (tests/test_cipher.py:15:0)

// UNIMPLEMENTED: function `play_round` has unannotated parameter(s): game, decode0, decode1, intercept0, intercept1 (tests/test_cipher.py:19:0)

// UNIMPLEMENTED: class CipherGameTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_cipher.py:31:0)

pub fn main() {
    unittest.main();
}
