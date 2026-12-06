//! VC の持ち主管理（core/vc/voice_session.py）と、各ボイス機能の乗り換えのテスト。Discord には接続しない。
//!
//! 偽の VoiceClient / ボイスチャンネル / サーバーを使って、
//! - 別の機能が使用中なら追い出さずに断ること（バグ10）
//! - 開始した本人・管理者は force で切り替えられること
//! - 誰もいない状態が続くと退出すること、外部から切断されたら後片付けすること
//! - グローバルVC の参加・退出（/voice community）が「参加中のまま」残らないこと
//! - 録音が上限時間で自動停止すること
//! を確かめる。

use std::collections::HashMap;

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_session.py:12:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_session.py:15:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_session.py:16:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_session.py:18:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_session.py:27:0)

// UNIMPLEMENTED: import core.vc (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_session.py:29:0)

// UNIMPLEMENTED: import core.support.legacy (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_session.py:30:0)

// UNIMPLEMENTED: import core.vc.globalvc (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_session.py:31:0)

// UNIMPLEMENTED: import core.vc.rec (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_session.py:32:0)

// UNIMPLEMENTED: import core.vc (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_session.py:33:0)

const BOT_ID: i64 = 1;

// UNIMPLEMENTED: class FakeMember: field `guild_permissions` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_session.py:39:0)

// UNIMPLEMENTED: function _view_text: parameter `view` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_session.py:47:0)

// UNIMPLEMENTED: class FakeTextChannel: field `mention` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_session.py:63:0)

// UNIMPLEMENTED: class FakeVC: field `disconnect_calls` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_session.py:90:0)

// UNIMPLEMENTED: class FakeVoiceChannel: field `members` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_session.py:134:0)

// UNIMPLEMENTED: class FakeGuild: field `voice_client` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_session.py:147:0)

// UNIMPLEMENTED: function make_world: parameter `guild_id` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_session.py:158:0)

// UNIMPLEMENTED: function make_bot: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_session.py:172:0)

// UNIMPLEMENTED: function fake_ctx: parameter `world` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_session.py:182:0)

// UNIMPLEMENTED: function state: parameter `channel` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_session.py:189:0)

// UNIMPLEMENTED: class Recorder: field `reasons` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_session.py:193:0)

// UNIMPLEMENTED: class ManagerTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_session.py:207:0)

// UNIMPLEMENTED: class CogTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_session.py:425:0)

// UNIMPLEMENTED: class MusicTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_session.py:578:0)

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
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_voice_session.py:201:0)
    unittest::main();
}
