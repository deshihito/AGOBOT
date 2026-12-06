//! 新規ユーザーのスターター（初期体験の階段）のテスト（2026-11-06、Phase D）。
//!
//! - 受け取りは1回だけ（二重付与しない）、状態は永続化される
//! - 付与に失敗したら受け取り済みにしない（再試行できる）
//! - マネーパネル: 未受け取りのときだけボタンが出る
//! - 残高が少ないときだけ概要に短い導線が1行出る

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/tests/test_starter.py:8:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_starter.py:10:0)

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_starter.py:12:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_starter.py:13:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_starter.py:15:0)

// UNIMPLEMENTED: import core.general.money_panel (/home/hatch/workspace/BOT-xlate-src/tests/test_starter.py:19:0)

// UNIMPLEMENTED: import cogs (/home/hatch/workspace/BOT-xlate-src/tests/test_starter.py:20:0)

// UNIMPLEMENTED: class StoreTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_starter.py:23:0)

// UNIMPLEMENTED: class _Wallet: field `balances` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_starter.py:43:0)

struct _ItemStore {}

impl _ItemStore {
    fn new() -> Self {
        Self {}
    }

    // UNIMPLEMENTED: function add: parameter `user_id` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_starter.py:65:4)
}

// UNIMPLEMENTED: class _Bot: field `_wallet` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_starter.py:69:0)

// UNIMPLEMENTED: class ClaimTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_starter.py:82:0)

// UNIMPLEMENTED: class PanelTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_starter.py:124:0)

fn main() {
    sys.path.insert(
        0,
        (std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf()
            .parent()
            .unwrap()
            .to_path_buf()
            .to_string()),
    );
    unittest::main();
}
