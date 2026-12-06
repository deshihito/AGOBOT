//! 音楽の送信ヘルパー（PlaybackMixin._send_message）の失効トークン対策。
//!
//! 保持した古い Interaction はトークン失効（15分）で 401 になるため、
//! チャンネルへ直接送るフォールバックを検証する。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/tests/test_music_send_fallback.py:7:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_music_send_fallback.py:11:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_music_send_fallback.py:12:0)

// UNIMPLEMENTED: import datetime (/home/hatch/workspace/BOT-xlate-src/tests/test_music_send_fallback.py:13:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_music_send_fallback.py:14:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_music_send_fallback.py:19:0)

// UNIMPLEMENTED: import core.vc.music.playback (/home/hatch/workspace/BOT-xlate-src/tests/test_music_send_fallback.py:20:0)

fn make_mixin() -> PlaybackMixin {
    object.__new__(PlaybackMixin)
}

// UNIMPLEMENTED: class FakeInteraction: inheritance from discord.Interaction is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_music_send_fallback.py:27:0)

// UNIMPLEMENTED: function make_interaction: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_music_send_fallback.py:39:0)

// UNIMPLEMENTED: function http_error: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_music_send_fallback.py:50:0)

// UNIMPLEMENTED: class SendMessageFallbackTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_music_send_fallback.py:55:0)

fn main() {
    sys.path
        .insert(0, os.path.join(os.path.dirname(__file__), ".."));
    sys.modules
        .setdefault("yt_dlp", types::ModuleType("yt_dlp"));
    unittest::main();
}
