//! S2: tasks.loop の無言死の回帰テスト。
//!
//! discord.py の tasks.loop は本体で例外が漏れるとループごと止まる
//! （.error ハンドラは報告だけで再開しない）。ループ本体・直前の
//! 読み込みで例外が出ても吸収して次周期に再試行できることを、
//! ループの1周分（.coro）を直接呼んで検証する。実 Discord には接続しない。

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/tests/test_loop_silent_death.py:9:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_loop_silent_death.py:13:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_loop_silent_death.py:14:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_loop_silent_death.py:15:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_loop_silent_death.py:16:0)

// UNIMPLEMENTED: import cogs.support (/home/hatch/workspace/BOT-xlate-src/tests/test_loop_silent_death.py:23:0)

// UNIMPLEMENTED: import core.support (/home/hatch/workspace/BOT-xlate-src/tests/test_loop_silent_death.py:24:0)

// UNIMPLEMENTED: import core.support (/home/hatch/workspace/BOT-xlate-src/tests/test_loop_silent_death.py:25:0)

// UNIMPLEMENTED: import core.support.quest (/home/hatch/workspace/BOT-xlate-src/tests/test_loop_silent_death.py:26:0)

// UNIMPLEMENTED: import core.support.sns (/home/hatch/workspace/BOT-xlate-src/tests/test_loop_silent_death.py:27:0)

// UNIMPLEMENTED: import core.vc (/home/hatch/workspace/BOT-xlate-src/tests/test_loop_silent_death.py:28:0)

// UNIMPLEMENTED: import core.vc.radio (/home/hatch/workspace/BOT-xlate-src/tests/test_loop_silent_death.py:29:0)

// UNIMPLEMENTED: import core.vc.globalvc (/home/hatch/workspace/BOT-xlate-src/tests/test_loop_silent_death.py:30:0)

// UNIMPLEMENTED: import tests.test_radio (/home/hatch/workspace/BOT-xlate-src/tests/test_loop_silent_death.py:31:0)

// UNIMPLEMENTED: import tests.test_voice_session (/home/hatch/workspace/BOT-xlate-src/tests/test_loop_silent_death.py:32:0)

// UNIMPLEMENTED: function failing_store: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/tests/test_loop_silent_death.py:35:0)

// UNIMPLEMENTED: class GlobalVCLoopSurvivalTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_loop_silent_death.py:42:0)

// UNIMPLEMENTED: class SnsPollSurvivalTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_loop_silent_death.py:64:0)

// UNIMPLEMENTED: class QuestPollSurvivalTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_loop_silent_death.py:78:0)

// UNIMPLEMENTED: class RadioSupervisorSurvivalTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_loop_silent_death.py:94:0)

// UNIMPLEMENTED: class WorldBoxDiscordLoopSurvivalTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_loop_silent_death.py:130:0)

fn main() {
    sys.path
        .insert(0, os.path.join(os.path.dirname(__file__), ".."));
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
