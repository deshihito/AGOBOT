//! DeepAI Code ルート (core/general/ai/ai_deepai_code.py) の単体テスト。
//!
//! 上流への実リクエストは行わず、転送層 (_request / _resolve_lane) を差し替えて
//! ヘッダ構築・レーン探査・整形・エラー変換・目録パースを検証する。

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `hashlib` has no Rust mapping (tests/test_ai_deepai_code.py:8:0)

// UNIMPLEMENTED: import `importlib.util` has no Rust mapping (tests/test_ai_deepai_code.py:9:0)

// import os (mapped)

// import pathlib (mapped)

// import re (mapped)

// UNIMPLEMENTED: import `types` has runtime use (SimpleNamespace) and is not erased (tests/test_ai_deepai_code.py:13:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_ai_deepai_code.py:14:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_ai_deepai_code.py:15:0)

// project import `core.general.ai` resolved via crate::

pub const RAW_MACHINE_ID: &str = "ABCD-1234 Machine";

pub const MODELS_PAYLOAD: &[(&str, &[&[(&str, &str)]])] = &[(
    "data",
    &[
        &[
            ("id", "glm-5.3-flash"),
            ("name", "GLM 5.3 Flash"),
            ("input", &["text", "image"]),
            ("theosPerRequest", "0"),
            ("premier", false),
        ],
        &[
            ("id", "claude-opus-5-5"),
            ("name", "Claude Opus 5.5"),
            ("input", &["text"]),
            ("theosPerRequest", "15"),
            ("premier", true),
        ],
        &[
            ("id", "gpt-6-astra"),
            ("name", "GPT-6 Astra"),
            ("input", &["text", "image"]),
            ("theosPerRequest", "50"),
            ("api", "openai-responses"),
        ],
        &[
            ("id", "bare-model"),
            ("input", &["text"]),
            ("theosPerRequest", "3"),
        ],
    ],
)];

// UNIMPLEMENTED: function `load_cog` has unannotated parameter(s): name (tests/test_ai_deepai_code.py:36:0)

pub struct Typing {}
impl Typing {
    pub async fn __aenter__(&self) -> Typing {
        self
    }
    // UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_ai_deepai_code.py:49:4)
}

// UNIMPLEMENTED: class FakeResponse: field `status` has no usable type annotation (from the __init__ parameter) (tests/test_ai_deepai_code.py:53:0)

// UNIMPLEMENTED: class FakeSession: field `response` has no usable type annotation (from the __init__ parameter) (tests/test_ai_deepai_code.py:73:0)

// UNIMPLEMENTED: class DeepAICodeUnitTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_ai_deepai_code.py:86:0)

// UNIMPLEMENTED: class DeepAICodeAsyncTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_ai_deepai_code.py:178:0)

pub fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1 as usize];
    let mut EXPECTED_FINGERPRINT = hashlib
        .sha256(vec![
            97u8, 98u8, 99u8, 100u8, 45u8, 49u8, 50u8, 51u8, 52u8, 109u8, 97u8, 99u8, 104u8, 105u8,
            110u8, 101u8,
        ])
        .hexdigest();
    unittest.main();
}
