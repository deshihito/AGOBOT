// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_roles_export.py:4:0)

// UNIMPLEMENTED: import export_jinrou_roles (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_roles_export.py:10:0)

// UNIMPLEMENTED: class JinrouRolesExportTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_jinrou_roles_export.py:13:0)

fn main() {
    let mut ROOT = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
        .parent()
        .unwrap()
        .to_path_buf();
    sys.path.insert(0, (ROOT.join("scripts").to_string()));
    unittest::main();
}
