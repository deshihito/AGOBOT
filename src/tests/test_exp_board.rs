//! EXPランキング再構築（対話型ボード/個人カード/活動ボード）の検証。
//!
//! - 集計: 軸別ソート・全体合算・ページング境界・ライバル計算
//! - 描画: 盤面/カードが所定サイズの PNG を返し、アバター欠落でも落ちない
//! - 活動ボード: フェイクデータで各軸トップの抽出

use std::collections::HashMap;

use serde_json::Value;

// import io (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_exp_board.py:9:0)

// UNIMPLEMENTED: import `PIL` has no Rust mapping (tests/test_exp_board.py:11:0)

// project import `core.general.exp` resolved via crate::

pub fn sample_data() -> Value {
    serde_json::json!({ "100": serde_json::json!({ "1": HashMap::from([("chat_exp".to_string(), 5000), ("vc_exp".to_string(), 3000)]), "2": HashMap::from([("chat_exp".to_string(), 4000), ("vc_exp".to_string(), 4500)]), "3": HashMap::from([("chat_exp".to_string(), 100), ("vc_exp".to_string(), 50)]) }), "200": serde_json::json!({ "1": HashMap::from([("chat_exp".to_string(), 700), ("vc_exp".to_string(), 100)]), "4": HashMap::from([("chat_exp".to_string(), 9999), ("vc_exp".to_string(), 1)]) }) })
}

// UNIMPLEMENTED: class AggregationTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_exp_board.py:30:0)

// UNIMPLEMENTED: class PaginateTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_exp_board.py:66:0)

// UNIMPLEMENTED: class RivalTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_exp_board.py:89:0)

// UNIMPLEMENTED: class RenderTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_exp_board.py:119:0)

// UNIMPLEMENTED: class ActivityExtractionTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_exp_board.py:170:0)

// UNIMPLEMENTED: class RankingViewWiringTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_exp_board.py:204:0)

pub fn main() {
    unittest.main();
}
