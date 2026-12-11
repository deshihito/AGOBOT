//! 将棋の駒が外部素材なしの自前描画になっていることのテスト。Discord には接続しない。
//!
//! - 全種別×成り×先後で駒画像が描ける（透明だけの画像にならない）
//! - 後手の成駒は赤文字、後手の駒は180°回っている
//! - 盤面レンダリングが従来どおり PNG を返す

use std::collections::HashMap;

// import os (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_shogi_self_drawn.py:11:0)

// import pathlib (mapped)

// UNIMPLEMENTED: project import `core.game.shogi.cog` has unresolved symbol(s): ShogiRenderer, _draw_piece (tests/test_shogi_self_drawn.py:21:0)

pub use crate::core::game::shogi::shogi_engine::Piece;
pub use crate::core::game::shogi::shogi_engine::ShogiGame;
// UNIMPLEMENTED: project import `core.game.shogi.shogi_engine` has unresolved symbol(s): Color, PieceType (tests/test_shogi_self_drawn.py:22:0)

// UNIMPLEMENTED: function `_opaque_count` has unannotated parameter(s): img (tests/test_shogi_self_drawn.py:25:0)

// UNIMPLEMENTED: function `_has_red` has unannotated parameter(s): img (tests/test_shogi_self_drawn.py:30:0)

// UNIMPLEMENTED: class SelfDrawnPieceTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_shogi_self_drawn.py:39:0)

pub fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1 as usize];
    if !sys.path.contains(&format!("{}", ROOT)) {
        {
            let _ = 0;
            let _ = format!("{}", ROOT);
        };
    }
    for (_name, _value) in HashMap::from([
        ("BOT_API_BASE_URL".to_string(), "http://127.0.0.1:8787"),
        ("BOT_API_KEY".to_string(), "dummy-key"),
    ])
    .as_object()
    .unwrap()
    .iter()
    {
        {
            let __k = _name.to_string();
            let __d = _value.to_string();
            match std::env::var(&__k) {
                Ok(__v) => __v,
                Err(_) => {
                    std::env::set_var(&__k, &__d);
                    __d
                }
            }
        };
    }
    unittest.main();
}
