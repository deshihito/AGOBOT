//! core/support/storage.py（Supabase の bot_kv と、ローカル JSON への切り替え）のテスト。ファイルは一時フォルダにだけ書く。

// import json (mapped)

// import os (mapped)

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_storage.py:7:0)

// import asyncio (mapped)

// import pathlib (mapped)

pub use crate::core::support::storage::is_missing_table;
// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (tests/test_storage.py:15:0)

pub use crate::tests::fake_kv_supabase::missing_table_error;
// UNIMPLEMENTED: project import `tests.fake_kv_supabase` has unresolved symbol(s): APIError, FakeKVSupabase (tests/test_storage.py:16:0)

// UNIMPLEMENTED: class Base: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_storage.py:19:0)

// UNIMPLEMENTED: class RemoteTest: inheritance from Base is not supported in v1 (tests/test_storage.py:33:0)

// UNIMPLEMENTED: class FallbackTest: inheritance from Base is not supported in v1 (tests/test_storage.py:184:0)

// UNIMPLEMENTED: class RemoteOnlyTest: inheritance from Base is not supported in v1 (tests/test_storage.py:232:0)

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
