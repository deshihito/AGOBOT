//! GuildSettings.update が古い写しで Web ダッシュボードの保存を巻き戻さないことのテスト。
//!
//! X-01（lost update）: Bot 側のメモリ上の写しは最大で再読込間隔（60秒）ぶん古い。
//! その写しを丸ごと書き戻すと、その間に Web が保存した変更が静かに消える。
//! update は保存直前に最新を読み直し、変更分だけを重ねるので消えないことを確認する。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_settings_lost_update.py:7:0)

// UNIMPLEMENTED: import copy (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_settings_lost_update.py:9:0)

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_settings_lost_update.py:12:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_settings_lost_update.py:13:0)

// UNIMPLEMENTED: import core.support.guild_settings (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_settings_lost_update.py:19:0)

// UNIMPLEMENTED: import core.support.storage (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_settings_lost_update.py:20:0)

// UNIMPLEMENTED: import tests.fake_kv_supabase (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_settings_lost_update.py:21:0)

// UNIMPLEMENTED: class FakeKV: field `remote` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_settings_lost_update.py:24:0)

// UNIMPLEMENTED: class LostUpdateTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_settings_lost_update.py:49:0)

// UNIMPLEMENTED: class LoadOneTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_guild_settings_lost_update.py:111:0)

fn main() {
    let mut ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)));
    if !sys.path.contains(&ROOT) {
        sys.path.insert(0, ROOT);
    }
    unittest::main();
}
