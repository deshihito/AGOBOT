//! にょっきゲームのテスト。
//!
//! ロジック（core/game/nyokki/nyokki.py）は時刻を注入して決定的に検証し、
//! cog は tests/game_fakes.py の偽部品と仮想時計で通信なしに検証する。

// import asyncio (mapped)

// import random (mapped)

// import types (SimpleNamespace mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_nyokki.py:10:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_nyokki.py:12:0)

// UNIMPLEMENTED: import `game_fakes` has no Rust mapping (tests/test_nyokki.py:14:0)

pub use crate::core::game::nyokki::nyokki::GRACE_SECONDS;
pub use crate::core::game::nyokki::nyokki::MAX_ROUNDS;
pub use crate::core::game::nyokki::nyokki::WINDOW_SECONDS;
// UNIMPLEMENTED: project import `core.game.nyokki.nyokki` has unresolved symbol(s): NyokkiSession, parse_declaration (tests/test_nyokki.py:16:0)

// project import `core.game.nyokki` resolved via crate::

// UNIMPLEMENTED: project import `core.game.nyokki.cog` has unresolved symbol(s): Nyokki, _Match (tests/test_nyokki.py:24:0)

// UNIMPLEMENTED: function `types_of` has unannotated parameter(s): events (tests/test_nyokki.py:27:0)

// UNIMPLEMENTED: function `make_session` has unannotated parameter(s): players, cpus, seed, start (tests/test_nyokki.py:31:0)

// UNIMPLEMENTED: class ParseDeclarationTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_nyokki.py:40:0)

// UNIMPLEMENTED: class SessionResolutionTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_nyokki.py:77:0)

// UNIMPLEMENTED: class MatchOutcomeTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_nyokki.py:173:0)

// UNIMPLEMENTED: class CpuTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_nyokki.py:249:0)

// UNIMPLEMENTED: class ReactableMessage: inheritance from FakeChatMessage is not supported in v1 (tests/test_nyokki.py:285:0)

pub struct VirtualClock {
    pub t: f64,
}
impl VirtualClock {
    pub fn new() -> Self {
        Self { t: 0.0 }
    }
    pub fn now(&self) -> f64 {
        self.t
    }
    // UNIMPLEMENTED: function `sleep` has unannotated parameter(s): delay (tests/test_nyokki.py:301:4)
}

// UNIMPLEMENTED: class CogMessageTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_nyokki.py:306:0)

// UNIMPLEMENTED: class CogMatchFlowTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_nyokki.py:369:0)

pub fn main() {
    unittest.main();
}
