//! 読み上げの Sarashina エンジン追加のテスト。
//!
//! - TTSSettings の後方互換読み込み（旧形式 JSON に新フィールドが無くても壊れない）
//! - エンジン別の合成経路（Sarashina は原則1リクエスト・逐次、VOICEVOX は従来どおり）
//! - Sarashina の声の名前解決（完全一致優先・部分一致・曖昧はエラー）
//!
//! 実 API は叩かない（モックのみ）。

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_tts_sarashina_engine.py:11:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_tts_sarashina_engine.py:12:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_tts_sarashina_engine.py:13:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_tts_sarashina_engine.py:15:0)

// UNIMPLEMENTED: import core.vc.tts (/home/hatch/workspace/BOT-xlate-src/tests/test_tts_sarashina_engine.py:17:0)

// UNIMPLEMENTED: import core.vc.tts (/home/hatch/workspace/BOT-xlate-src/tests/test_tts_sarashina_engine.py:18:0)

// UNIMPLEMENTED: function _cog: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/tests/test_tts_sarashina_engine.py:27:0)

// UNIMPLEMENTED: class SettingsPersistenceTests: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_tts_sarashina_engine.py:38:0)

// UNIMPLEMENTED: class ResolveSarashinaVoiceTests: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_tts_sarashina_engine.py:86:0)

// UNIMPLEMENTED: class ApplyConfigTests: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_tts_sarashina_engine.py:102:0)

// UNIMPLEMENTED: class SynthesizeDispatchTests: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_tts_sarashina_engine.py:134:0)

// UNIMPLEMENTED: class ModalTests: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_tts_sarashina_engine.py:183:0)

fn main() {
    unittest::main();
}
