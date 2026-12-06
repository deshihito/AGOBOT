//! おみくじのテスト。
//!
//! Discord に接続せず、次を確認する：
//! - 運勢の重み（合計100・境界の割り当て）
//! - 文面プールの網羅（全12ランク×和歌/総合/10項目）と吉凶の矛盾がないこと
//! - 日次固定（同日は同一結果・日付が変われば再抽選）
//! - トリガ条件（ja ギルドのみ・Bot/Webhook/DM では発動しない・クールダウン）
//! - 画像生成（想定サイズで生成できる・空でない）
//! - /general へのジャンル/アクション登録

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/tests/test_omikuji.py:12:0)

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_omikuji.py:15:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_omikuji.py:16:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_omikuji.py:17:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_omikuji.py:18:0)

// UNIMPLEMENTED: import PIL (/home/hatch/workspace/BOT-xlate-src/tests/test_omikuji.py:24:0)

// UNIMPLEMENTED: import core.general.omikuji (/home/hatch/workspace/BOT-xlate-src/tests/test_omikuji.py:26:0)

// UNIMPLEMENTED: import core.general.omikuji (/home/hatch/workspace/BOT-xlate-src/tests/test_omikuji.py:27:0)

// UNIMPLEMENTED: import core.general.omikuji.store (/home/hatch/workspace/BOT-xlate-src/tests/test_omikuji.py:28:0)

// UNIMPLEMENTED: class _FixedRoll: field `roll` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_omikuji.py:31:0)

// UNIMPLEMENTED: class RankWeightsTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_omikuji.py:42:0)

// UNIMPLEMENTED: class PoolCoverageTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_omikuji.py:62:0)

// UNIMPLEMENTED: class DailyFixTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_omikuji.py:106:0)

// UNIMPLEMENTED: class UnlimitedUserTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_omikuji.py:148:0)

// UNIMPLEMENTED: class RenderTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_omikuji.py:195:0)

// UNIMPLEMENTED: function _fake_message: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_omikuji.py:237:0)

// UNIMPLEMENTED: class TriggerTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_omikuji.py:254:0)

// UNIMPLEMENTED: class PanelTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_omikuji.py:333:0)

// UNIMPLEMENTED: class FormatWeightsTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_omikuji.py:397:0)

// UNIMPLEMENTED: class FormatStorageTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_omikuji.py:474:0)

// UNIMPLEMENTED: class FormatDailyFixTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_omikuji.py:510:0)

// UNIMPLEMENTED: class RenderFormatTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_omikuji.py:538:0)

// UNIMPLEMENTED: class RenderGamingTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_omikuji.py:572:0)

// UNIMPLEMENTED: class RegistryTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_omikuji.py:611:0)

fn main() {
    let mut ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)));
    if !sys.path.contains(&ROOT) {
        sys.path.insert(0, ROOT);
    }
    unittest::main();
}
