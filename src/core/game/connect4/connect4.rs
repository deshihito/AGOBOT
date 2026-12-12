//! 四目並べ（7列×6行）の純粋ロジックと簡易 CPU。
//!
//! CPU は脅威検出（勝ち手 > 相手の勝ち手阻止）を先に行い、残りは深さ4の
//! ミニマックス（中央重視の評価）で選ぶ。決定的（同点は列番号の小さい順）。

// from __future__ import annotations (compile-time only)

pub const CENTER_ORDER: (i64, i64, i64, i64, i64, i64, i64) = (3, 2, 4, 1, 5, 0, 6);

// UNIMPLEMENTED: return type of `new_board` cannot be determined uniquely from its return statements (core/game/connect4/connect4.py:14:0)

pub fn opponent(player: String) -> String {
    if player == RED {
        YELLOW
    } else {
        RED
    }
}

// UNIMPLEMENTED: function `drop_row` has unannotated parameter(s): board (core/game/connect4/connect4.py:22:0)

// UNIMPLEMENTED: function `legal_moves` has unannotated parameter(s): board (core/game/connect4/connect4.py:30:0)

// UNIMPLEMENTED: function `drop` has unannotated parameter(s): board (core/game/connect4/connect4.py:34:0)

// UNIMPLEMENTED: function `is_win_at` has unannotated parameter(s): board, player, r, c (core/game/connect4/connect4.py:42:0)

// UNIMPLEMENTED: function `winner` has unannotated parameter(s): board (core/game/connect4/connect4.py:56:0)

// UNIMPLEMENTED: function `is_full` has unannotated parameter(s): board (core/game/connect4/connect4.py:65:0)

// UNIMPLEMENTED: function `_window_score` has unannotated parameter(s): window, player, foe (core/game/connect4/connect4.py:69:0)

// UNIMPLEMENTED: function `_evaluate` has unannotated parameter(s): board, player (core/game/connect4/connect4.py:86:0)

// UNIMPLEMENTED: function `_minimax` has unannotated parameter(s): board, turn, ai, depth, alpha, beta (core/game/connect4/connect4.py:108:0)

// UNIMPLEMENTED: function `choose_ai_move` has unannotated parameter(s): board (core/game/connect4/connect4.py:140:0)

pub fn main() {
    let (mut COLS, mut ROWS) = (7, 6);
    let (mut EMPTY, mut RED, mut YELLOW) = (".".to_string(), "🔴".to_string(), "🟡".to_string());
}
