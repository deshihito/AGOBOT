//! 31ゲーム（カウントゲーム）の純粋ロジック。
//!
//! 順番に 1〜3 個ずつ数字を数え進める。自分の番で「31」を口にした人が脱落し、
//! カウントは 0 から仕切り直す。最後の 1 人が勝者。
//! 2 人のときは、31 を言った相手ではない方がそのまま勝者になる。

// from __future__ import annotations (compile-time only)

pub const TARGET: i64 = 31;

pub const MAX_STEP: i64 = 3;

// UNIMPLEMENTED: class ThirtyOneGame: field `players` has no usable type annotation (from the __init__ parameter) (core/game/thirtyone/thirtyone.py:14:0)

fn main() {}
