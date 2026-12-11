//! ビンゴのカードと進行ロジック（Discord 非依存）。
//!
//! カードは 5×5（中央はフリースポット）。列ごとに数字の範囲が決まる
//! 古典的な 75 球ビンゴ。抽選は全 75 球をシャッフルした順に行い、
//! 全て引けば必ずどこかのラインが揃う。

// import random (mapped)

pub const COLUMN_RANGES: &[(i64, i64)] = &[(1, 15), (16, 30), (31, 45), (46, 60), (61, 75)];

pub const SIZE: i64 = 5;

// UNIMPLEMENTED: class BingoCard: field `grid` has no usable type annotation (from the __init__ parameter) (core/game/bingo/bingo.py:14:0)

// UNIMPLEMENTED: class BingoSession: field `cards` has no usable type annotation (from the __init__ parameter) (core/game/bingo/bingo.py:65:0)

pub fn format_card(card: BingoCard) -> String {
    let mut rows: Vec<String> = Vec::new();
    for r in 0..SIZE {
        let mut cells: Vec<String> = Vec::new();
        for c in 0..SIZE {
            let mut value = card.grid[r as usize][c as usize];
            if value.is_none() {
                cells.push(" ★ ".to_string());
            } else if card.marked[r as usize][c as usize] {
                cells.push(todo!(
                    "UNIMPLEMENTED: f-string format specifiers are not supported in v1"
                ));
            } else {
                cells.push(todo!(
                    "UNIMPLEMENTED: f-string format specifiers are not supported in v1"
                ));
            }
        }
        rows.push(cells.join(" "));
    }
    rows.join("\n")
}

fn main() {}
