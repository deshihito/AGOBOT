//! やまびこ（echo）とボイスチェンジャーの安定化テスト。
//!
//! Discord には接続しない。対象:
//! - RecordingSink(echo): 再生ループが1本だけ、play 失敗時の自己修復、cleanup で停止
//! - VoiceChangerSink: write の例外ガード、play の自己修復、ウォッチドッグ停止
//! - AdaptiveWSOLAPitchShifter: 長さ保存・フレーム不整合入力でも例外なし

use std::collections::HashMap;

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_effects_stability.py:10:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_effects_stability.py:13:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_effects_stability.py:14:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_effects_stability.py:15:0)

const CHUNK: i64 = 3840;

// UNIMPLEMENTED: class FakeVC: field `_playing` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_effects_stability.py:28:0)

// UNIMPLEMENTED: class FakeBot: field `loop` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_effects_stability.py:50:0)

// UNIMPLEMENTED: class EchoSinkTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_effects_stability.py:55:0)

// UNIMPLEMENTED: class ChangerSinkTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_effects_stability.py:104:0)

// UNIMPLEMENTED: class ShifterTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_effects_stability.py:165:0)

// UNIMPLEMENTED: class WaitSourceTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_effects_stability.py:196:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    for (_name, _value) in HashMap::from([
        ("BOT_API_BASE_URL", "http://127.0.0.1:8787"),
        ("BOT_API_KEY", "dummy-key"),
    ])
    .as_object()
    .unwrap()
    .iter()
    {
        os.environ.setdefault(_name, _value);
    }
    unittest::main();
}
