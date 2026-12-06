//! 数字当て（/game）の残高チェックと /clear の権限・件数制限のテスト。Discord・Supabase には接続しない。
//!
//! 偽の Discord と偽の Supabase は tests/test_all_commands.py のものを使う。

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_guess_clear.py:6:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_guess_clear.py:8:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_guess_clear.py:10:0)

// UNIMPLEMENTED: import tests.test_all_commands (/home/hatch/workspace/BOT-xlate-src/tests/test_guess_clear.py:16:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_guess_clear.py:18:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/tests/test_guess_clear.py:19:0)

// UNIMPLEMENTED: import config (/home/hatch/workspace/BOT-xlate-src/tests/test_guess_clear.py:21:0)

// UNIMPLEMENTED: import core.game.guess.cog (/home/hatch/workspace/BOT-xlate-src/tests/test_guess_clear.py:22:0)

// UNIMPLEMENTED: import cogs.support (/home/hatch/workspace/BOT-xlate-src/tests/test_guess_clear.py:23:0)

// UNIMPLEMENTED: function run: parameter `coro` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_guess_clear.py:26:0)

// UNIMPLEMENTED: function sent_text: parameter `entry` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_guess_clear.py:30:0)

// UNIMPLEMENTED: function make_interaction: parameter `bot` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_guess_clear.py:42:0)

// UNIMPLEMENTED: class GuessTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_guess_clear.py:60:0)

// UNIMPLEMENTED: class ClearTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_guess_clear.py:163:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    unittest::main();
}
