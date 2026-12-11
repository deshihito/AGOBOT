//! 個人オプトアウト設定（される側の拒否）のテスト。
//!
//! - ストア: 既定は全て対象、ユーザー単位の保存/復元、全て戻すと記録削除
//! - パネル: 3トグルの状態表示と、MIQ分が既存 prefs と同じ値を読み書きすること
//! - 執行: コメントガチャの候補除外、今北産業の要約材料除外
//! Discord には接続しない。

use std::collections::HashMap;

// import os (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_optout.py:11:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_optout.py:12:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_optout.py:14:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_optout.py:15:0)

// project import `core.general` resolved via crate::

// UNIMPLEMENTED: class FakeStore: field `data` has no usable type annotation (from the __init__ parameter) (tests/test_optout.py:27:0)

// UNIMPLEMENTED: class StoreTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_optout.py:45:0)

// UNIMPLEMENTED: class PanelTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_optout.py:74:0)

// UNIMPLEMENTED: class RegistryTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_optout.py:122:0)

// UNIMPLEMENTED: class CommentGachaEnforcementTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_optout.py:135:0)

// UNIMPLEMENTED: class ImakitaEnforcementTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_optout.py:151:0)

pub fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1 as usize];
    if !sys.path.contains(&format!("{}", ROOT)) {
        {
            let _ = 0;
            let _ = format!("{}", ROOT);
        };
    }
    for (_name, _value) in HashMap::from([
        ("BOT_API_BASE_URL".to_string(), "http://127.0.0.1:8787"),
        ("BOT_API_KEY".to_string(), "dummy-key"),
    ])
    .as_object()
    .unwrap()
    .iter()
    {
        {
            let __k = _name.to_string();
            let __d = _value.to_string();
            match std::env::var(&__k) {
                Ok(__v) => __v,
                Err(_) => {
                    std::env::set_var(&__k, &__d);
                    __d
                }
            }
        };
    }
    unittest.main();
}
