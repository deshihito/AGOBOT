// import json (mapped)

// import re (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_jinrou_roles_export.py:4:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `export_jinrou_roles` has no Rust mapping (tests/test_jinrou_roles_export.py:10:0)

// UNIMPLEMENTED: class JinrouRolesExportTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_jinrou_roles_export.py:13:0)

pub fn main() {
    let mut ROOT = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap_or(std::path::Path::new(""))
        .to_path_buf()
        .parent()
        .unwrap_or(std::path::Path::new(""))
        .to_path_buf();
    {
        let _ = 0;
        let _ = ROOT.join("scripts").to_string_lossy().into_owned();
    };
    unittest.main();
}
