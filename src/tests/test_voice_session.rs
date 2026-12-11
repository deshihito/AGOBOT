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

// import asyncio (mapped)

// import os (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_voice_session.py:15:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_voice_session.py:16:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_voice_session.py:18:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_voice_session.py:27:0)

// project import `core.vc` resolved via crate::

// UNIMPLEMENTED: project import `core.support.legacy` has unresolved symbol(s): Responder (tests/test_voice_session.py:30:0)

// project import `core.vc.globalvc` resolved via crate::

// project import `core.vc.rec` resolved via crate::

// project import `core.vc` resolved via crate::

pub const BOT_ID: i64 = 1;

// UNIMPLEMENTED: class FakeMember: field `guild_permissions` has no usable type annotation (from the __init__ parameter) (tests/test_voice_session.py:39:0)

// UNIMPLEMENTED: function `_view_text` has unannotated parameter(s): view (tests/test_voice_session.py:47:0)

// UNIMPLEMENTED: class FakeTextChannel: field `mention` has no usable type annotation (from the __init__ parameter) (tests/test_voice_session.py:63:0)

// UNIMPLEMENTED: class FakeVC: field `disconnect_calls` has no usable type annotation (from the __init__ parameter) (tests/test_voice_session.py:90:0)

// UNIMPLEMENTED: class FakeVoiceChannel: field `members` has no usable type annotation (from the __init__ parameter) (tests/test_voice_session.py:134:0)

// UNIMPLEMENTED: class FakeGuild: field `voice_client` has no usable type annotation (from the __init__ parameter) (tests/test_voice_session.py:147:0)

// UNIMPLEMENTED: function `make_world` has unannotated parameter(s): guild_id (tests/test_voice_session.py:158:0)

// UNIMPLEMENTED: return type of `make_bot` cannot be determined uniquely from its return statements (tests/test_voice_session.py:172:0)

// UNIMPLEMENTED: function `fake_ctx` has unannotated parameter(s): world, author, bot (tests/test_voice_session.py:182:0)

// UNIMPLEMENTED: function `state` has unannotated parameter(s): channel (tests/test_voice_session.py:189:0)

// UNIMPLEMENTED: class Recorder: field `reasons` has no usable type annotation (from the __init__ parameter) (tests/test_voice_session.py:193:0)

// UNIMPLEMENTED: function `settle` has unannotated parameter(s): times (tests/test_voice_session.py:201:0)

// UNIMPLEMENTED: class ManagerTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_voice_session.py:207:0)

// UNIMPLEMENTED: class CogTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_voice_session.py:425:0)

// UNIMPLEMENTED: class MusicTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_voice_session.py:578:0)

pub fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1 as usize];
    if !sys.path.contains(&format!("{}", ROOT)) {
        {
            let _ = 0;
            let _ = format!("{}", ROOT);
        };
    }
    for (_name, _value) in HashMap::from([
        ("BOT_API_BASE_URL".to_string(), "http://127.0.0.1:8787"),
        ("BOT_API_KEY".to_string(), "dummy-key"),
    ])
    .as_object()
    .unwrap()
    .iter()
    {
        {
            let __k = _name.to_string();
            let __d = _value.to_string();
            match std::env::var(&__k) {
                Ok(__v) => __v,
                Err(_) => {
                    std::env::set_var(&__k, &__d);
                    __d
                }
            }
        };
    }
    unittest.main();
}
