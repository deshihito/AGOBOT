//! グローバルチャットの /support 移植（2026-11-07）のテスト。
//!
//! - レジストリ登録（support:globalchat、notices ジャンル、AI 代理実行なし）
//! - 登録/解除が GlobalChatCog の保存先（active_channels + save_channels）を
//!   そのまま使うこと
//! - 設定パネルの表示とトグル、荒らし対策モーダルの保存先

// import os (mapped)

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_support_globalchat.py:11:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_support_globalchat.py:12:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_support_globalchat.py:14:0)

// project import `core.support` resolved via crate::

// project import `core.general` resolved via crate::

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (tests/test_support_globalchat.py:22:0)

// project import `core.support.globalchat` resolved via crate::

// UNIMPLEMENTED: project import `core.support.common` has unresolved symbol(s): SUPPORT_ACTIONS_BY_GENRE (tests/test_support_globalchat.py:24:0)

// UNIMPLEMENTED: project import `cogs.support` has unresolved symbol(s): SUPPORT_ACTIONS, SupportCog (tests/test_support_globalchat.py:25:0)

// UNIMPLEMENTED: function `_gc_cog` has unannotated parameter(s): channels (tests/test_support_globalchat.py:28:0)

// UNIMPLEMENTED: function `_guild` has unannotated parameter(s): channel_ids (tests/test_support_globalchat.py:32:0)

// UNIMPLEMENTED: class RegistryTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_support_globalchat.py:45:0)

// UNIMPLEMENTED: class ConnectionTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_support_globalchat.py:64:0)

// UNIMPLEMENTED: class _StoreTestCase: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_support_globalchat.py:86:0)

// UNIMPLEMENTED: class ViewTest: inheritance from _StoreTestCase is not supported in v1 (tests/test_support_globalchat.py:95:0)

// UNIMPLEMENTED: class ModalSaveTest: inheritance from _StoreTestCase is not supported in v1 (tests/test_support_globalchat.py:138:0)

// UNIMPLEMENTED: class DispatchTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_support_globalchat.py:164:0)

pub fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1 as usize];
    if !sys.path.contains(&format!("{}", ROOT)) {
        {
            let _ = 0;
            let _ = format!("{}", ROOT);
        };
    }
    unittest.main();
}
