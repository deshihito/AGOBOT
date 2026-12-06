//! ミュート（core/support/muted/cog.py）のテスト（ミュート解除ループと、再起動しても残る保存）。Supabase は偽物、ファイルは一時フォルダにだけ書く。

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_muted.py:3:0)

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_muted.py:6:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_muted.py:7:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_muted.py:8:0)

// UNIMPLEMENTED: import datetime (/home/hatch/workspace/BOT-xlate-src/tests/test_muted.py:9:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_muted.py:11:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_muted.py:17:0)

// UNIMPLEMENTED: import core.support.muted (/home/hatch/workspace/BOT-xlate-src/tests/test_muted.py:19:0)

// UNIMPLEMENTED: import core.support.storage (/home/hatch/workspace/BOT-xlate-src/tests/test_muted.py:20:0)

// UNIMPLEMENTED: import tests.fake_kv_supabase (/home/hatch/workspace/BOT-xlate-src/tests/test_muted.py:21:0)

// UNIMPLEMENTED: class FakeMember: field `roles` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_muted.py:26:0)

// UNIMPLEMENTED: class FakeGuild: field `id` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_muted.py:43:0)

// UNIMPLEMENTED: class FakeBot: field `guilds` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_muted.py:59:0)

// UNIMPLEMENTED: class Base: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_muted.py:75:0)

// UNIMPLEMENTED: class LoopTest: inheritance from Base is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_muted.py:98:0)

// UNIMPLEMENTED: class PersistenceTest: inheritance from Base is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_muted.py:157:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    let mut NOW = datetime(2026, 10, 12, 3, 0);
    unittest::main();
}
