//! ぬるぽRTAのテスト（2026-11-10）。Discord には接続しない。
//!
//! - ｶﾞｯ/ぬるぽ の検知（NFKC 正規化・5文字制限・60秒窓）
//! - ペアリング（FIFO・自演防止・チャンネル分離・失効）
//! - ペア単位の最速/最遅集計と local/global/me ボード
//! - 記録時の公開 embed（プレーン名・順位・新記録）

use std::collections::HashMap;

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_nurupo_rta.py:12:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_nurupo_rta.py:13:0)

// UNIMPLEMENTED: import datetime (/home/hatch/workspace/BOT-xlate-src/tests/test_nurupo_rta.py:14:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_nurupo_rta.py:16:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_nurupo_rta.py:17:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_nurupo_rta.py:26:0)

// UNIMPLEMENTED: import core.game.nurupo_rta (/home/hatch/workspace/BOT-xlate-src/tests/test_nurupo_rta.py:28:0)

// UNIMPLEMENTED: import core.game.nurupo_rta.cog (/home/hatch/workspace/BOT-xlate-src/tests/test_nurupo_rta.py:29:0)

// UNIMPLEMENTED: class FakeStore: field `_by_guild` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_nurupo_rta.py:38:0)

// UNIMPLEMENTED: function use_store: parameter `case` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_nurupo_rta.py:65:0)

// UNIMPLEMENTED: class DetectionTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_nurupo_rta.py:72:0)

// UNIMPLEMENTED: class PairingTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_nurupo_rta.py:105:0)

// UNIMPLEMENTED: class PairAggregationTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_nurupo_rta.py:156:0)

// UNIMPLEMENTED: function make_channel: parameter `channel_id` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_nurupo_rta.py:201:0)

// UNIMPLEMENTED: function make_message: parameter `user_id` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_nurupo_rta.py:205:0)

// UNIMPLEMENTED: class OnMessageTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_nurupo_rta.py:216:0)

// UNIMPLEMENTED: class BoardTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_nurupo_rta.py:344:0)

// UNIMPLEMENTED: class BoardViewTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_nurupo_rta.py:404:0)

// UNIMPLEMENTED: class RegistrationTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_nurupo_rta.py:446:0)

// UNIMPLEMENTED: class NurupoBoardDispatchTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_nurupo_rta.py:463:0)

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
    let mut SECTION = nurupo_mod.SECTION;
    let mut BASE = datetime(2026, 11, 10, 12, 0, 0);
    unittest::main();
}
