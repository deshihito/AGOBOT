//! VC参加時の自動開始（core/vc/auto_start.py）のテスト。Discord には接続しない。
//!
//! - 設定の保存/読込と既定 OFF
//! - 発動判定（新規参加のみ・復旧時なし・既存有効時は冪等・人がいないと開始しない）
//! - 失敗分離（1機能の失敗が他機能と参加を巻き込まない）
//! - VoiceSessionManager の新規セッションでのみフックが呼ばれること

use std::collections::HashMap;

// import asyncio (mapped)

// import os (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_vc_auto_start.py:11:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_vc_auto_start.py:12:0)

// import pathlib (mapped)

// project import `core.support` resolved via crate::

// project import `core.vc` resolved via crate::

pub use crate::core::vc::auto_start::VC_AUTO_START_SECTION;
// UNIMPLEMENTED: project import `core.vc.auto_start` has unresolved symbol(s): get_vc_auto_start_settings, plan_auto_start (tests/test_vc_auto_start.py:24:0)

// UNIMPLEMENTED: class FakeKV: field `data` has no usable type annotation (from the __init__ parameter) (tests/test_vc_auto_start.py:31:0)

// UNIMPLEMENTED: return type of `make_store` cannot be determined uniquely from its return statements (tests/test_vc_auto_start.py:48:0)

// UNIMPLEMENTED: class SettingsTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_vc_auto_start.py:52:0)

// UNIMPLEMENTED: class PlanTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_vc_auto_start.py:78:0)

// UNIMPLEMENTED: class FakeMember: field `id` has no usable type annotation (from the __init__ parameter) (tests/test_vc_auto_start.py:111:0)

// UNIMPLEMENTED: class FakeVoiceChannel: field `id` has no usable type annotation (from the __init__ parameter) (tests/test_vc_auto_start.py:119:0)

// UNIMPLEMENTED: function `_view_text` has unannotated parameter(s): view (tests/test_vc_auto_start.py:127:0)

// UNIMPLEMENTED: class FakeTextChannel: field `id` has no usable type annotation (from the __init__ parameter) (tests/test_vc_auto_start.py:143:0)

// UNIMPLEMENTED: class FakeGuild: field `id` has no usable type annotation (from the __init__ parameter) (tests/test_vc_auto_start.py:164:0)

// UNIMPLEMENTED: class FakeSession: field `guild` has no usable type annotation (from the __init__ parameter) (tests/test_vc_auto_start.py:175:0)

// UNIMPLEMENTED: class FakeTTSCog: field `read_channels` has no usable type annotation (from the __init__ parameter) (tests/test_vc_auto_start.py:184:0)

// UNIMPLEMENTED: class FakeTranscriptionCog: field `sessions` has no usable type annotation (from the __init__ parameter) (tests/test_vc_auto_start.py:197:0)

// UNIMPLEMENTED: class FakeMusicCog: field `state` has no usable type annotation (from the __init__ parameter) (tests/test_vc_auto_start.py:207:0)

// UNIMPLEMENTED: class FakeGlobalCog: field `manager` has no usable type annotation (from the __init__ parameter) (tests/test_vc_auto_start.py:220:0)

// UNIMPLEMENTED: class FakeManager: field `_session` has no usable type annotation (from the __init__ parameter) (tests/test_vc_auto_start.py:232:0)

// UNIMPLEMENTED: class FakeBot: field `_cogs` has no usable type annotation (from the __init__ parameter) (tests/test_vc_auto_start.py:240:0)

// UNIMPLEMENTED: class RunnerTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_vc_auto_start.py:249:0)

// UNIMPLEMENTED: class AcquireHookTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_vc_auto_start.py:351:0)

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
