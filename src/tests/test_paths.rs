//! core/paths.py (パス解決の基底) と、移行した各モジュールの定数が
//! 同じ実パスを指すことを確認する。再構成でモジュールを動かしても
//! アセット・フォント・保存先がずれないための回帰テスト。

// import os (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_paths.py:7:0)

// import pathlib (mapped)

// project import `core` resolved via crate::

// UNIMPLEMENTED: class PathsBaseTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_paths.py:17:0)

// UNIMPLEMENTED: class MigratedModulesTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_paths.py:39:0)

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
