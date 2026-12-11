//! fastHTML の API 側テスト。
//!
//! fastHTML はステートレス化され、サーバーは HTML 実体を一切保存しない
//! （Bot が Discord CDN の URL を署名付きトークンに包み、Web が中継する）。
//! api/app.py の /v1/fast 保存系エンドポイントは撤去済みなので、
//! ここでは「エンドポイントが存在しないこと」と「アプリ自体は正常に
//! 起動すること」を確かめる。DB は既存の test_api_server と同じ偽プール。

use std::collections::HashMap;

use serde_json::Value;

// import os (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_api_fast_html.py:11:0)

// UNIMPLEMENTED: import `contextlib` has no Rust mapping (tests/test_api_fast_html.py:12:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_api_fast_html.py:13:0)

// UNIMPLEMENTED: import `fastapi.testclient` has no Rust mapping (tests/test_api_fast_html.py:15:0)

// project import `api.app` resolved via crate::

// UNIMPLEMENTED: project import `api.app` has unresolved symbol(s): app (tests/test_api_fast_html.py:18:0)

// UNIMPLEMENTED: class _FakeCursor: field `connection` has no usable type annotation (from the __init__ parameter) (tests/test_api_fast_html.py:21:0)

pub struct _FakeConnection {}
impl _FakeConnection {
    // UNIMPLEMENTED: decorator `@contextmanager` is unsupported by default (tests/test_api_fast_html.py:41:4)
    pub fn transaction(&self) {
        // UNIMPLEMENTED: expression Yield is not supported in v1 (tests/test_api_fast_html.py:42:8)
    }
    // UNIMPLEMENTED: function `execute` has unannotated parameter(s): _statement (tests/test_api_fast_html.py:44:4)
    pub fn cursor(&self, _kwargs: HashMap<String, Value>) -> _FakeCursor {
        _FakeCursor::new(self)
    }
}

// UNIMPLEMENTED: class _FakePool: field `opened` has no usable type annotation (from the __init__ parameter) (tests/test_api_fast_html.py:51:0)

pub const _KEY: &str = "test-key";

// UNIMPLEMENTED: class FastHtmlEndpointsRemovedTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_api_fast_html.py:70:0)

pub fn main() {
    let mut AUTH = HashMap::from([("Authorization".to_string(), format!("Bearer {}", _KEY))]);
    unittest.main();
}
