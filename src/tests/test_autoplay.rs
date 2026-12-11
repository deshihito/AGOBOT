//! 放置したプレイヤーの代打ち（core/game/hub/autoplay.py）と、人狼・UNO への組み込みのテスト。d1 への通信はすべて差し替える。

// import asyncio (mapped)

// import os (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_autoplay.py:6:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_autoplay.py:7:0)

// project import `core.support` resolved via crate::

// project import `core.game.hub` resolved via crate::

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (tests/test_autoplay.py:11:0)

// UNIMPLEMENTED: import `game_fakes` has no Rust mapping (tests/test_autoplay.py:12:0)

// project import `core.game.jinrou.entry` resolved via crate::

// project import `core.game.uno.cog` resolved via crate::

pub const LEGAL: &[&str] = &["グー", "チョキ", "パー"];

// UNIMPLEMENTED: function `use_temp_settings` has unannotated parameter(s): test (tests/test_autoplay.py:19:0)

// UNIMPLEMENTED: class ChooseActionTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_autoplay.py:27:0)

// UNIMPLEMENTED: class TakeIdleTurnTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_autoplay.py:84:0)

// UNIMPLEMENTED: class UnoAutoplayTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_autoplay.py:108:0)

// UNIMPLEMENTED: class JinrouAutoplayTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_autoplay.py:151:0)

pub fn main() {
    unittest.main();
}
