//! game-gaps（2026-11-08）: 残存ギャップ分の盤面/集計レンダラの検証。
//!
//! - 各レンダラの決定性（同じ入力→同じバイト列）
//! - コードネーム共有盤面の秘匿（未開示セルの種類が共有用セルに現れない）
//! - 星か爆弾かの行データは伏せディスクの「枚数」だけを受け、中身を持たない

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_game_gaps_images.py:8:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/tests/test_game_gaps_images.py:10:0)

fn _words() -> Vec<String> {
    (0..25).iter().map(|i| format!("word{}", *i)).collect()
}

fn _key() -> Vec<String> {
    vec!["red"] * 9 + vec!["blue"] * 8 + vec!["neutral"] * 7 + vec!["assassin"]
}

// UNIMPLEMENTED: class TestCodenamesPrivacy: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_game_gaps_images.py:21:0)

// UNIMPLEMENTED: class TestRenderersDeterministic: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_game_gaps_images.py:48:0)

// UNIMPLEMENTED: class TestHoshiBoardPrivacy: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_game_gaps_images.py:74:0)

fn main() {
    unittest::main();
}
