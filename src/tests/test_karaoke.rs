//! カラオケ（core/vc/karaoke/entry.py）のテスト（監査 #9）。
//!
//! Vosk／opus／Discord 接続なしで検証できる部分:
//! 48k→16k リサンプル、歌詞の正規化（clean_text）、採点計算、_karaoke_impl の振り分け。

// import threading (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_karaoke.py:8:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_karaoke.py:9:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_karaoke.py:10:0)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (tests/test_karaoke.py:12:0)

// UNIMPLEMENTED: project import `cogs.vc` has unresolved symbol(s): KaraokeCog, clean_text, resample_48k_to_16k (tests/test_karaoke.py:14:0)

// UNIMPLEMENTED: class ResampleTests: inheritance from unittest.TestCase is not supported in v1 (tests/test_karaoke.py:17:0)

// UNIMPLEMENTED: class CleanTextTests: inheritance from unittest.TestCase is not supported in v1 (tests/test_karaoke.py:36:0)

// UNIMPLEMENTED: function `_view_text` has unannotated parameter(s): view (tests/test_karaoke.py:51:0)

// UNIMPLEMENTED: class _FakeResponder: field `guild` has no usable type annotation (from the __init__ parameter) (tests/test_karaoke.py:67:0)

// UNIMPLEMENTED: function `_cog` has unannotated parameter(s): sessions (tests/test_karaoke.py:84:0)

// UNIMPLEMENTED: function `_fake_sink` has unannotated parameter(s): user_buffers (tests/test_karaoke.py:93:0)

// UNIMPLEMENTED: class KaraokeImplDispatchTests: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_karaoke.py:97:0)

// UNIMPLEMENTED: class ScoreTests: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_karaoke.py:127:0)

pub fn main() {
    unittest.main();
}
