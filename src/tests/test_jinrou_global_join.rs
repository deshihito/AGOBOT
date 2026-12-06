//! グローバル人狼の合流パネル（GlobalJoinView）のテスト。Discord には接続しない。

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_global_join.py:3:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_global_join.py:5:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_global_join.py:6:0)

// UNIMPLEMENTED: import core.game.jinrou.entry (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_global_join.py:13:0)

struct Chan {}

impl Chan {
    // UNIMPLEMENTED: __init__ parameter `cid` has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_global_join.py:17:4)

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_global_join.py:20:4)
}

// UNIMPLEMENTED: function interaction: parameter `uid` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_global_join.py:24:0)

// UNIMPLEMENTED: class GlobalJoinTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_global_join.py:33:0)

// UNIMPLEMENTED: class GlobalRelayLookupTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_global_join.py:71:0)

// UNIMPLEMENTED: class GlobalNightSilenceTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_global_join.py:89:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    unittest::main();
}
