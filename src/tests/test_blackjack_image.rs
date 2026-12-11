//! ブラックジャック盤面画像（core/game/gambling/blackjack_image.py と
//! GamblingCog 側の盤面表示）のテスト。
//!
//! 見るもの: 値モデルと一致する合計表示、伏せ札の情報マスク（隠れた
//! ディーラーカードが画像へ一切影響しないこと）、スート割り当ての
//! 安定性、精算表示、そして描画失敗時にテキスト表示へフォールバック
//! してゲームが止まらないこと。

use std::collections::HashMap;

use serde_json::Value;

// from __future__ import annotations (compile-time only)

// import io (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_blackjack_image.py:13:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `PIL` has no Rust mapping (tests/test_blackjack_image.py:18:0)

// project import `core.game.gambling` resolved via crate::

pub use crate::core::game::gambling::gambling::calc_total;

// UNIMPLEMENTED: class RankAndSuitTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_blackjack_image.py:24:0)

// UNIMPLEMENTED: class TotalConsistencyTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_blackjack_image.py:41:0)

// UNIMPLEMENTED: class DeltaFormatTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_blackjack_image.py:66:0)

pub fn _render(overrides: HashMap<String, Value>) -> Vec<u8> {
    let mut kwargs = serde_json::Value::Object(
        vec![
            ("player_hand".to_string(), serde_json::json!(vec![7, 10])),
            ("dealer_hand".to_string(), serde_json::json!(vec![5, 9])),
            ("dealer_hidden".to_string(), serde_json::json!(true)),
            ("bet".to_string(), serde_json::json!(700)),
            ("player_name".to_string(), serde_json::json!("テスト")),
            ("user_id".to_string(), serde_json::json!(123)),
            ("avatar_bytes".to_string(), serde_json::json!(())),
            ("outcome".to_string(), serde_json::json!(())),
            ("delta".to_string(), serde_json::json!(())),
        ]
        .into_iter()
        .collect(),
    );
    kwargs.update(overrides);
    todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature")
}

// UNIMPLEMENTED: class RenderTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_blackjack_image.py:82:0)

// UNIMPLEMENTED: class _FakeStore: field `_session` has no usable type annotation (from the __init__ parameter) (tests/test_blackjack_image.py:119:0)

// UNIMPLEMENTED: class _FakeCog: field `store` has no usable type annotation (from the __init__ parameter) (tests/test_blackjack_image.py:127:0)

// UNIMPLEMENTED: function `_session` has unannotated parameter(s): player, dealer, bet (tests/test_blackjack_image.py:138:0)

// UNIMPLEMENTED: class BlackjackViewBoardTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_blackjack_image.py:143:0)

pub fn main() {
    {
        let _ = 0;
        let _ = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .to_string_lossy()
            .into_owned();
    };
    unittest.main();
}
