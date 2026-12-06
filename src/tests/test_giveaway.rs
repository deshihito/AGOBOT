//! 抽選（cogs/giveaway.py）のテスト。Supabase は使わず、一時フォルダの bot_kv.json にだけ書く。

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_giveaway.py:2:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/tests/test_giveaway.py:4:0)

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_giveaway.py:6:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_giveaway.py:7:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_giveaway.py:8:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_giveaway.py:10:0)

// UNIMPLEMENTED: import game_fakes (/home/hatch/workspace/BOT-xlate-src/tests/test_giveaway.py:17:0)

// UNIMPLEMENTED: import core.game.giveaway.cog (/home/hatch/workspace/BOT-xlate-src/tests/test_giveaway.py:18:0)

// UNIMPLEMENTED: import cogs.general (/home/hatch/workspace/BOT-xlate-src/tests/test_giveaway.py:19:0)

// UNIMPLEMENTED: import core.support.storage (/home/hatch/workspace/BOT-xlate-src/tests/test_giveaway.py:20:0)

// UNIMPLEMENTED: class FakeWallet: field `balances` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_giveaway.py:23:0)

// UNIMPLEMENTED: function member: parameter `uid` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_giveaway.py:39:0)

// UNIMPLEMENTED: class Base: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_giveaway.py:44:0)

// UNIMPLEMENTED: class EntryTest: inheritance from Base is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_giveaway.py:69:0)

// UNIMPLEMENTED: class DrawTest: inheritance from Base is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_giveaway.py:107:0)

// UNIMPLEMENTED: class PersistenceTest: inheritance from Base is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_giveaway.py:150:0)

// UNIMPLEMENTED: class UiTest: inheritance from Base is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_giveaway.py:180:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    for p in (ROOT.clone(), ROOT / "tests") {
        if !sys.path.contains(&(p.to_string())) {
            sys.path.insert(0, (p.to_string()));
        }
    }
    unittest::main();
}
