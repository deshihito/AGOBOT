//! Tests for the welcome image card (feature gap #1).

// from __future__ import annotations (compile-time only)

// import io (mapped)

// import os (mapped)

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_server_assist_welcome_image.py:8:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_server_assist_welcome_image.py:9:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_server_assist_welcome_image.py:11:0)

// project import `core.support` resolved via crate::

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (tests/test_server_assist_welcome_image.py:18:0)

// project import `core.support.server_assist.features` resolved via crate::

// UNIMPLEMENTED: project import `tests.fake_kv_supabase` has unresolved symbol(s): FakeKVSupabase (tests/test_server_assist_welcome_image.py:20:0)

// UNIMPLEMENTED: project import `tests.test_server_assist` has unresolved symbol(s): FakeChannel, FakeGuild, FakeMember (tests/test_server_assist_welcome_image.py:21:0)

// UNIMPLEMENTED: class WelcomeImageSettingsTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_server_assist_welcome_image.py:24:0)

// UNIMPLEMENTED: class WelcomeCardRenderTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_server_assist_welcome_image.py:78:0)

// UNIMPLEMENTED: class WelcomeCardFontTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_server_assist_welcome_image.py:95:0)

// UNIMPLEMENTED: return type of `_app_command_channel` cannot be determined uniquely from its return statements (tests/test_server_assist_welcome_image.py:176:0)

// UNIMPLEMENTED: class WelcomeChannelSelectTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_server_assist_welcome_image.py:186:0)

// UNIMPLEMENTED: class WelcomeSendLoggingTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_server_assist_welcome_image.py:269:0)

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
