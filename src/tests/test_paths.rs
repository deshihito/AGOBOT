//! core/paths.py (パス解決の基底) と、移行した各モジュールの定数が
//! 同じ実パスを指すことを確認する。再構成でモジュールを動かしても
//! アセット・フォント・保存先がずれないための回帰テスト。

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_paths.py:7:0)

// UNIMPLEMENTED: import core (/home/hatch/workspace/BOT-xlate-src/tests/test_paths.py:14:0)

// UNIMPLEMENTED: class PathsBaseTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_paths.py:17:0)

// UNIMPLEMENTED: class MigratedModulesTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_paths.py:39:0)

fn main() {
    let mut ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)));
    if !sys.path.contains(&ROOT) {
        sys.path.insert(0, ROOT);
    }
    unittest::main();
}
