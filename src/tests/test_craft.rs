//! core/general/workshop/craft.py（合成レシピ・即時合成）と委託加工の重み付けのテスト。
//!
//! 見るもの: レシピ定義の整合（参照アイテムが全て実在、重みが正、入力ペアの
//! 重複なし）、隠しレシピが一覧に出ず合成はできること、チェーンの最終
//! 到達点（アゴコア）が上位素材同士からしか生まれないこと、合成の保存則
//! （素材不足で無変更、同素材2個の扱い、消費と成果物の対応）、シード固定で
//! 結果がテーブルの範囲内に収まること、委託加工のレア重み倍率が効くこと。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/tests/test_craft.py:9:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/tests/test_craft.py:11:0)

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_craft.py:13:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_craft.py:14:0)

// UNIMPLEMENTED: import core.general.workshop (/home/hatch/workspace/BOT-xlate-src/tests/test_craft.py:19:0)

// UNIMPLEMENTED: import core.general.items (/home/hatch/workspace/BOT-xlate-src/tests/test_craft.py:20:0)

// UNIMPLEMENTED: function _store: parameter `rng` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_craft.py:21:0)

// UNIMPLEMENTED: class RecipeDefinitionTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_craft.py:25:0)

// UNIMPLEMENTED: class ExecuteCraftTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_craft.py:85:0)

// UNIMPLEMENTED: class _FixedRandom: inheritance from random.Random is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_craft.py:147:0)

// UNIMPLEMENTED: class CommissionBoostTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_craft.py:158:0)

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
