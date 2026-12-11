//! 隠しチャンネル（Bot が閲覧できないチャンネル）対策のテスト。
//!
//! 2026-11-16 から、Bot が閲覧できないチャンネルは名前が ``___hidden___``
//! で届き、ID・種類・位置・親以外のフィールドは信頼できなくなる。
//! ここでは core/channel_safety.py の判定と、それを使う各機能が
//! 隠しチャンネルで壊れないことを確認する。

// import sys (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_hidden_channel_safety.py:10:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_hidden_channel_safety.py:11:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_hidden_channel_safety.py:13:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_hidden_channel_safety.py:19:0)

pub use crate::core::channel_safety::HIDDEN_CHANNEL_LABEL;
pub use crate::core::channel_safety::HIDDEN_CHANNEL_NAME;
// UNIMPLEMENTED: project import `core.channel_safety` has unresolved symbol(s): channel_display_name, is_hidden_channel (tests/test_hidden_channel_safety.py:21:0)

// project import `core.support.server_setup` resolved via crate::

// UNIMPLEMENTED: project import `core.support.muted.cog` has unresolved symbol(s): Muted (tests/test_hidden_channel_safety.py:28:0)

// UNIMPLEMENTED: project import `core.support.server_assist` has unresolved symbol(s): usable_text_channels (tests/test_hidden_channel_safety.py:29:0)

// project import `core.support.server_assist.features` resolved via crate::

// UNIMPLEMENTED: project import `core.support.auth.cog` has unresolved symbol(s): sync_category_perms (tests/test_hidden_channel_safety.py:31:0)

// UNIMPLEMENTED: project import `tests.fake_kv_supabase` has unresolved symbol(s): FakeKVSupabase (tests/test_hidden_channel_safety.py:32:0)

// UNIMPLEMENTED: class FakeChannel: field `id` has no usable type annotation (from the __init__ parameter) (tests/test_hidden_channel_safety.py:42:0)

// UNIMPLEMENTED: class HelperTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_hidden_channel_safety.py:62:0)

// UNIMPLEMENTED: class WelcomePickerTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_hidden_channel_safety.py:79:0)

// UNIMPLEMENTED: class UsableTextChannelsTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_hidden_channel_safety.py:115:0)

// UNIMPLEMENTED: class ServerLogDisplayTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_hidden_channel_safety.py:125:0)

// UNIMPLEMENTED: class SyncCategoryPermsTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_hidden_channel_safety.py:153:0)

// UNIMPLEMENTED: class MutedHideToggleTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_hidden_channel_safety.py:184:0)

pub fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1 as usize];
    if !sys.path.contains(&format!("{}", ROOT)) {
        {
            let _ = 0;
            let _ = format!("{}", ROOT);
        };
    }
    let mut ALL_PERMS = todo!("UNIMPLEMENTED: `types.SimpleNamespace()` has no Rust equivalent");
    unittest.main();
}
