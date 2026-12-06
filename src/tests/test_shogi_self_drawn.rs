//! 将棋の駒が外部素材なしの自前描画になっていることのテスト。Discord には接続しない。
//!
//! - 全種別×成り×先後で駒画像が描ける（透明だけの画像にならない）
//! - 後手の成駒は赤文字、後手の駒は180°回っている
//! - 盤面レンダリングが従来どおり PNG を返す

use std::collections::HashMap;

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_shogi_self_drawn.py:11:0)

// UNIMPLEMENTED: import core.game.shogi.cog (/home/hatch/workspace/BOT-xlate-src/tests/test_shogi_self_drawn.py:21:0)

// UNIMPLEMENTED: import core.game.shogi.shogi_engine (/home/hatch/workspace/BOT-xlate-src/tests/test_shogi_self_drawn.py:22:0)

// UNIMPLEMENTED: function _opaque_count: parameter `img` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_shogi_self_drawn.py:25:0)

// UNIMPLEMENTED: function _has_red: parameter `img` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_shogi_self_drawn.py:30:0)

// UNIMPLEMENTED: class SelfDrawnPieceTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_shogi_self_drawn.py:39:0)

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
