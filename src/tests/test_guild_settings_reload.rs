//! GuildSettings の再読込（Web ダッシュボードからの書き換えを取り込む）のテスト。

// from __future__ import annotations (compile-time only)

// import os (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_guild_settings_reload.py:6:0)

// UNIMPLEMENTED: project import `core.support.guild_settings` has unresolved symbol(s): GuildSettings (tests/test_guild_settings_reload.py:12:0)

// UNIMPLEMENTED: class FakeKV: field `remote` has no usable type annotation (from the __init__ parameter) (tests/test_guild_settings_reload.py:15:0)

// UNIMPLEMENTED: class ReloadTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_guild_settings_reload.py:39:0)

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
