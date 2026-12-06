//! 逮捕時間の帯変更（30分〜1時間）と脱獄のテスト（2026-11-06）。
//!
//! - 逮捕時間の定数が 30〜60 分の帯に収まっていること
//! - 脱獄: 成功で即時釈放、失敗で +10 分（通算 60 分キャップ）、
//!   10 分間隔のクールダウン、試行状態の永続化
//! - マネーパネル: 脱獄ボタンは逮捕中のときだけ出ること、逮捕中でない
//!   ユーザーは脱獄できないこと

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/tests/test_prison_jailbreak.py:9:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_prison_jailbreak.py:11:0)

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_prison_jailbreak.py:13:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_prison_jailbreak.py:14:0)

// UNIMPLEMENTED: import datetime (/home/hatch/workspace/BOT-xlate-src/tests/test_prison_jailbreak.py:15:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_prison_jailbreak.py:17:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/tests/test_prison_jailbreak.py:21:0)

// UNIMPLEMENTED: import core.general.items.items (/home/hatch/workspace/BOT-xlate-src/tests/test_prison_jailbreak.py:22:0)

// UNIMPLEMENTED: class _ScriptedRandom: field `_values` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_prison_jailbreak.py:27:0)

// UNIMPLEMENTED: function _store: parameter `tmp` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_prison_jailbreak.py:37:0)

// UNIMPLEMENTED: class PrisonDurationBandTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_prison_jailbreak.py:42:0)

// UNIMPLEMENTED: class JailbreakStoreTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_prison_jailbreak.py:58:0)

// UNIMPLEMENTED: class _FakeBot: field `_circulation` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_prison_jailbreak.py:143:0)

// UNIMPLEMENTED: class JailbreakPanelTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_prison_jailbreak.py:151:0)

fn main() {
    sys.path.insert(
        0,
        (std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf()
            .parent()
            .unwrap()
            .to_path_buf()
            .to_string()),
    );
    let mut T0 = datetime(2026, 11, 6, 12, 0);
    unittest::main();
}
