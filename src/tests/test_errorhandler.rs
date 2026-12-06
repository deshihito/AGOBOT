//! エラーハンドラ（core/support/errorhandler/cog.py）のテスト（Discord には接続しない）。

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/tests/test_errorhandler.py:3:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_errorhandler.py:6:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_errorhandler.py:7:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_errorhandler.py:9:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_errorhandler.py:15:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_errorhandler.py:16:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/tests/test_errorhandler.py:17:0)

// UNIMPLEMENTED: import core.support.errorhandler (/home/hatch/workspace/BOT-xlate-src/tests/test_errorhandler.py:19:0)

// UNIMPLEMENTED: function make_bot: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/tests/test_errorhandler.py:22:0)

// UNIMPLEMENTED: class Sample: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_errorhandler.py:27:0)

// UNIMPLEMENTED: class OwnHandlerCog: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_errorhandler.py:41:0)

// UNIMPLEMENTED: function fake_param: parameter `name` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_errorhandler.py:53:0)

// UNIMPLEMENTED: class ClassifyTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_errorhandler.py:57:0)

// UNIMPLEMENTED: class PrefixHandlerTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_errorhandler.py:120:0)

// UNIMPLEMENTED: class AppHandlerTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_errorhandler.py:182:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    unittest::main();
}
