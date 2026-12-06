//! カラオケ（core/vc/karaoke/entry.py）のテスト（監査 #9）。
//!
//! Vosk／opus／Discord 接続なしで検証できる部分:
//! 48k→16k リサンプル、歌詞の正規化（clean_text）、採点計算、_karaoke_impl の振り分け。

// UNIMPLEMENTED: import threading (/home/hatch/workspace/BOT-xlate-src/tests/test_karaoke.py:7:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_karaoke.py:8:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_karaoke.py:9:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_karaoke.py:10:0)

// UNIMPLEMENTED: import numpy (/home/hatch/workspace/BOT-xlate-src/tests/test_karaoke.py:12:0)

// UNIMPLEMENTED: import cogs.vc (/home/hatch/workspace/BOT-xlate-src/tests/test_karaoke.py:14:0)

// UNIMPLEMENTED: class ResampleTests: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_karaoke.py:17:0)

// UNIMPLEMENTED: class CleanTextTests: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_karaoke.py:36:0)

// UNIMPLEMENTED: function _view_text: parameter `view` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_karaoke.py:51:0)

// UNIMPLEMENTED: class _FakeResponder: field `guild` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_karaoke.py:67:0)

// UNIMPLEMENTED: function _cog: parameter `sessions` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_karaoke.py:84:0)

// UNIMPLEMENTED: function _fake_sink: parameter `user_buffers` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_karaoke.py:93:0)

// UNIMPLEMENTED: class KaraokeImplDispatchTests: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_karaoke.py:97:0)

// UNIMPLEMENTED: class ScoreTests: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_karaoke.py:127:0)

fn main() {
    unittest::main();
}
