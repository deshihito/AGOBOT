//! 数独（9×9）の生成・検証ロジック。
//!
//! 完成盤面をランダムに作り、唯一解を保ちながら穴を開ける。難易度は
//! 開けるマス数の目標で調整する（かんたん36／ふつう44／むずかしい50。
//! 唯一解チェックで目標に届かない場合は届いたところまでで確定する）。
//! 一意性チェックは解の数え上げ（2つ見つけたら打ち切り）で行う。
//! デイリーは日付文字列をシードにした決定的生成で、全員が同じ問題になる。

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `hashlib` has no Rust mapping (core/game/sudoku/sudoku.py:12:0)

// import random (mapped)

pub const SIZE: i64 = 9;

pub const DIFFICULTIES: &[(&str, (&str, i64))] = &[
    ("easy", ("かんたん", 36)),
    ("normal", ("ふつう", 44)),
    ("hard", ("むずかしい", 50)),
    ("daily", ("デイリー（ふつう）", 44)),
];

// UNIMPLEMENTED: function `_candidates` has unannotated parameter(s): grid, r, c (core/game/sudoku/sudoku.py:24:0)

// UNIMPLEMENTED: function `_find_empty_mrv` has unannotated parameter(s): grid (core/game/sudoku/sudoku.py:31:0)

// UNIMPLEMENTED: function `count_solutions` has unannotated parameter(s): grid (core/game/sudoku/sudoku.py:45:0)

// UNIMPLEMENTED: function `solve` has unannotated parameter(s): grid (core/game/sudoku/sudoku.py:68:0)

// UNIMPLEMENTED: function `_full_solution` has unannotated parameter(s): rng (core/game/sudoku/sudoku.py:87:0)

// UNIMPLEMENTED: function `generate` has unannotated parameter(s): rng (core/game/sudoku/sudoku.py:108:0)

pub fn daily_seed(date_key: String) -> i64 {
    int(
        hashlib
            .sha256(format!("sudoku-daily:{}", date_key).encode())
            .hexdigest()[todo!("UNIMPLEMENTED: expression Slice is not supported in v1")],
        16,
    )
}

// UNIMPLEMENTED: return type of `daily_puzzle` cannot be determined uniquely from its return statements (core/game/sudoku/sudoku.py:132:0)

// UNIMPLEMENTED: function `is_complete_and_valid` has unannotated parameter(s): board (core/game/sudoku/sudoku.py:136:0)

// UNIMPLEMENTED: function `board_text` has unannotated parameter(s): board, givens (core/game/sudoku/sudoku.py:152:0)

fn main() {}
