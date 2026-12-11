//! 「アゴ遺跡の秘宝」（Incan Gold / Diamant 系チキンレース）の純ロジック。
//!
//! 構成は原典準拠を目安にした自作デッキ:
//! - 宝石カード15枚: 1,2,3,4,5,5,7,7,9,11,11,13,14,15,17（合計124）
//! - 危険カード5種×3枚=15枚: 落石/毒蛇/大蜘蛛/炎/ミイラ（テーマは汎用の遺跡表現）
//! - 秘宝（アーティファクト）: ラウンドごとに1枚だけデッキに入る（値 5,5,8,10,12）
//!
//! 進行:
//! - カードを1枚めくる。宝石なら中にいる全員で等分し、端数は道に残る。
//! - 危険は同種2枚目でバースト: 中にいる全員、そのラウンドの所持宝石を全て失い、
//!   その危険カードはゲームから除かれる。
//! - 秘宝は道に置かれる。各ステップの公開後に全員が「進む/帰る」を同時選択:
//!   帰る人は所持宝石を確定し、道の端数を帰る人で等分。1人だけ帰った場合は
//!   道の秘宝も全て獲得する。
//! - 5ラウンド行い、確定宝石の合計が多い人の勝ち。

// import random (mapped)

pub const TREASURES: &[i64] = &[1, 2, 3, 4, 5, 5, 7, 7, 9, 11, 11, 13, 14, 15, 17];

pub const HAZARDS: &[&str] = &["落石", "毒蛇", "大蜘蛛", "炎", "ミイラ"];

pub const HAZARD_COPIES: i64 = 3;

pub const ARTIFACT_VALUES: &[i64] = &[5, 5, 8, 10, 12];

pub const TOTAL_ROUNDS: i64 = 5;

// UNIMPLEMENTED: function `build_deck` has unannotated parameter(s): rng (core/game/ruins/ruins.py:27:0)

// UNIMPLEMENTED: class RuinsGame: field `players` has no usable type annotation (from the __init__ parameter) (core/game/ruins/ruins.py:36:0)

fn main() {}
