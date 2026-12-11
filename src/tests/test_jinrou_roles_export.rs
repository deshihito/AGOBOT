use std::path::PathBuf;

// import json (mapped)

// import re (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_jinrou_roles_export.py:4:0)

// import pathlib (mapped)

pub fn __data_ROOT() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
    })
}

// UNIMPLEMENTED: import `export_jinrou_roles` has no Rust mapping (tests/test_jinrou_roles_export.py:10:0)

// UNIMPLEMENTED: class JinrouRolesExportTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_jinrou_roles_export.py:13:0)

pub fn main() {
    {
        let _ = 0;
        let _ = __data_ROOT().join("scripts").to_string_lossy().into_owned();
    };
    unittest.main();
}
