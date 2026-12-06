//! WORLD BOX連携の /support 追加（worldbox_link）のテスト。
//!
//! - レジストリ登録（support:worldbox_link、notices ジャンル、AI 代理実行なし）
//! - 連携レコードの構築/解釈が Web（parseUnionChatSettings /
//!   storeUnionChatSettings）と Bot ワーカー（worldbox_discord）の
//!   両方の解釈と一致すること（同一レコードの読み書きの担保）
//! - 状態表示フィールドの組み立てと、パネルの保存が同じレコードへ書くこと

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_support_worldbox_link.py:11:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_support_worldbox_link.py:12:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_support_worldbox_link.py:14:0)

// UNIMPLEMENTED: import core.general (/home/hatch/workspace/BOT-xlate-src/tests/test_support_worldbox_link.py:20:0)

// UNIMPLEMENTED: import core.general.circulation (/home/hatch/workspace/BOT-xlate-src/tests/test_support_worldbox_link.py:21:0)

// UNIMPLEMENTED: import core.support.common (/home/hatch/workspace/BOT-xlate-src/tests/test_support_worldbox_link.py:22:0)

// UNIMPLEMENTED: import core.support.worldbox (/home/hatch/workspace/BOT-xlate-src/tests/test_support_worldbox_link.py:23:0)

// UNIMPLEMENTED: import core.support.worldbox (/home/hatch/workspace/BOT-xlate-src/tests/test_support_worldbox_link.py:24:0)

// UNIMPLEMENTED: import cogs.support (/home/hatch/workspace/BOT-xlate-src/tests/test_support_worldbox_link.py:25:0)

const GID: &str = "111111111111111111";

const CID: &str = "222222222222222222";

const NOW_MS: i64 = 1763000000000;

// UNIMPLEMENTED: class RegistryTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_support_worldbox_link.py:32:0)

// UNIMPLEMENTED: class RecordFormatTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_support_worldbox_link.py:52:0)

// UNIMPLEMENTED: class StatusFieldsTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_support_worldbox_link.py:121:0)

// UNIMPLEMENTED: class FakeKV: field `records` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_support_worldbox_link.py:158:0)

// UNIMPLEMENTED: function _gc_cog: parameter `channels` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_support_worldbox_link.py:169:0)

// UNIMPLEMENTED: function _guild: parameter `channel_ids` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_support_worldbox_link.py:173:0)

// UNIMPLEMENTED: function _interaction: parameter `can_manage` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_support_worldbox_link.py:187:0)

// UNIMPLEMENTED: class ViewTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_support_worldbox_link.py:198:0)

// UNIMPLEMENTED: class DispatchTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_support_worldbox_link.py:265:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    unittest::main();
}
