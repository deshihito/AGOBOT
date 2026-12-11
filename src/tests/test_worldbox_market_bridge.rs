//! core/general/market/worldbox_bridge.py（WorldBox 取引所の橋渡し）のテスト。
//!
//! - オプの検証（parse_market_op）
//! - スナップショットの形（build_snapshot）
//! - poll_once の適用フロー（fake KV + fake 実行系）: done / failed /
//!   claim の不一致では適用しない / 古い processing は中断として failed
//! - MarketStore.apply_convert の保存則（プール＋保有＝総量）

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_worldbox_market_bridge.py:15:0)

// import pathlib (mapped)

// project import `core.general.market` resolved via crate::

// project import `core.general.market` resolved via crate::

// UNIMPLEMENTED: class ParseMarketOpTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_worldbox_market_bridge.py:26:0)

// UNIMPLEMENTED: class FakeKV: field `records` has no usable type annotation (from the __init__ parameter) (tests/test_worldbox_market_bridge.py:65:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_worldbox_market_bridge.py:79:0)

// UNIMPLEMENTED: class PollOnceTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_worldbox_market_bridge.py:99:0)

// UNIMPLEMENTED: class SnapshotAndConvertTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_worldbox_market_bridge.py:156:0)

pub fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1 as usize];
    if !sys.path.contains(&format!("{}", ROOT)) {
        {
            let _ = 0;
            let _ = format!("{}", ROOT);
        };
    }
    unittest.main();
}
