//! 五目並べ（15×15）の純粋ロジックと脅威検出ベースの簡易 CPU。
//!
//! CPU の選点は決定的: ① 自分の五連完成 > ② 相手の五連阻止 >
//! ③ パターン評価（連の長さと両端の空き）で攻撃＋防御を最大化するマス。
//! 同点は中央に近い順→座標順で選ぶ。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/game/gomoku/gomoku.py:8:0)

const SIZE: i64 = 15;

// UNIMPLEMENTED: function new_board: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/core/game/gomoku/gomoku.py:15:0)

fn opponent(player: String) -> String {
    if player == BLACK {
        WHITE
    } else {
        BLACK
    }
}

// UNIMPLEMENTED: function _in: parameter `r` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/gomoku/gomoku.py:23:0)

// UNIMPLEMENTED: function line_run: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/gomoku/gomoku.py:27:0)

// UNIMPLEMENTED: function is_win_at: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/gomoku/gomoku.py:38:0)

// UNIMPLEMENTED: function winner: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/gomoku/gomoku.py:50:0)

// UNIMPLEMENTED: function legal_moves: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/gomoku/gomoku.py:59:0)

// UNIMPLEMENTED: function is_full: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/gomoku/gomoku.py:63:0)

// UNIMPLEMENTED: function _pattern_score: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/gomoku/gomoku.py:67:0)

// UNIMPLEMENTED: function candidates: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/gomoku/gomoku.py:91:0)

// UNIMPLEMENTED: function choose_ai_move: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/gomoku/gomoku.py:106:0)

fn main() {
    (EMPTY, BLACK, WHITE) = (".", "●", "○");
    let mut DIRECTIONS = ((0, 1), (1, 0), (1, 1), (1, -1));
}
