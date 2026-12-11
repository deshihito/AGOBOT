//! 読み上げの Sarashina エンジン追加のテスト。
//!
//! - TTSSettings の後方互換読み込み（旧形式 JSON に新フィールドが無くても壊れない）
//! - エンジン別の合成経路（Sarashina は原則1リクエスト・逐次、VOICEVOX は従来どおり）
//! - Sarashina の声の名前解決（完全一致優先・部分一致・曖昧はエラー）
//!
//! 実 API は叩かない（モックのみ）。

// import json (mapped)

// import os (mapped)

// import tempfile (mapped)

// import types (types) (erased)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_tts_sarashina_engine.py:13:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_tts_sarashina_engine.py:15:0)

// project import `core.vc.tts` resolved via crate::

pub use crate::core::vc::tts::resolve_sarashina_voice;
pub use crate::core::vc::tts::split_tts_text;
pub use crate::core::vc::tts::TTSSettings;
// UNIMPLEMENTED: project import `core.vc.tts` has unresolved symbol(s): TTSCog, TTSSettingsModal (tests/test_tts_sarashina_engine.py:18:0)

// UNIMPLEMENTED: return type of `_cog` cannot be determined uniquely from its return statements (tests/test_tts_sarashina_engine.py:27:0)

// UNIMPLEMENTED: class SettingsPersistenceTests: inheritance from unittest.TestCase is not supported in v1 (tests/test_tts_sarashina_engine.py:38:0)

// UNIMPLEMENTED: class ResolveSarashinaVoiceTests: inheritance from unittest.TestCase is not supported in v1 (tests/test_tts_sarashina_engine.py:86:0)

// UNIMPLEMENTED: class ApplyConfigTests: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_tts_sarashina_engine.py:102:0)

// UNIMPLEMENTED: class SynthesizeDispatchTests: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_tts_sarashina_engine.py:134:0)

// UNIMPLEMENTED: class ModalTests: inheritance from unittest.TestCase is not supported in v1 (tests/test_tts_sarashina_engine.py:183:0)

pub fn main() {
    unittest.main();
}
