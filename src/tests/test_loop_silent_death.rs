//! S2: tasks.loop の無言死の回帰テスト。
//!
//! discord.py の tasks.loop は本体で例外が漏れるとループごと止まる
//! （.error ハンドラは報告だけで再開しない）。ループ本体・直前の
//! 読み込みで例外が出ても吸収して次周期に再試行できることを、
//! ループの1周分（.coro）を直接呼んで検証する。実 Discord には接続しない。

use std::collections::HashMap;

use std::path::PathBuf;

// from __future__ import annotations (compile-time only)

// import os (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_loop_silent_death.py:13:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_loop_silent_death.py:14:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_loop_silent_death.py:15:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_loop_silent_death.py:16:0)

// project import `cogs.support` resolved via crate::

// project import `core.support` resolved via crate::

// project import `core.support` resolved via crate::

pub use crate::core::support::quest::QuestSupportMixin;

pub use crate::core::support::sns::SnsSupportMixin;

// project import `core.vc` resolved via crate::

// UNIMPLEMENTED: project import `core.vc.radio` has unresolved symbol(s): RadioCog, save_radio_settings (tests/test_loop_silent_death.py:29:0)

// project import `core.vc.globalvc` resolved via crate::

// UNIMPLEMENTED: project import `tests.test_radio` has unresolved symbol(s): FakeGuild, use_temp_settings (tests/test_loop_silent_death.py:31:0)

// UNIMPLEMENTED: project import `tests.test_voice_session` has unresolved symbol(s): make_bot (tests/test_loop_silent_death.py:32:0)

// UNIMPLEMENTED: return type of `failing_store` cannot be determined uniquely from its return statements (tests/test_loop_silent_death.py:35:0)

// UNIMPLEMENTED: class GlobalVCLoopSurvivalTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_loop_silent_death.py:42:0)

// UNIMPLEMENTED: class SnsPollSurvivalTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_loop_silent_death.py:64:0)

// UNIMPLEMENTED: class QuestPollSurvivalTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_loop_silent_death.py:78:0)

// UNIMPLEMENTED: class RadioSupervisorSurvivalTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_loop_silent_death.py:94:0)

// UNIMPLEMENTED: class WorldBoxDiscordLoopSurvivalTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_loop_silent_death.py:130:0)

pub fn main() {
    {
        let _ = 0;
        let _ = std::path::PathBuf::from(
            &std::path::Path::new(&std::path::PathBuf::from(file!()))
                .parent()
                .map(|__s| __s.to_string_lossy().into_owned())
                .unwrap_or_default(),
        )
        .join(&"..")
        .to_string_lossy()
        .into_owned();
    };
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
