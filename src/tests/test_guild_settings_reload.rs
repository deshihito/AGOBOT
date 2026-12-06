//! GuildSettings の再読込（Web ダッシュボードからの書き換えを取り込む）のテスト。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_settings_reload.py:2:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_settings_reload.py:6:0)

// UNIMPLEMENTED: import core.support.guild_settings (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_settings_reload.py:12:0)

// UNIMPLEMENTED: class FakeKV: field `remote` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_settings_reload.py:15:0)

// UNIMPLEMENTED: class ReloadTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_settings_reload.py:39:0)

fn main() {
    let mut ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)));
    if !sys.path.contains(&ROOT) {
        sys.path.insert(0, ROOT);
    }
    unittest::main();
}
