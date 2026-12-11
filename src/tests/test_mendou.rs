// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_mendou.py:2:0)

// import collections (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_mendou.py:4:0)

pub use crate::core::game::mendou::mendou::COPIES;
pub use crate::core::game::mendou::mendou::DEAL_PER_PLAYER;
pub use crate::core::game::mendou::mendou::KINDS;
// UNIMPLEMENTED: project import `core.game.mendou.mendou` has unresolved symbol(s): MendouGame (tests/test_mendou.py:6:0)

pub fn __data_DECK_SIZE() -> &'static i64 {
    static DATA: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    DATA.get_or_init(|| ((KINDS).len() as i64) * COPIES)
}

// UNIMPLEMENTED: class MendouGameTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_mendou.py:11:0)

// UNIMPLEMENTED: class MendouPanelTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_mendou.py:128:0)

pub fn main() {
    unittest.main();
}
