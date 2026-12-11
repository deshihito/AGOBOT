//! 再起動復旧（切れても死なない）のテスト。Discord には接続しない。
//!
//! - core/vc/voice_restore.py: スナップショットの serialize/deserialize 往復、壊れた JSON の吸収
//! - core/vc/voice_session.py: acquire/release に連動したセッションスナップショットの保存・削除
//! - core/vc/music/entry.py: 再生状態のシリアライズ、復旧可否判定（人がいる/いない・チャンネル欠落）、
//!   再生再開と一時停止のままの復旧、音楽パネルの取り直し
//! - core/vc/globalvc/entry.py: ROOMS（ルーム定義）の永続化往復、参加状態の復旧可否判定

use std::collections::HashMap;

// import asyncio (mapped)

// import json (mapped)

// import os (mapped)

// import sys (mapped)

// import tempfile (mapped)

// import time (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_restart_restore.py:16:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_restart_restore.py:17:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_restart_restore.py:19:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_restart_restore.py:28:0)

// project import `core.vc` resolved via crate::

// project import `core.vc` resolved via crate::

// project import `core.vc.globalvc` resolved via crate::

// project import `core.vc.music` resolved via crate::

// UNIMPLEMENTED: class FakeMember: field `guild_permissions` has no usable type annotation (from the __init__ parameter) (tests/test_restart_restore.py:37:0)

// UNIMPLEMENTED: class FakeTextChannel: field `fetched_message` has no usable type annotation (from the __init__ parameter) (tests/test_restart_restore.py:45:0)

// UNIMPLEMENTED: class FakeVC: field `connected` has no usable type annotation (from the __init__ parameter) (tests/test_restart_restore.py:59:0)

// UNIMPLEMENTED: class FakeVoiceChannel: field `members` has no usable type annotation (from the __init__ parameter) (tests/test_restart_restore.py:76:0)

// UNIMPLEMENTED: class FakeGuild: field `voice_client` has no usable type annotation (from the __init__ parameter) (tests/test_restart_restore.py:89:0)

// UNIMPLEMENTED: function `make_bot` has unannotated parameter(s): guilds, channels (tests/test_restart_restore.py:103:0)

// UNIMPLEMENTED: class StoreTestCase: inheritance from unittest.TestCase is not supported in v1 (tests/test_restart_restore.py:113:0)

// UNIMPLEMENTED: class VoiceRestoreStoreTest: inheritance from StoreTestCase is not supported in v1 (tests/test_restart_restore.py:125:0)

// UNIMPLEMENTED: class SessionPersistenceTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_restart_restore.py:173:0)

// UNIMPLEMENTED: class MusicSnapshotTest: inheritance from StoreTestCase is not supported in v1 (tests/test_restart_restore.py:219:0)

// UNIMPLEMENTED: class MusicRestoreTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_restart_restore.py:257:0)

// UNIMPLEMENTED: class GvcRoomsTest: inheritance from StoreTestCase is not supported in v1 (tests/test_restart_restore.py:347:0)

// UNIMPLEMENTED: class GvcRestoreTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_restart_restore.py:384:0)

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
