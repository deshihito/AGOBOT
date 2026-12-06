//! fastHTML（Bot 側: core/general/fast_html.py）のテスト。
//!
//! サーバーは実体を保存せず、Discord CDN の添付 URL を BOT_API_KEY で
//! HMAC 署名したトークンに包むだけ。その生成・検証ラウンドトリップ、
//! 改竄検知、待ちフローの分岐、無効化ボタンの挙動を、
//! Discord / 外部ネットワークに接続せず偽オブジェクトで確かめる。

use std::collections::HashMap;

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_fast_html.py:9:0)

// UNIMPLEMENTED: import base64 (/home/hatch/workspace/BOT-xlate-src/tests/test_fast_html.py:10:0)

// UNIMPLEMENTED: import hashlib (/home/hatch/workspace/BOT-xlate-src/tests/test_fast_html.py:11:0)

// UNIMPLEMENTED: import hmac (/home/hatch/workspace/BOT-xlate-src/tests/test_fast_html.py:12:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/tests/test_fast_html.py:15:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_fast_html.py:16:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_fast_html.py:17:0)

// UNIMPLEMENTED: import core.general (/home/hatch/workspace/BOT-xlate-src/tests/test_fast_html.py:21:0)

// UNIMPLEMENTED: import core.general.fast_html (/home/hatch/workspace/BOT-xlate-src/tests/test_fast_html.py:22:0)

fn _b64url_decode(text: String) -> Vec<u8> {
    base64::urlsafe_b64decode(text + "=" * -(text.len() as i64) % 4)
}

fn _verify_token(token: String, key: Vec<u8>) -> Value {
    "仕様どおりにトークンを検証し payload を返す（検証は Web 側の責務だが、\n    Bot の生成が仕様と一致することの確認用にここでも実装する）。";
    (version, payload_b64, sig_b64) = token
        .split(".")
        .map(|__s| __s.to_string())
        .collect::<Vec<String>>();
    if version != "v1" {
        // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/tests/test_fast_html.py:55:8)
        panic!("raise");
    }
    let mut expected = hmac::new(
        key,
        format!("{}.{}", version, payload_b64).encode("ascii"),
        hashlib.sha256,
    )
    .digest();
    if !hmac::compare_digest(expected, _b64url_decode(sig_b64)) {
        // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/tests/test_fast_html.py:60:8)
        panic!("raise");
    }
    serde_json::from_slice::<serde_json::Value>(&_b64url_decode(payload_b64)).unwrap()
}

// UNIMPLEMENTED: class _Att: field `filename` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_fast_html.py:64:0)

// UNIMPLEMENTED: class _Msg: field `attachments` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_fast_html.py:76:0)

// UNIMPLEMENTED: class AttachmentTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_fast_html.py:81:0)

struct _PinnedKey {}

impl _PinnedKey {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_fast_html.py:113:4)

    fn setUp(&mut self) {
        self._env = patch.dict(os.environ, HashMap::from([("BOT_API_KEY", "test-key")]));
        self._env.start();
        self.addCleanup(self._env.stop);
    }
}

// UNIMPLEMENTED: class TokenTest: inheritance from _PinnedKey, unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_fast_html.py:122:0)

// UNIMPLEMENTED: class _FakeUser: field `id` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_fast_html.py:169:0)

// UNIMPLEMENTED: class _FakeChannel: field `id` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_fast_html.py:174:0)

// UNIMPLEMENTED: class _FakeMessage: field `author` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_fast_html.py:179:0)

// UNIMPLEMENTED: class _FakeInteraction: field `user` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_fast_html.py:192:0)

// UNIMPLEMENTED: class _Harness: inheritance from FastHtmlMixin is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_fast_html.py:201:0)

// UNIMPLEMENTED: class FlowTest: inheritance from _PinnedKey, unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_fast_html.py:212:0)

// UNIMPLEMENTED: function _find_button: parameter `view` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_fast_html.py:303:0)

// UNIMPLEMENTED: class _ButtonInteraction: field `user` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_fast_html.py:315:0)

// UNIMPLEMENTED: class ResultViewDeleteTest: inheritance from _PinnedKey, unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_fast_html.py:323:0)

// UNIMPLEMENTED: function _ai_candidate_ids: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/tests/test_fast_html.py:358:0)

// UNIMPLEMENTED: class RegistryTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_fast_html.py:370:0)

fn main() {
    os.environ.setdefault("BOT_API_KEY", "test-key");
    let mut CDN_URL = format!("{}{}", "https://cdn.discordapp.com/attachments/1234567890123456789/1234567890123456789/page.html?ex=6735abcd1234ef56&is=67345abc1234ef56&hm=", "a" * 64);
    let mut MEDIA_URL = format!("{}{}", "https://media.discordapp.net/attachments/1234567890123456789/1234567890123456789/page.html?ex=6735abcd&is=67345abc&hm=", "b" * 64);
    unittest::main();
}
