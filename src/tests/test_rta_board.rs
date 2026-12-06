//! RtaBoardView（boardNotify RTA 統合ボード）のテスト。Discord には接続しない。
//!
//! - ランキングは全サービス一括の統合表示（サービス切替セレクトは無い）
//! - 最速/最遅とスコープはトグルボタン
//! - 切替で状態が変わり、BumpRta.build_rta_board が新しい状態で呼ばれる
//! - 「自分」スコープは押した人の記録として読み直す

use std::collections::HashMap;

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_rta_board.py:12:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_rta_board.py:13:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_rta_board.py:15:0)

// UNIMPLEMENTED: function make_view: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_rta_board.py:25:0)

// UNIMPLEMENTED: function make_interaction: parameter `user_id` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_rta_board.py:36:0)

// UNIMPLEMENTED: class RtaBoardStructureTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_rta_board.py:48:0)

// UNIMPLEMENTED: class RtaBoardSwitchTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_rta_board.py:72:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    for (_name, _value) in HashMap::from([
        ("BOT_API_BASE_URL", "http://127.0.0.1:8787"),
        ("BOT_API_KEY", "dummy-key"),
    ])
    .as_object()
    .unwrap()
    .iter()
    {
        os.environ.setdefault(_name, _value);
    }
    unittest::main();
}
