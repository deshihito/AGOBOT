//! 五目並べ（15×15）の純粋ロジックと脅威検出ベースの簡易 CPU。
//!
//! CPU の選点は決定的: ① 自分の五連完成 > ② 相手の五連阻止 >
//! ③ パターン評価（連の長さと両端の空き）で攻撃＋防御を最大化するマス。
//! 同点は中央に近い順→座標順で選ぶ。

// from __future__ import annotations (compile-time only)

pub const SIZE: i64 = 15;

pub fn __data_DIRECTIONS() -> &'static ((i64, i64), (i64, i64), (i64, i64), (i64, i64)) {
    static DATA: std::sync::OnceLock<((i64, i64), (i64, i64), (i64, i64), (i64, i64))> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| ((0, 1), (1, 0), (1, 1), (1, -1)))
}

// UNIMPLEMENTED: return type of `new_board` cannot be determined uniquely from its return statements (core/game/gomoku/gomoku.py:15:0)

pub fn opponent(player: String) -> String {
    if player == BLACK {
        WHITE
    } else {
        BLACK
    }
}

// UNIMPLEMENTED: function `_in` has unannotated parameter(s): r, c (core/game/gomoku/gomoku.py:23:0)

// UNIMPLEMENTED: function `line_run` has unannotated parameter(s): board, player, r, c, dr, dc (core/game/gomoku/gomoku.py:27:0)

// UNIMPLEMENTED: function `is_win_at` has unannotated parameter(s): board, player, r, c (core/game/gomoku/gomoku.py:38:0)

// UNIMPLEMENTED: function `winner` has unannotated parameter(s): board (core/game/gomoku/gomoku.py:50:0)

// UNIMPLEMENTED: function `legal_moves` has unannotated parameter(s): board (core/game/gomoku/gomoku.py:59:0)

// UNIMPLEMENTED: function `is_full` has unannotated parameter(s): board (core/game/gomoku/gomoku.py:63:0)

// UNIMPLEMENTED: function `_pattern_score` has unannotated parameter(s): board, player, r, c (core/game/gomoku/gomoku.py:67:0)

// UNIMPLEMENTED: function `candidates` has unannotated parameter(s): board (core/game/gomoku/gomoku.py:91:0)

// UNIMPLEMENTED: function `choose_ai_move` has unannotated parameter(s): board (core/game/gomoku/gomoku.py:106:0)

pub fn main() {
    let (mut EMPTY, mut BLACK, mut WHITE) = (".".to_string(), "●".to_string(), "○".to_string());
}
