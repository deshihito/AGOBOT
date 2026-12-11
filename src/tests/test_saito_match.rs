//! ランダム通話の拡張（開始カード・メンバー画像・チャット中継・再生音タップ）のテスト。
//!
//! Discord / 外部ネットワークに接続せず、偽オブジェクトで確かめる。

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import io (mapped)

// import os (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_saito_match.py:12:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_saito_match.py:13:0)

// UNIMPLEMENTED: import `PIL` has no Rust mapping (tests/test_saito_match.py:21:0)

// project import `core.vc` resolved via crate::

pub use crate::core::vc::match_image::render_match_card;

pub use crate::core::vc::voice_media::FRAME_BYTES;
// UNIMPLEMENTED: project import `core.vc.voice_media` has unresolved symbol(s): SharedAudioSource (tests/test_saito_match.py:25:0)

// UNIMPLEMENTED: function `_icon_bytes` has unannotated parameter(s): color (tests/test_saito_match.py:28:0)

// UNIMPLEMENTED: class CardRenderTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_saito_match.py:34:0)

// UNIMPLEMENTED: class RelayFormatTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_saito_match.py:53:0)

pub struct _FakeSource {
    pub frame: Vec<u8>,
}
impl _FakeSource {
    pub fn new(frame: Vec<u8>) -> Self {
        Self { frame }
    }
    pub fn read(&self) -> Vec<u8> {
        self.frame
    }
    pub fn is_opus(&self) -> bool {
        false
    }
    pub fn cleanup(&self) {}
}

// UNIMPLEMENTED: class MixerTapTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_saito_match.py:81:0)

// UNIMPLEMENTED: class _FakeTextChannel: field `id` has no usable type annotation (from the __init__ parameter) (tests/test_saito_match.py:113:0)

// UNIMPLEMENTED: class _FakeManager: field `_sessions` has no usable type annotation (from the __init__ parameter) (tests/test_saito_match.py:123:0)

// UNIMPLEMENTED: function `_make_cog` has unannotated parameter(s): channels (tests/test_saito_match.py:131:0)

// UNIMPLEMENTED: class ChatRelayTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_saito_match.py:142:0)

// UNIMPLEMENTED: function `_fake_member` has unannotated parameter(s): user_id, name, display, bot (tests/test_saito_match.py:179:0)

// UNIMPLEMENTED: class MembersPngTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_saito_match.py:184:0)

pub fn main() {
    let mut ROOT = std::path::Path::new(
        &std::path::Path::new(&os.path.abspath(std::path::PathBuf::from(file!())))
            .parent()
            .map(|__s| __s.to_string_lossy().into_owned())
            .unwrap_or_default(),
    )
    .parent()
    .map(|__s| __s.to_string_lossy().into_owned())
    .unwrap_or_default();
    if !sys.path.contains(&ROOT) {
        sys.path.insert(0, ROOT);
    }
    os.environ.setdefault("BOT_API_KEY", "test-key");
    os.environ
        .setdefault("BOT_API_BASE_URL", "http://localhost:9");
    unittest.main();
}
