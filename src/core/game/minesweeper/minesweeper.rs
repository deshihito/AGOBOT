//! マインスイーパーの盤面ロジック（Discord 非依存）。
//!
//! 地雷は最初のマスを開いた時点で、そのマスと周囲を避けて配置する
//! （初回クリックで即爆発しない古典的な仕様）。
//!
//! 盤面画像化タスク（2026-11-06）でサイズを難易度ごとに可変にした。
//! 従来の3難易度（easy/normal/hard = 5列×4行）はベストタイム記録の
//! キー互換のためサイズ・地雷数を一切変えず、大盤面は新キー
//! （wide/expert）として追加している。COLS/ROWS は従来サイズの定数として
//! 互換のために残す。

use std::collections::HashMap;

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/minesweeper/minesweeper.py:13:0)

const COLS: i64 = 5;

const ROWS: i64 = 4;

// UNIMPLEMENTED: class MinesweeperBoard: field `rng` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/minesweeper/minesweeper.py:28:0)

fn main() {
    let mut DIFFICULTIES = HashMap::from([
        ("easy", ("かんたん", 4, ROWS, COLS)),
        ("normal", ("ふつう", 6, ROWS, COLS)),
        ("hard", ("むずかしい", 8, ROWS, COLS)),
        ("wide", ("ひろびろ", 10, 9, 9)),
        ("expert", ("エキスパート", 35, 12, 16)),
    ]);
}
