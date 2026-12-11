//! core/general/market/market.py（アゴトークン市場）と /general への登録のテスト。
//!
//! 見るもの: レートエンジンが暴走しないこと（決定論的シード）、clamp／バンド／
//! サーキットブレーカー、手数料と取引上限、プールの保存則
//! （トークン総量不変・コインはプール経由のみ）、保存と読み戻し、
//! 参照系に副作用がないこと、レジストリへの登録と AI tools の対象外化。

// from __future__ import annotations (compile-time only)

// import random (mapped)

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_market.py:13:0)

// import datetime (mapped)

// import pathlib (mapped)

// project import `core.general` resolved via crate::

// project import `core.general.market` resolved via crate::

// UNIMPLEMENTED: class _QuietRandom: inheritance from random.Random is not supported in v1 (tests/test_market.py:21:0)

// UNIMPLEMENTED: function `_store` has unannotated parameter(s): rng (tests/test_market.py:37:0)

// UNIMPLEMENTED: class RateEngineTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_market.py:41:0)

// UNIMPLEMENTED: class TradeTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_market.py:108:0)

// UNIMPLEMENTED: class ChartMathTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_market.py:193:0)

// UNIMPLEMENTED: class RegistryTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_market.py:211:0)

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
