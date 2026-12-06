//! core/general/market/worldbox_bridge.py（WorldBox 取引所の橋渡し）のテスト。
//!
//! - オプの検証（parse_market_op）
//! - スナップショットの形（build_snapshot）
//! - poll_once の適用フロー（fake KV + fake 実行系）: done / failed /
//!   claim の不一致では適用しない / 古い processing は中断として failed
//! - MarketStore.apply_convert の保存則（プール＋保有＝総量）

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/tests/test_worldbox_market_bridge.py:10:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_worldbox_market_bridge.py:12:0)

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_worldbox_market_bridge.py:14:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_worldbox_market_bridge.py:15:0)

// UNIMPLEMENTED: import core.general.market (/home/hatch/workspace/BOT-xlate-src/tests/test_worldbox_market_bridge.py:22:0)

// UNIMPLEMENTED: import core.general.market (/home/hatch/workspace/BOT-xlate-src/tests/test_worldbox_market_bridge.py:23:0)

// UNIMPLEMENTED: class ParseMarketOpTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_worldbox_market_bridge.py:26:0)

// UNIMPLEMENTED: class FakeKV: field `records` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_worldbox_market_bridge.py:65:0)

// UNIMPLEMENTED: function make_bridge: parameter `kv` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_worldbox_market_bridge.py:79:0)

// UNIMPLEMENTED: class PollOnceTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_worldbox_market_bridge.py:99:0)

// UNIMPLEMENTED: class SnapshotAndConvertTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_worldbox_market_bridge.py:156:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    unittest::main();
}
