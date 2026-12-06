//! fastHTML の API 側テスト。
//!
//! fastHTML はステートレス化され、サーバーは HTML 実体を一切保存しない
//! （Bot が Discord CDN の URL を署名付きトークンに包み、Web が中継する）。
//! api/app.py の /v1/fast 保存系エンドポイントは撤去済みなので、
//! ここでは「エンドポイントが存在しないこと」と「アプリ自体は正常に
//! 起動すること」を確かめる。DB は既存の test_api_server と同じ偽プール。

use std::collections::HashMap;

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_api_fast_html.py:11:0)

// UNIMPLEMENTED: import contextlib (/home/hatch/workspace/BOT-xlate-src/tests/test_api_fast_html.py:12:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_api_fast_html.py:13:0)

// UNIMPLEMENTED: import fastapi.testclient (/home/hatch/workspace/BOT-xlate-src/tests/test_api_fast_html.py:15:0)

// UNIMPLEMENTED: import api.app (/home/hatch/workspace/BOT-xlate-src/tests/test_api_fast_html.py:17:0)

// UNIMPLEMENTED: import api.app (/home/hatch/workspace/BOT-xlate-src/tests/test_api_fast_html.py:18:0)

// UNIMPLEMENTED: class _FakeCursor: field `connection` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_api_fast_html.py:21:0)

struct _FakeConnection {}

impl _FakeConnection {
    // UNIMPLEMENTED: decorator @contextmanager (/home/hatch/workspace/BOT-xlate-src/tests/test_api_fast_html.py:41:4)
    fn transaction(&self) {
        // UNIMPLEMENTED: expression Yield is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_api_fast_html.py:42:8)
    }

    // UNIMPLEMENTED: function execute: parameter `_statement` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_api_fast_html.py:44:4)

    // UNIMPLEMENTED: function cursor: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_api_fast_html.py:47:4)
}

// UNIMPLEMENTED: class _FakePool: field `opened` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_api_fast_html.py:51:0)

const _KEY: &str = "test-key";

// UNIMPLEMENTED: class FastHtmlEndpointsRemovedTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_api_fast_html.py:70:0)

fn main() {
    let mut AUTH = HashMap::from([("Authorization", format!("Bearer {}", _KEY))]);
    unittest::main();
}
