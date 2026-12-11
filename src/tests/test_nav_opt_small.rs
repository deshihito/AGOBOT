//! 導線最適化 小変更群（S1/S2/S5/S8/S10/S11）の固定テスト。

// import os (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_nav_opt_small.py:4:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_nav_opt_small.py:9:0)

// UNIMPLEMENTED: class VoiceGuidanceTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_nav_opt_small.py:14:0)

// UNIMPLEMENTED: class GameHubEmbedTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_nav_opt_small.py:30:0)

// UNIMPLEMENTED: class QuickDeadEndTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_nav_opt_small.py:43:0)

// UNIMPLEMENTED: class GameGenreDescriptionTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_nav_opt_small.py:54:0)

// UNIMPLEMENTED: class RootPanelTimeoutTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_nav_opt_small.py:64:0)

// UNIMPLEMENTED: class ContextMenuNameTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_nav_opt_small.py:73:0)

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
    unittest.main();
}
