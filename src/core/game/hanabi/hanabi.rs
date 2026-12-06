//! 「花火大会」（Hanabi 系の協力カードゲーム）の純ロジック。
//!
//! - 5色×数字1〜5。枚数構成は 1×3, 2×2, 3×2, 4×2, 5×1（色ごとに10枚、計50枚）。
//! - 自分の手札は自分だけ見えない。各カードについて「ヒントで判明した色/数字」だけを
//!   knowledge として保持する（v1: 否定情報＝「この色ではない」等は保持しない簡略化。
//!   判断は実装ログに明記）。
//! - アクション: 出す / 捨てる（ヒント+1） / ヒント（対象者の全該当カードに色か数字を伝える、ヒント-1）。
//! - ミス3回で終了。山札が尽きたら全員あと1手ずつで終了。スコアは完成した花火の合計。

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/hanabi/hanabi.py:11:0)

const COLORS: &[&str] = &["赤", "青", "黄", "緑", "白"];

const COLOR_EMOJI: &[(&str, &str)] = &[
    ("赤", "🟥"),
    ("青", "🟦"),
    ("黄", "🟨"),
    ("緑", "🟩"),
    ("白", "⬜"),
];

const COUNTS: &[(i64, i64)] = &[(1, 3), (2, 2), (3, 2), (4, 2), (5, 1)];

const MAX_HINTS: i64 = 8;

const MAX_FUSE: i64 = 3;

// UNIMPLEMENTED: function build_deck: parameter `rng` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hanabi/hanabi.py:20:0)

fn hand_size(player_count: i64) -> i64 {
    if player_count <= 3 {
        5
    } else {
        4
    }
}

// UNIMPLEMENTED: class HanabiGame: field `players` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/hanabi/hanabi.py:30:0)

fn main() {}
