//! Tests for embed builder extensions: image/fields/templates (feature gap #7).

// from __future__ import annotations (compile-time only)

// import os (mapped)

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_server_assist_embed_ext.py:7:0)

// project import `core.support` resolved via crate::

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (tests/test_server_assist_embed_ext.py:14:0)

// project import `core.support.server_assist.features` resolved via crate::

// UNIMPLEMENTED: project import `tests.fake_kv_supabase` has unresolved symbol(s): FakeKVSupabase (tests/test_server_assist_embed_ext.py:16:0)

// UNIMPLEMENTED: class ParseExtraTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_server_assist_embed_ext.py:19:0)

// UNIMPLEMENTED: class BuildEmbedTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_server_assist_embed_ext.py:39:0)

// UNIMPLEMENTED: class TemplateSettingsTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_server_assist_embed_ext.py:64:0)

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
