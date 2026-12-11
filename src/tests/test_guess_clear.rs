//! 数字当て（/game）の残高チェックと /clear の権限・件数制限のテスト。Discord・Supabase には接続しない。
//!
//! 偽の Discord と偽の Supabase は tests/test_all_commands.py のものを使う。

// import asyncio (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_guess_clear.py:8:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_guess_clear.py:10:0)

pub use crate::tests::test_all_commands::FakeDBAPI;
pub use crate::tests::test_all_commands::USER_ID;
// UNIMPLEMENTED: project import `tests.test_all_commands` has unresolved symbol(s): fake_interaction (tests/test_guess_clear.py:16:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_guess_clear.py:18:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (tests/test_guess_clear.py:19:0)

// project import `config` resolved via crate::

// project import `core.game.guess.cog` resolved via crate::

// UNIMPLEMENTED: project import `cogs.support` has unresolved symbol(s): MAX_CLEAR, ClearCog (tests/test_guess_clear.py:23:0)

// UNIMPLEMENTED: function `run` has unannotated parameter(s): coro (tests/test_guess_clear.py:26:0)

// UNIMPLEMENTED: function `sent_text` has unannotated parameter(s): entry (tests/test_guess_clear.py:30:0)

// UNIMPLEMENTED: function `make_interaction` has unannotated parameter(s): bot (tests/test_guess_clear.py:42:0)

// UNIMPLEMENTED: class GuessTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_guess_clear.py:60:0)

// UNIMPLEMENTED: class ClearTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_guess_clear.py:163:0)

pub fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1 as usize];
    if !sys.path.contains(&format!("{}", ROOT)) {
        {
            let _ = 0;
            let _ = format!("{}", ROOT);
        };
    }
    unittest.main();
}
