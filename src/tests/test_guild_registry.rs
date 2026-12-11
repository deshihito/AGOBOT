//! GuildRegistry（Web ダッシュボードの導入判定に使うサーバー一覧）のテスト。

// from __future__ import annotations (compile-time only)

// import os (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_guild_registry.py:6:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_guild_registry.py:7:0)

// UNIMPLEMENTED: project import `core.support.guild_registry` has unresolved symbol(s): GuildRegistry (tests/test_guild_registry.py:13:0)

// UNIMPLEMENTED: class FakeKV: field `rows` has no usable type annotation (from the __init__ parameter) (tests/test_guild_registry.py:16:0)

// UNIMPLEMENTED: function `fake_guild` has unannotated parameter(s): guild_id, name, member_count (tests/test_guild_registry.py:34:0)

// UNIMPLEMENTED: class _ChannelType: field `value` has no usable type annotation (from the __init__ parameter) (tests/test_guild_registry.py:38:0)

// UNIMPLEMENTED: function `rich_guild` has unannotated parameter(s): guild_id (tests/test_guild_registry.py:43:0)

// UNIMPLEMENTED: class GuildRegistryTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_guild_registry.py:58:0)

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
