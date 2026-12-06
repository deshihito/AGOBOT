//! /setup ウィザード・サーバー参加時のあいさつ・認証の改善のテスト。Supabase は偽物、ファイルは一時フォルダにだけ書く。

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_server_setup.py:5:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_server_setup.py:6:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_server_setup.py:7:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_server_setup.py:9:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_server_setup.py:15:0)

// UNIMPLEMENTED: import core.support (/home/hatch/workspace/BOT-xlate-src/tests/test_server_setup.py:17:0)

// UNIMPLEMENTED: import core.support.storage (/home/hatch/workspace/BOT-xlate-src/tests/test_server_setup.py:18:0)

// UNIMPLEMENTED: import tests.fake_kv_supabase (/home/hatch/workspace/BOT-xlate-src/tests/test_server_setup.py:19:0)

// UNIMPLEMENTED: import core.support.auth (/home/hatch/workspace/BOT-xlate-src/tests/test_server_setup.py:20:0)

// UNIMPLEMENTED: import core.support.server_setup (/home/hatch/workspace/BOT-xlate-src/tests/test_server_setup.py:21:0)

// UNIMPLEMENTED: class FakeRole: field `mention` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_server_setup.py:28:0)

// UNIMPLEMENTED: class FakeChannel: field `mention` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_server_setup.py:40:0)

// UNIMPLEMENTED: class FakeWebhook: field `user` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_server_setup.py:60:0)

// UNIMPLEMENTED: class FakeGuild: field `id` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_server_setup.py:67:0)

// UNIMPLEMENTED: class FakeResponse: field `edit_message` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_server_setup.py:91:0)

// UNIMPLEMENTED: function fake_interaction: parameter `guild` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_server_setup.py:99:0)

// UNIMPLEMENTED: class Base: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_server_setup.py:108:0)

// UNIMPLEMENTED: class SettingsStorageTest: inheritance from Base is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_server_setup.py:133:0)

// UNIMPLEMENTED: class WelcomeTest: inheritance from Base is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_server_setup.py:148:0)

// UNIMPLEMENTED: class AuthTest: inheritance from Base is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_server_setup.py:246:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    let mut ALL = discord.Permissions.all();
    let mut NONE = discord.Permissions.none();
    let mut BASIC = discord::Permissions();
    unittest::main();
}
