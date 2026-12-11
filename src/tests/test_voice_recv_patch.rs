//! voice_recv の DAVE パッチ集約（監査 #6）のテスト。Discord には接続しない。
//!
//! 以前は同じパッチが sio 系4ファイルに重複定義され、最初に import された版だけが
//! 効いていた（読込順依存）。core.vc.voice_recv_patch への集約で、
//!
//! - どの cog を import しても同じ（core 由来の）メソッドが付くこと
//! - 何回適用しても二重適用されない（メソッドが差し替わらない）こと
//! - dave_is_ready が常に存在すること（旧 sio_rec 版だけにあった）
//! - dave_decrypt の基本挙動（セッション無し／無音フレームは素通し、候補での復号、
//!   キャッシュの型不一致時の再探索、失敗時の RuntimeError）
//! を確認する。

use std::collections::HashMap;

// UNIMPLEMENTED: import `importlib` has no Rust mapping (tests/test_voice_recv_patch.py:14:0)

// import os (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_voice_recv_patch.py:17:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (tests/test_voice_recv_patch.py:27:0)

// project import `core.vc` resolved via crate::

pub const SIO_COGS: (&str, &str, &str, &str) = (
    "core.vc.globalvc.entry",
    "core.vc.karaoke.entry",
    "core.vc.rec.entry",
    "core.vc.transcription.entry",
);

// UNIMPLEMENTED: function `_make_client` has unannotated parameter(s): session, connection_attrs (tests/test_voice_recv_patch.py:35:0)

// UNIMPLEMENTED: class FakeSession: field `behavior` has no usable type annotation (from the __init__ parameter) (tests/test_voice_recv_patch.py:49:0)

// UNIMPLEMENTED: class PatchApplicationTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_voice_recv_patch.py:62:0)

// UNIMPLEMENTED: class DaveMethodBehaviorTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_voice_recv_patch.py:89:0)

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
    let mut VC_CLS = voice_recv.VoiceRecvClient;
    unittest.main();
}
