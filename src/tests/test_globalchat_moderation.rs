//! グローバルチャットの荒らし対策のテスト。Supabase は使わず、一時フォルダの bot_kv.json にだけ書く。

// import os (mapped)

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_globalchat_moderation.py:5:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_globalchat_moderation.py:6:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_globalchat_moderation.py:8:0)

// project import `core.support.globalchat` resolved via crate::

// project import `core.support` resolved via crate::

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (tests/test_globalchat_moderation.py:16:0)

// project import `core.support.globalchat` resolved via crate::

// UNIMPLEMENTED: class NormalizeTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_globalchat_moderation.py:20:0)

// UNIMPLEMENTED: class RateLimiterTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_globalchat_moderation.py:36:0)

// UNIMPLEMENTED: class FakeChannel: field `hook` has no usable type annotation (from the __init__ parameter) (tests/test_globalchat_moderation.py:71:0)

// UNIMPLEMENTED: function `guild` has unannotated parameter(s): gid (tests/test_globalchat_moderation.py:83:0)

// UNIMPLEMENTED: class CogTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_globalchat_moderation.py:87:0)

pub fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1 as usize];
    if !sys.path.contains(&format!("{}", ROOT)) {
        {
            let _ = 0;
            let _ = format!("{}", ROOT);
        };
    }
}
