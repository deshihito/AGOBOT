//! グローバルVC watchdog の適応間隔（監査 #5）のテスト。Discord には接続しない。
//!
//! - 接続中のクライアントが無い間は間隔が長い（PLAYBACK_WATCHDOG_IDLE_SECONDS）こと
//! - 接続中のクライアントがある間は従来どおり短い（PLAYBACK_WATCHDOG_SECONDS）こと
//! - watchdog 本体が、接続中クライアントには再生再開（_ensure_playing）を試み、
//!   接続状況に応じて間隔を切り替えること

use std::collections::HashMap;

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_globalvc_watchdog.py:11:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_globalvc_watchdog.py:13:0)

// UNIMPLEMENTED: import core.vc.globalvc (/home/hatch/workspace/BOT-xlate-src/tests/test_globalvc_watchdog.py:22:0)

// UNIMPLEMENTED: import tests.test_voice_session (/home/hatch/workspace/BOT-xlate-src/tests/test_globalvc_watchdog.py:23:0)

// UNIMPLEMENTED: class IntervalDecisionTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_globalvc_watchdog.py:26:0)

// UNIMPLEMENTED: class WatchdogSyncTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_globalvc_watchdog.py:50:0)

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
