//! VC参加時の自動開始（core/vc/auto_start.py）のテスト。Discord には接続しない。
//!
//! - 設定の保存/読込と既定 OFF
//! - 発動判定（新規参加のみ・復旧時なし・既存有効時は冪等・人がいないと開始しない）
//! - 失敗分離（1機能の失敗が他機能と参加を巻き込まない）
//! - VoiceSessionManager の新規セッションでのみフックが呼ばれること

use std::collections::HashMap;

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_auto_start.py:8:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_auto_start.py:11:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_auto_start.py:12:0)

// UNIMPLEMENTED: import core.support (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_auto_start.py:22:0)

// UNIMPLEMENTED: import core.vc (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_auto_start.py:23:0)

// UNIMPLEMENTED: import core.vc.auto_start (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_auto_start.py:24:0)

// UNIMPLEMENTED: class FakeKV: field `data` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_auto_start.py:31:0)

// UNIMPLEMENTED: function make_store: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_auto_start.py:48:0)

// UNIMPLEMENTED: class SettingsTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_auto_start.py:52:0)

// UNIMPLEMENTED: class PlanTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_auto_start.py:78:0)

// UNIMPLEMENTED: class FakeMember: field `id` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_auto_start.py:111:0)

// UNIMPLEMENTED: class FakeVoiceChannel: field `id` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_auto_start.py:119:0)

// UNIMPLEMENTED: function _view_text: parameter `view` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_auto_start.py:127:0)

// UNIMPLEMENTED: class FakeTextChannel: field `id` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_auto_start.py:143:0)

// UNIMPLEMENTED: class FakeGuild: field `id` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_auto_start.py:164:0)

// UNIMPLEMENTED: class FakeSession: field `guild` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_auto_start.py:175:0)

// UNIMPLEMENTED: class FakeTTSCog: field `read_channels` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_auto_start.py:184:0)

// UNIMPLEMENTED: class FakeTranscriptionCog: field `sessions` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_auto_start.py:197:0)

// UNIMPLEMENTED: class FakeMusicCog: field `state` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_auto_start.py:207:0)

// UNIMPLEMENTED: class FakeGlobalCog: field `manager` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_auto_start.py:220:0)

// UNIMPLEMENTED: class FakeManager: field `_session` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_auto_start.py:232:0)

// UNIMPLEMENTED: class FakeBot: field `_cogs` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_auto_start.py:240:0)

// UNIMPLEMENTED: class RunnerTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_auto_start.py:249:0)

// UNIMPLEMENTED: class AcquireHookTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_vc_auto_start.py:351:0)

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
