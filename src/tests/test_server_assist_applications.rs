//! Tests for the staff application form.

// from __future__ import annotations (compile-time only)

// import os (mapped)

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_server_assist_applications.py:7:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_server_assist_applications.py:8:0)

// import asyncio (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_server_assist_applications.py:10:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_server_assist_applications.py:16:0)

// project import `core.support` resolved via crate::

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (tests/test_server_assist_applications.py:19:0)

// UNIMPLEMENTED: project import `core.support.server_assist` has unresolved symbol(s): discover_features (tests/test_server_assist_applications.py:20:0)

// project import `core.support.server_assist.features` resolved via crate::

// UNIMPLEMENTED: project import `tests.fake_kv_supabase` has unresolved symbol(s): FakeKVSupabase (tests/test_server_assist_applications.py:22:0)

// UNIMPLEMENTED: class FakeUser: field `id` has no usable type annotation (from the __init__ parameter) (tests/test_server_assist_applications.py:25:0)

// UNIMPLEMENTED: class FakeMessage: field `id` has no usable type annotation (from the __init__ parameter) (tests/test_server_assist_applications.py:36:0)

// UNIMPLEMENTED: class FakeChannel: field `id` has no usable type annotation (from the __init__ parameter) (tests/test_server_assist_applications.py:42:0)

// UNIMPLEMENTED: class FakeGuild: field `id` has no usable type annotation (from the __init__ parameter) (tests/test_server_assist_applications.py:54:0)

// UNIMPLEMENTED: class ApplicationSettingsTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_server_assist_applications.py:71:0)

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
