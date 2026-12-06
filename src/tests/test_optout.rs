//! 個人オプトアウト設定（される側の拒否）のテスト。
//!
//! - ストア: 既定は全て対象、ユーザー単位の保存/復元、全て戻すと記録削除
//! - パネル: 3トグルの状態表示と、MIQ分が既存 prefs と同じ値を読み書きすること
//! - 執行: コメントガチャの候補除外、今北産業の要約材料除外
//! Discord には接続しない。

use std::collections::HashMap;

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_optout.py:11:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_optout.py:12:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_optout.py:14:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_optout.py:15:0)

// UNIMPLEMENTED: import core.general (/home/hatch/workspace/BOT-xlate-src/tests/test_optout.py:24:0)

// UNIMPLEMENTED: class FakeStore: field `data` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_optout.py:27:0)

// UNIMPLEMENTED: class StoreTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_optout.py:45:0)

// UNIMPLEMENTED: class PanelTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_optout.py:74:0)

// UNIMPLEMENTED: class RegistryTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_optout.py:122:0)

// UNIMPLEMENTED: class CommentGachaEnforcementTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_optout.py:135:0)

// UNIMPLEMENTED: class ImakitaEnforcementTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_optout.py:151:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    for (_name, _value) in HashMap::from([
        ("BOT_API_BASE_URL", "http://127.0.0.1:8787"),
        ("BOT_API_KEY", "dummy-key"),
    ])
    .as_object()
    .unwrap()
    .iter()
    {
        os.environ.setdefault(_name, _value);
    }
    unittest::main();
}
