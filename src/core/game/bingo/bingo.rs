//! ビンゴのカードと進行ロジック（Discord 非依存）。
//!
//! カードは 5×5（中央はフリースポット）。列ごとに数字の範囲が決まる
//! 古典的な 75 球ビンゴ。抽選は全 75 球をシャッフルした順に行い、
//! 全て引けば必ずどこかのラインが揃う。

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/bingo/bingo.py:8:0)

const COLUMN_RANGES: &[(i64, i64)] = &[(1, 15), (16, 30), (31, 45), (46, 60), (61, 75)];

const SIZE: i64 = 5;

// UNIMPLEMENTED: class BingoCard: field `grid` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/bingo/bingo.py:14:0)

// UNIMPLEMENTED: class BingoSession: field `cards` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/bingo/bingo.py:65:0)

fn format_card(card: BingoCard) -> String {
    "カードをコードブロック用のテキストにする（マーク済みは [ ] で囲む）。";
    let mut rows = vec![];
    for r in 0..SIZE {
        let mut cells = vec![];
        for c in 0..SIZE {
            let mut value = card.grid[(r) as usize][(c) as usize];
            if value == () {
                cells.push(" ★ ".to_string());
            } else if card.marked[(r) as usize][(c) as usize] {
                cells.push(unimplemented!());
            } else {
                cells.push(unimplemented!());
            }
        }
        rows.push(cells.join(" "));
    }
    rows.join("\n")
}

fn main() {}
