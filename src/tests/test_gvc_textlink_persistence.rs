//! グローバルVC グロチャ（テキスト連携）の永続化テスト。Discord には接続しない。
//!
//! - core/vc/globalvc/textlink.py: 連携の保存（作成/削除の節目）→ 再読み込みで状態が一致
//! - 復旧時、消えたチャンネル/ルームへのリンクが掃除され、掃除後の状態が保存し直される
//! - ストアが壊れていても復旧処理が例外なく終わり、機能が起動できる

use std::collections::HashMap;

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_textlink_persistence.py:10:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_textlink_persistence.py:11:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_textlink_persistence.py:12:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_textlink_persistence.py:14:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_textlink_persistence.py:23:0)

// UNIMPLEMENTED: import core.vc (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_textlink_persistence.py:25:0)

// UNIMPLEMENTED: import core.vc.globalvc (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_textlink_persistence.py:26:0)

// UNIMPLEMENTED: import core.vc.globalvc (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_textlink_persistence.py:27:0)

const WEBHOOK_URL: &str = "https://discord.com/api/webhooks/999/token-abc";

// UNIMPLEMENTED: class FakeWebhook: field `id` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_textlink_persistence.py:33:0)

// UNIMPLEMENTED: function fake_channel: parameter `channel_id` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_textlink_persistence.py:43:0)

// UNIMPLEMENTED: function make_bot: parameter `channels` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_textlink_persistence.py:51:0)

// UNIMPLEMENTED: class TextLinkTestCase: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_textlink_persistence.py:56:0)

// UNIMPLEMENTED: class TextLinkPersistTest: inheritance from TextLinkTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_textlink_persistence.py:90:0)

// UNIMPLEMENTED: class TextLinkRestoreTest: inheritance from TextLinkTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_gvc_textlink_persistence.py:115:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    for (_name, _value) in HashMap::from([
        ("BOT_API_BASE_URL", "http://127.0.0.1:8787"),
        ("BOT_API_KEY", "dummy-key"),
    ])
    .as_object()
    .unwrap()
    .iter()
    {
        os.environ.setdefault(_name, _value);
    }
    unittest::main();
}
