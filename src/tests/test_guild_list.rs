//! !guild（導入サーバー一覧）のテスト。

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_list.py:4:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_list.py:5:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_list.py:12:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_list.py:13:0)

// UNIMPLEMENTED: import cogs.support (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_list.py:15:0)

// UNIMPLEMENTED: function g: parameter `i` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_list.py:18:0)

// UNIMPLEMENTED: class GuildListTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_list.py:22:0)

// UNIMPLEMENTED: class GuildCommandTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_list.py:36:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    unittest::main();
}
