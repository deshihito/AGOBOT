//! ! に移した持ち主専用コマンド（!d1ping・!check_api）のテスト。

// import asyncio (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_admin_prefix.py:5:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_admin_prefix.py:6:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_admin_prefix.py:8:0)

// project import `core.general.d1_test` resolved via crate::

// project import `core.support.stat` resolved via crate::

// UNIMPLEMENTED: project import `cogs.support` has unresolved symbol(s): ALLOWED_USER_IDS (tests/test_admin_prefix.py:16:0)

// UNIMPLEMENTED: function `ctx` has unannotated parameter(s): author_id (tests/test_admin_prefix.py:21:0)

// UNIMPLEMENTED: class AdminPrefixTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_admin_prefix.py:25:0)

pub fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1 as usize];
    if !sys.path.contains(&format!("{}", ROOT)) {
        {
            let _ = 0;
            let _ = format!("{}", ROOT);
        };
    }
    let mut OWNER = next(iter(ALLOWED_USER_IDS));
    unittest.main();
}
