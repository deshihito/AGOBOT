//! 編成ガチャ＋キャラ収集のテスト（2026-11-06、残移植 Phase E）。
//!
//! - キャストは人狼の HELP_ROLES 全30役職（名前・陣営・説明が一致）
//! - 抽選: 段階の重みで引け、10連は R 以上が1体確定
//! - かぶりはコインに自動変換され、所持数は増えない
//! - コレクションと編成（最大3体・所持のみ）の永続化
//! - 支払いは wallet CAS、残高不足は引けない、逮捕中は引けない

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import random (mapped)

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_gacha.py:15:0)

// import pathlib (mapped)

// project import `core.game.gacha` resolved via crate::

// project import `core.game.hub` resolved via crate::

// project import `cogs` resolved via crate::

// UNIMPLEMENTED: class CastTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_gacha.py:25:0)

// UNIMPLEMENTED: class RollTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_gacha.py:54:0)

// UNIMPLEMENTED: class StoreTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_gacha.py:68:0)

// UNIMPLEMENTED: class _Wallet: field `balances` has no usable type annotation (from the __init__ parameter) (tests/test_gacha.py:91:0)

// UNIMPLEMENTED: class _Bot: field `_wallet` has no usable type annotation (from the __init__ parameter) (tests/test_gacha.py:113:0)

// UNIMPLEMENTED: class _FixedRandom: inheritance from random.Random is not supported in v1 (tests/test_gacha.py:121:0)

// UNIMPLEMENTED: class PullTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_gacha.py:135:0)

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
