//! 導入履歴（guild_history）と直近導入数の集計のテスト。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_history.py:2:0)

// UNIMPLEMENTED: import datetime (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_history.py:4:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_history.py:7:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_history.py:8:0)

// UNIMPLEMENTED: import core.support.guild_registry (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_history.py:14:0)

// UNIMPLEMENTED: class FakeKV: field `rows` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_history.py:17:0)

// UNIMPLEMENTED: function fake_guild: parameter `guild_id` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_history.py:33:0)

// UNIMPLEMENTED: class GuildHistoryTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_history.py:37:0)

// UNIMPLEMENTED: class CountRecentJoinsTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_history.py:71:0)

fn main() {
    let mut ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)));
    if !sys.path.contains(&ROOT) {
        sys.path.insert(0, ROOT);
    }
    unittest::main();
}
