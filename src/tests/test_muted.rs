//! ミュート（core/support/muted/cog.py）のテスト（ミュート解除ループと、再起動しても残る保存）。Supabase は偽物、ファイルは一時フォルダにだけ書く。

// import asyncio (mapped)

// import os (mapped)

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_muted.py:7:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_muted.py:8:0)

// import datetime (mapped)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_muted.py:11:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_muted.py:17:0)

// project import `core.support.muted` resolved via crate::

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (tests/test_muted.py:20:0)

pub use crate::tests::fake_kv_supabase::missing_table_error;
// UNIMPLEMENTED: project import `tests.fake_kv_supabase` has unresolved symbol(s): FakeKVSupabase (tests/test_muted.py:21:0)

// UNIMPLEMENTED: class FakeMember: field `roles` has no usable type annotation (from the __init__ parameter) (tests/test_muted.py:26:0)

// UNIMPLEMENTED: class FakeGuild: field `id` has no usable type annotation (from the __init__ parameter) (tests/test_muted.py:43:0)

// UNIMPLEMENTED: class FakeBot: field `guilds` has no usable type annotation (from the __init__ parameter) (tests/test_muted.py:59:0)

// UNIMPLEMENTED: class Base: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_muted.py:75:0)

// UNIMPLEMENTED: class LoopTest: inheritance from Base is not supported in v1 (tests/test_muted.py:98:0)

// UNIMPLEMENTED: class PersistenceTest: inheritance from Base is not supported in v1 (tests/test_muted.py:157:0)

pub fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1 as usize];
    if !sys.path.contains(&format!("{}", ROOT)) {
        {
            let _ = 0;
            let _ = format!("{}", ROOT);
        };
    }
    let mut NOW = datetime(2026, 10, 12, 3, 0);
    unittest.main();
}
