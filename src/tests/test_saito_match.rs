//! ランダム通話の拡張（開始カード・メンバー画像・チャット中継・再生音タップ）のテスト。
//!
//! Discord / 外部ネットワークに接続せず、偽オブジェクトで確かめる。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/tests/test_saito_match.py:6:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_saito_match.py:8:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/tests/test_saito_match.py:9:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_saito_match.py:12:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_saito_match.py:13:0)

// UNIMPLEMENTED: import PIL (/home/hatch/workspace/BOT-xlate-src/tests/test_saito_match.py:21:0)

// UNIMPLEMENTED: import core.vc (/home/hatch/workspace/BOT-xlate-src/tests/test_saito_match.py:23:0)

// UNIMPLEMENTED: import core.vc.match_image (/home/hatch/workspace/BOT-xlate-src/tests/test_saito_match.py:24:0)

// UNIMPLEMENTED: import core.vc.voice_media (/home/hatch/workspace/BOT-xlate-src/tests/test_saito_match.py:25:0)

// UNIMPLEMENTED: function _icon_bytes: parameter `color` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_saito_match.py:28:0)

// UNIMPLEMENTED: class CardRenderTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_saito_match.py:34:0)

// UNIMPLEMENTED: class RelayFormatTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_saito_match.py:53:0)

struct _FakeSource {
    frame: Vec<u8>,
}

impl _FakeSource {
    fn new(frame: Vec<u8>) -> Self {
        Self { frame }
    }

    fn read(&self) -> Vec<u8> {
        self.frame
    }

    fn is_opus(&self) -> bool {
        false
    }

    fn cleanup(&self) {}
}

// UNIMPLEMENTED: class MixerTapTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_saito_match.py:81:0)

// UNIMPLEMENTED: class _FakeTextChannel: field `id` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_saito_match.py:113:0)

// UNIMPLEMENTED: class _FakeManager: field `_sessions` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_saito_match.py:123:0)

// UNIMPLEMENTED: function _make_cog: parameter `channels` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_saito_match.py:131:0)

// UNIMPLEMENTED: class ChatRelayTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_saito_match.py:142:0)

// UNIMPLEMENTED: function _fake_member: parameter `user_id` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_saito_match.py:179:0)

// UNIMPLEMENTED: class MembersPngTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_saito_match.py:184:0)

fn main() {
    let mut ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)));
    if !sys.path.contains(&ROOT) {
        sys.path.insert(0, ROOT);
    }
    os.environ.setdefault("BOT_API_KEY", "test-key");
    os.environ
        .setdefault("BOT_API_BASE_URL", "http://localhost:9");
    unittest::main();
}
