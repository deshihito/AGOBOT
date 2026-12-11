//! 2048（ソロ・スコアアタック）の純粋ロジック。
//!
//! 4×4 の盤を上下左右にスライドさせ、同じ数字同士を合体させる。
//! 移動のたびに空きマスへ 2（90%）か 4（10%）が 1 つ現れる。
//! 2048 タイルに到達しても続行でき、動けなくなったらゲームオーバー。

// from __future__ import annotations (compile-time only)

// import random (mapped)

pub const SIZE: i64 = 4;

pub const DIRECTIONS: (&str, &str, &str, &str) = ("up", "down", "left", "right");

// UNIMPLEMENTED: function `_merge_line` has unannotated parameter(s): line (core/game/game2048/game2048.py:16:0)

// UNIMPLEMENTED: class Game2048: field `rng` has no usable type annotation (from the __init__ parameter) (core/game/game2048/game2048.py:35:0)

fn main() {}
