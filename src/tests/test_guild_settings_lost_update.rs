//! GuildSettings.update が古い写しで Web ダッシュボードの保存を巻き戻さないことのテスト。
//!
//! X-01（lost update）: Bot 側のメモリ上の写しは最大で再読込間隔（60秒）ぶん古い。
//! その写しを丸ごと書き戻すと、その間に Web が保存した変更が静かに消える。
//! update は保存直前に最新を読み直し、変更分だけを重ねるので消えないことを確認する。

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `copy` has no Rust mapping (tests/test_guild_settings_lost_update.py:9:0)

// import os (mapped)

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_guild_settings_lost_update.py:13:0)

// UNIMPLEMENTED: project import `core.support.guild_settings` has unresolved symbol(s): GuildSettings (tests/test_guild_settings_lost_update.py:19:0)

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (tests/test_guild_settings_lost_update.py:20:0)

// UNIMPLEMENTED: project import `tests.fake_kv_supabase` has unresolved symbol(s): FakeKVSupabase (tests/test_guild_settings_lost_update.py:21:0)

// UNIMPLEMENTED: class FakeKV: field `remote` has no usable type annotation (from the __init__ parameter) (tests/test_guild_settings_lost_update.py:24:0)

// UNIMPLEMENTED: class LostUpdateTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_guild_settings_lost_update.py:49:0)

// UNIMPLEMENTED: class LoadOneTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_guild_settings_lost_update.py:111:0)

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
