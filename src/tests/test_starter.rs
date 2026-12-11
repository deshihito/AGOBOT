//! 新規ユーザーのスターター（初期体験の階段）のテスト（2026-11-06、Phase D）。
//!
//! - 受け取りは1回だけ（二重付与しない）、状態は永続化される
//! - 付与に失敗したら受け取り済みにしない（再試行できる）
//! - マネーパネル: 未受け取りのときだけボタンが出る
//! - 残高が少ないときだけ概要に短い導線が1行出る

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_starter.py:13:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `types` has runtime use (SimpleNamespace) and is not erased (tests/test_starter.py:15:0)

// project import `core.general.money_panel` resolved via crate::

// project import `cogs` resolved via crate::

// UNIMPLEMENTED: class StoreTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_starter.py:23:0)

// UNIMPLEMENTED: class _Wallet: field `balances` has no usable type annotation (from the __init__ parameter) (tests/test_starter.py:43:0)

pub struct _ItemStore {}
impl _ItemStore {
    pub fn new() -> Self {
        // UNIMPLEMENTED: annotated assignment target is unsupported (tests/test_starter.py:63:8)
        Self {}
    }
    // UNIMPLEMENTED: function `add` has unannotated parameter(s): user_id, item_id, amount (tests/test_starter.py:65:4)
}

// UNIMPLEMENTED: class _Bot: field `_wallet` has no usable type annotation (from the __init__ parameter) (tests/test_starter.py:69:0)

// UNIMPLEMENTED: class ClaimTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_starter.py:82:0)

// UNIMPLEMENTED: class PanelTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_starter.py:124:0)

pub fn main() {
    {
        let _ = 0;
        let _ = format!(
            "{}",
            std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
        );
    };
    unittest.main();
}
