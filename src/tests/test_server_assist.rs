//! Tests for the unified ProBot-style server assist hub.

// from __future__ import annotations (compile-time only)

// import os (mapped)

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_server_assist.py:7:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_server_assist.py:8:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_server_assist.py:9:0)

// project import `core.support` resolved via crate::

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (tests/test_server_assist.py:16:0)

// UNIMPLEMENTED: project import `core.support.server_assist` has unresolved symbol(s): discover_features, format_template (tests/test_server_assist.py:17:0)

// project import `core.support.server_assist.features` resolved via crate::

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): as_panel_v2 (tests/test_server_assist.py:19:0)

// UNIMPLEMENTED: project import `cogs.support` has unresolved symbol(s): SUPPORT_ACTIONS, SUPPORT_ACTIONS_BY_GENRE, SUPPORT_GENRES, SupportCog (tests/test_server_assist.py:20:0)

// UNIMPLEMENTED: project import `tests.fake_kv_supabase` has unresolved symbol(s): FakeKVSupabase (tests/test_server_assist.py:26:0)

// UNIMPLEMENTED: class FakeChannel: field `id` has no usable type annotation (from the __init__ parameter) (tests/test_server_assist.py:29:0)

// UNIMPLEMENTED: class FakeGuild: field `id` has no usable type annotation (from the __init__ parameter) (tests/test_server_assist.py:40:0)

// UNIMPLEMENTED: class FakeMember: field `guild` has no usable type annotation (from the __init__ parameter) (tests/test_server_assist.py:53:0)

// UNIMPLEMENTED: class ServerAssistSettingsTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_server_assist.py:64:0)

// UNIMPLEMENTED: class ServerAssistPanelTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_server_assist.py:151:0)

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
