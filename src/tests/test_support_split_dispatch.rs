//! 機能数再編（support 55→81）の dispatch・preset・互換の固定テスト。

// import sys (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_support_split_dispatch.py:4:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_support_split_dispatch.py:5:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_support_split_dispatch.py:7:0)

// UNIMPLEMENTED: project import `cogs.support` has unresolved symbol(s): SUPPORT_ACTIONS, SUPPORT_ACTIONS_BY_GENRE, SUPPORT_GENRES, SupportCog (tests/test_support_split_dispatch.py:13:0)

// UNIMPLEMENTED: return type of `make_interaction` cannot be determined uniquely from its return statements (tests/test_support_split_dispatch.py:30:0)

// UNIMPLEMENTED: function `make_cog` has unannotated parameter(s): cogs (tests/test_support_split_dispatch.py:46:0)

// UNIMPLEMENTED: class RegistryShapeTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_support_split_dispatch.py:51:0)

// UNIMPLEMENTED: class DispatchTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_support_split_dispatch.py:81:0)

// UNIMPLEMENTED: class PresetUnitTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_support_split_dispatch.py:200:0)

pub fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1 as usize];
    if !sys.path.contains(&format!("{}", ROOT)) {
        sys.path.insert(0, format!("{}", ROOT));
    }
    let mut NEW_VALUES = todo!("UNIMPLEMENTED: expression Set is not supported in v1");
    let mut REMOVED_VALUES = todo!("UNIMPLEMENTED: expression Set is not supported in v1");
    unittest.main();
}
