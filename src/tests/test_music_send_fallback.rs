//! 音楽の送信ヘルパー（PlaybackMixin._send_message）の失効トークン対策。
//!
//! 保持した古い Interaction はトークン失効（15分）で 401 になるため、
//! チャンネルへ直接送るフォールバックを検証する。

use std::path::PathBuf;

// from __future__ import annotations (compile-time only)

// import os (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_music_send_fallback.py:11:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_music_send_fallback.py:12:0)

// import datetime (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_music_send_fallback.py:14:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_music_send_fallback.py:19:0)

pub use crate::core::vc::music::playback::PlaybackMixin;

pub fn make_mixin() -> PlaybackMixin {
    object.__new__(PlaybackMixin)
}

// UNIMPLEMENTED: class FakeInteraction: inheritance from discord.Interaction is not supported in v1 (tests/test_music_send_fallback.py:27:0)

// UNIMPLEMENTED: function `make_interaction` has unannotated parameter(s): followup_send (tests/test_music_send_fallback.py:39:0)

// UNIMPLEMENTED: function http_error: return type annotation has no Rust equivalent in v1 (tests/test_music_send_fallback.py:50:0)

// UNIMPLEMENTED: class SendMessageFallbackTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_music_send_fallback.py:55:0)

pub fn main() {
    {
        let _ = 0;
        let _ = std::path::PathBuf::from(
            &std::path::Path::new(&std::path::PathBuf::from(file!()))
                .parent()
                .map(|__s| __s.to_string_lossy().into_owned())
                .unwrap_or_default(),
        )
        .join(&"..")
        .to_string_lossy()
        .into_owned();
    };
    sys.modules.setdefault(
        "yt_dlp",
        todo!("UNIMPLEMENTED: `types.ModuleType()` has no Rust equivalent"),
    );
    unittest.main();
}
