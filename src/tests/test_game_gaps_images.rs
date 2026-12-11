//! game-gaps（2026-11-08）: 残存ギャップ分の盤面/集計レンダラの検証。
//!
//! - 各レンダラの決定性（同じ入力→同じバイト列）
//! - コードネーム共有盤面の秘匿（未開示セルの種類が共有用セルに現れない）
//! - 星か爆弾かの行データは伏せディスクの「枚数」だけを受け、中身を持たない

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_game_gaps_images.py:8:0)

// project import `core.game.hub` resolved via crate::

pub fn _words() -> Vec<String> {
    (0..25)
        .collect::<Vec<i64>>()
        .into_iter()
        .map(|i| format!("word{}", i))
        .collect::<Vec<_>>()
}

pub fn _key() -> Vec<String> {
    vec!["red".to_string()] * 9
        + vec!["blue".to_string()] * 8
        + vec!["neutral".to_string()] * 7
        + vec!["assassin".to_string()]
}

// UNIMPLEMENTED: class TestCodenamesPrivacy: inheritance from unittest.TestCase is not supported in v1 (tests/test_game_gaps_images.py:21:0)

// UNIMPLEMENTED: class TestRenderersDeterministic: inheritance from unittest.TestCase is not supported in v1 (tests/test_game_gaps_images.py:48:0)

// UNIMPLEMENTED: class TestHoshiBoardPrivacy: inheritance from unittest.TestCase is not supported in v1 (tests/test_game_gaps_images.py:74:0)

pub fn main() {
    unittest.main();
}
