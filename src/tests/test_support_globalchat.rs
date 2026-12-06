//! グローバルチャットの /support 移植（2026-11-07）のテスト。
//!
//! - レジストリ登録（support:globalchat、notices ジャンル、AI 代理実行なし）
//! - 登録/解除が GlobalChatCog の保存先（active_channels + save_channels）を
//!   そのまま使うこと
//! - 設定パネルの表示とトグル、荒らし対策モーダルの保存先

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_support_globalchat.py:10:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_support_globalchat.py:11:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_support_globalchat.py:12:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_support_globalchat.py:14:0)

// UNIMPLEMENTED: import core.support (/home/hatch/workspace/BOT-xlate-src/tests/test_support_globalchat.py:20:0)

// UNIMPLEMENTED: import core.general (/home/hatch/workspace/BOT-xlate-src/tests/test_support_globalchat.py:21:0)

// UNIMPLEMENTED: import core.support.storage (/home/hatch/workspace/BOT-xlate-src/tests/test_support_globalchat.py:22:0)

// UNIMPLEMENTED: import core.support.globalchat (/home/hatch/workspace/BOT-xlate-src/tests/test_support_globalchat.py:23:0)

// UNIMPLEMENTED: import core.support.common (/home/hatch/workspace/BOT-xlate-src/tests/test_support_globalchat.py:24:0)

// UNIMPLEMENTED: import cogs.support (/home/hatch/workspace/BOT-xlate-src/tests/test_support_globalchat.py:25:0)

// UNIMPLEMENTED: function _gc_cog: parameter `channels` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_support_globalchat.py:28:0)

// UNIMPLEMENTED: function _guild: parameter `channel_ids` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_support_globalchat.py:32:0)

// UNIMPLEMENTED: class RegistryTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_support_globalchat.py:45:0)

// UNIMPLEMENTED: class ConnectionTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_support_globalchat.py:64:0)

// UNIMPLEMENTED: class _StoreTestCase: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_support_globalchat.py:86:0)

// UNIMPLEMENTED: class ViewTest: inheritance from _StoreTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_support_globalchat.py:95:0)

// UNIMPLEMENTED: class ModalSaveTest: inheritance from _StoreTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_support_globalchat.py:138:0)

// UNIMPLEMENTED: class DispatchTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_support_globalchat.py:164:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    unittest::main();
}
