//! 四目並べ（7列×6行）の純粋ロジックと簡易 CPU。
//!
//! CPU は脅威検出（勝ち手 > 相手の勝ち手阻止）を先に行い、残りは深さ4の
//! ミニマックス（中央重視の評価）で選ぶ。決定的（同点は列番号の小さい順）。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/game/connect4/connect4.py:7:0)

const CENTER_ORDER: (i64, i64, i64, i64, i64, i64, i64) = (3, 2, 4, 1, 5, 0, 6);

// UNIMPLEMENTED: function new_board: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/core/game/connect4/connect4.py:14:0)

fn opponent(player: String) -> String {
    if player == RED {
        YELLOW
    } else {
        RED
    }
}

// UNIMPLEMENTED: function drop_row: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/connect4/connect4.py:22:0)

// UNIMPLEMENTED: function legal_moves: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/connect4/connect4.py:30:0)

// UNIMPLEMENTED: function drop: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/connect4/connect4.py:34:0)

// UNIMPLEMENTED: function is_win_at: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/connect4/connect4.py:42:0)

// UNIMPLEMENTED: function winner: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/connect4/connect4.py:56:0)

// UNIMPLEMENTED: function is_full: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/connect4/connect4.py:65:0)

// UNIMPLEMENTED: function _window_score: parameter `window` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/connect4/connect4.py:69:0)

// UNIMPLEMENTED: function _evaluate: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/connect4/connect4.py:86:0)

// UNIMPLEMENTED: function _minimax: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/connect4/connect4.py:108:0)

// UNIMPLEMENTED: function choose_ai_move: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/connect4/connect4.py:140:0)

fn main() {
    (COLS, ROWS) = (7, 6);
    (EMPTY, RED, YELLOW) = (".", "🔴", "🟡");
}
