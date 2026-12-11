//! core/general/workshop/craft.py（合成レシピ・即時合成）と委託加工の重み付けのテスト。
//!
//! 見るもの: レシピ定義の整合（参照アイテムが全て実在、重みが正、入力ペアの
//! 重複なし）、隠しレシピが一覧に出ず合成はできること、チェーンの最終
//! 到達点（アゴコア）が上位素材同士からしか生まれないこと、合成の保存則
//! （素材不足で無変更、同素材2個の扱い、消費と成果物の対応）、シード固定で
//! 結果がテーブルの範囲内に収まること、委託加工のレア重み倍率が効くこと。

// from __future__ import annotations (compile-time only)

// import random (mapped)

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_craft.py:14:0)

// import pathlib (mapped)

// project import `core.general.workshop` resolved via crate::

// project import `core.general.items` resolved via crate::

// UNIMPLEMENTED: function `_store` has unannotated parameter(s): rng (tests/test_craft.py:21:0)

// UNIMPLEMENTED: class RecipeDefinitionTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_craft.py:25:0)

// UNIMPLEMENTED: class ExecuteCraftTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_craft.py:85:0)

// UNIMPLEMENTED: class _FixedRandom: inheritance from random.Random is not supported in v1 (tests/test_craft.py:147:0)

// UNIMPLEMENTED: class CommissionBoostTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_craft.py:158:0)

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
