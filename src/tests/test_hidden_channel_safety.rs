//! 隠しチャンネル（Bot が閲覧できないチャンネル）対策のテスト。
//!
//! 2026-11-16 から、Bot が閲覧できないチャンネルは名前が ``___hidden___``
//! で届き、ID・種類・位置・親以外のフィールドは信頼できなくなる。
//! ここでは core/channel_safety.py の判定と、それを使う各機能が
//! 隠しチャンネルで壊れないことを確認する。

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_hidden_channel_safety.py:10:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_hidden_channel_safety.py:11:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_hidden_channel_safety.py:13:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_hidden_channel_safety.py:19:0)

// UNIMPLEMENTED: import core.channel_safety (/home/hatch/workspace/BOT-xlate-src/tests/test_hidden_channel_safety.py:21:0)

// UNIMPLEMENTED: import core.support.server_setup (/home/hatch/workspace/BOT-xlate-src/tests/test_hidden_channel_safety.py:27:0)

// UNIMPLEMENTED: import core.support.muted.cog (/home/hatch/workspace/BOT-xlate-src/tests/test_hidden_channel_safety.py:28:0)

// UNIMPLEMENTED: import core.support.server_assist (/home/hatch/workspace/BOT-xlate-src/tests/test_hidden_channel_safety.py:29:0)

// UNIMPLEMENTED: import core.support.server_assist.features (/home/hatch/workspace/BOT-xlate-src/tests/test_hidden_channel_safety.py:30:0)

// UNIMPLEMENTED: import core.support.auth.cog (/home/hatch/workspace/BOT-xlate-src/tests/test_hidden_channel_safety.py:31:0)

// UNIMPLEMENTED: import tests.fake_kv_supabase (/home/hatch/workspace/BOT-xlate-src/tests/test_hidden_channel_safety.py:32:0)

// UNIMPLEMENTED: class FakeChannel: field `id` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_hidden_channel_safety.py:42:0)

// UNIMPLEMENTED: class HelperTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_hidden_channel_safety.py:62:0)

// UNIMPLEMENTED: class WelcomePickerTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_hidden_channel_safety.py:79:0)

// UNIMPLEMENTED: class UsableTextChannelsTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_hidden_channel_safety.py:115:0)

// UNIMPLEMENTED: class ServerLogDisplayTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_hidden_channel_safety.py:125:0)

// UNIMPLEMENTED: class SyncCategoryPermsTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_hidden_channel_safety.py:153:0)

// UNIMPLEMENTED: class MutedHideToggleTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_hidden_channel_safety.py:184:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    let mut ALL_PERMS = types::SimpleNamespace();
    unittest::main();
}
