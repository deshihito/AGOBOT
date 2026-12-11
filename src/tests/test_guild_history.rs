//! 導入履歴（guild_history）と直近導入数の集計のテスト。

// from __future__ import annotations (compile-time only)

// import datetime (mapped)

// import os (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_guild_history.py:7:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_guild_history.py:8:0)

// UNIMPLEMENTED: project import `core.support.guild_registry` has unresolved symbol(s): GuildRegistry, count_recent_joins (tests/test_guild_history.py:14:0)

// UNIMPLEMENTED: class FakeKV: field `rows` has no usable type annotation (from the __init__ parameter) (tests/test_guild_history.py:17:0)

// UNIMPLEMENTED: function `fake_guild` has unannotated parameter(s): guild_id, name, member_count (tests/test_guild_history.py:33:0)

// UNIMPLEMENTED: class GuildHistoryTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_guild_history.py:37:0)

// UNIMPLEMENTED: class CountRecentJoinsTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_guild_history.py:71:0)

pub fn main() {
    let mut ROOT = std::path::Path::new(
        &std::path::Path::new(&os.path.abspath(std::path::PathBuf::from(file!())))
            .parent()
            .map(|__s| __s.to_string_lossy().into_owned())
            .unwrap_or_default(),
    )
    .parent()
    .map(|__s| __s.to_string_lossy().into_owned())
    .unwrap_or_default();
    if !sys.path.contains(&ROOT) {
        sys.path.insert(0, ROOT);
    }
    unittest.main();
}
