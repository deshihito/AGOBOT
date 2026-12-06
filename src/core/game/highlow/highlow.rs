//! ハイ＆ロー（ソロ・ストリーク型）の純粋ロジック。
//!
//! 山札（52枚）から1枚を見せ、次のカードが「高い」か「低い」かを当て続ける。
//! 連続正解（ストリーク）がスコア。同点（同じ数字）は外れにせず、その札を
//! 今のカードにして「続ける／ここでやめる」を選べる引き分け扱いにする
//! （2026-11-07 仕様変更。以前は同点=外れだった）。賭け要素は無く、記録は
//! core/game/hub/game_records.py の highlow 区分に残す。

use std::collections::HashMap;

fn __get_or(v: &serde_json::Value, k: &str, default: serde_json::Value) -> serde_json::Value {
    v.get(k).cloned().unwrap_or(default)
}
fn __str_of(v: &serde_json::Value) -> String {
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
}

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/game/highlow/highlow.py:10:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/highlow/highlow.py:12:0)

const SUITS: (&str, &str, &str, &str) = ("♠", "♥", "♦", "♣");

fn rank_label(rank: i64) -> String {
    __str_of(&__get_or(
        &HashMap::from([(11, "J"), (12, "Q"), (13, "K"), (14, "A")]),
        rank,
        (rank.to_string()),
    ))
}

// UNIMPLEMENTED: function card_label: parameter `card` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/highlow/highlow.py:22:0)

// UNIMPLEMENTED: function new_deck: parameter `rng` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/highlow/highlow.py:27:0)

// UNIMPLEMENTED: class HighLowGame: field `rng` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/highlow/highlow.py:33:0)

fn main() {
    let mut RANKS = (2..15);
}
