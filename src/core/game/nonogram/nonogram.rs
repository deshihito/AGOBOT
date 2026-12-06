//! ノノグラム（ピクロス）の絵柄・ヒント計算・盤面状態。
//!
//! 絵柄は同梱のピクセルアート（'#' が正解の塗りマス）。行・列のヒント数字は
//! 絵柄から自動計算する。プレイヤーの盤面は 未定0 / 塗り1 / バツ2 で持つ。
//! クリア判定は「塗りマスの集合が絵柄と一致すること」（バツは不問）。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/game/nonogram/nonogram.py:8:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/nonogram/nonogram.py:10:0)

const PATTERNS: &[(&str, &[(&str, &[&str])])] = &[
    (
        "5x5",
        &[
            ("ハート", &["01110", "11111", "11111", "01110", "00100"]),
            ("星", &["00100", "01110", "11111", "01110", "10101"]),
            ("家", &["00100", "01110", "11111", "01110", "01110"]),
            ("きのこ", &["01110", "11111", "00100", "00100", "01110"]),
            ("魚", &["01100", "11110", "11111", "11110", "01100"]),
            ("矢印", &["00100", "01100", "11111", "01100", "00100"]),
        ],
    ),
    (
        "8x8",
        &[
            (
                "ロケット",
                &[
                    "00011000", "00111100", "00111100", "01111110", "01111110", "00111100",
                    "01011010", "10000001",
                ],
            ),
            (
                "城",
                &[
                    "01010101", "01111110", "01111110", "01111110", "01111110", "01111110",
                    "01011010", "01111110",
                ],
            ),
            (
                "猫",
                &[
                    "01000010", "01100110", "01111110", "01111110", "00111100", "00111100",
                    "01111110", "00000000",
                ],
            ),
            (
                "船",
                &[
                    "00001000", "00001100", "00011110", "00001000", "10001001", "11011111",
                    "01111110", "00111100",
                ],
            ),
            (
                "木",
                &[
                    "00011000", "00111100", "01111110", "11111111", "00111100", "00011000",
                    "00011000", "00111100",
                ],
            ),
            (
                "笑顔",
                &[
                    "00111100", "01111110", "01011010", "01111110", "01111110", "01000010",
                    "00111100", "00000000",
                ],
            ),
        ],
    ),
];

const SIZES: (&str, &str) = ("5x5", "8x8");

// UNIMPLEMENTED: function clues_for: parameter `line` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/nonogram/nonogram.py:39:0)

// UNIMPLEMENTED: class NonogramPuzzle: field `solution` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/nonogram/nonogram.py:53:0)

// UNIMPLEMENTED: class NonogramBoard: field `n` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/nonogram/nonogram.py:70:0)

fn main() {}
