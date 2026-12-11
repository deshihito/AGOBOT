//! /setup ウィザード・サーバー参加時のあいさつ・認証の改善のテスト。Supabase は偽物、ファイルは一時フォルダにだけ書く。

// import os (mapped)

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_server_setup.py:6:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_server_setup.py:7:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_server_setup.py:9:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_server_setup.py:15:0)

// project import `core.support` resolved via crate::

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (tests/test_server_setup.py:18:0)

// UNIMPLEMENTED: project import `tests.fake_kv_supabase` has unresolved symbol(s): FakeKVSupabase (tests/test_server_setup.py:19:0)

// project import `core.support.auth` resolved via crate::

// project import `core.support.server_setup` resolved via crate::

// UNIMPLEMENTED: class FakeRole: field `mention` has no usable type annotation (from the __init__ parameter) (tests/test_server_setup.py:28:0)

// UNIMPLEMENTED: class FakeChannel: field `mention` has no usable type annotation (from the __init__ parameter) (tests/test_server_setup.py:40:0)

// UNIMPLEMENTED: class FakeWebhook: field `user` has no usable type annotation (from the __init__ parameter) (tests/test_server_setup.py:60:0)

// UNIMPLEMENTED: class FakeGuild: field `id` has no usable type annotation (from the __init__ parameter) (tests/test_server_setup.py:67:0)

// UNIMPLEMENTED: class FakeResponse: field `edit_message` has no usable type annotation (from the __init__ parameter) (tests/test_server_setup.py:91:0)

// UNIMPLEMENTED: function `fake_interaction` has unannotated parameter(s): guild, user_id, roles (tests/test_server_setup.py:99:0)

// UNIMPLEMENTED: class Base: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_server_setup.py:108:0)

// UNIMPLEMENTED: class SettingsStorageTest: inheritance from Base is not supported in v1 (tests/test_server_setup.py:133:0)

// UNIMPLEMENTED: class WelcomeTest: inheritance from Base is not supported in v1 (tests/test_server_setup.py:148:0)

// UNIMPLEMENTED: class AuthTest: inheritance from Base is not supported in v1 (tests/test_server_setup.py:246:0)

pub fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1 as usize];
    if !sys.path.contains(&format!("{}", ROOT)) {
        {
            let _ = 0;
            let _ = format!("{}", ROOT);
        };
    }
    let mut ALL = discord.Permissions.all();
    let mut NONE = discord.Permissions.none();
    let mut BASIC = discord.Permissions();
    unittest.main();
}
