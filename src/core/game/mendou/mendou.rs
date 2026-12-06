//! 「めんどうパス」（Cockroach Poker 系の押し付け合いブラフゲーム）の純ロジック。
//!
//! ルール（AGO版）: 害虫カードを「めんどうな用事」カードに読み替えた。
//! - 用事カード8種×各4枚の山から、1人5枚ずつだけ配る（残りは使わない）。
//!   配り切る旧仕様だと1ゲームが長くなりすぎたための短縮（レビュー対応
//!   2026-11-06）。負け条件（同じ用事4枚）・種×4枚の構造は維持する。
//! - 手番の人は手札1枚を裏向きで相手に渡し、「これは『○○』だ」と宣言する
//!   （宣言は嘘でもよい）。
//! - 渡された人は次のどれかを選ぶ:
//!   (a)「本当だと思う」: 宣言が本当なら渡した人が、外れていれば自分が引き取る。
//!   (b)「嘘だと思う」: 宣言が嘘なら渡した人が、本当なら自分が引き取る。
//!   (c)「回す」: 中身を自分だけ見て、まだこのカードを持っていない別の人に
//!       宣言し直して渡す。全員が一度持ったカードは最後の人が引き取るしかない。
//! - 引き取ったカードは表向きで自分の前に置く。同じ用事が4枚溜まった人の負け。
//!   チェーン開始時に手札が無い人も負け。敗者以外は全員勝ち。

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/mendou/mendou.py:18:0)

const KINDS: &[&str] = &[
    "宿題",
    "残業",
    "掃除当番",
    "ゴミ出し",
    "買い出し",
    "プレゼン",
    "修理",
    "洗濯",
];

const COPIES: i64 = 4;

const LOSE_COUNT: i64 = 4;

const DEAL_PER_PLAYER: i64 = 5;

// UNIMPLEMENTED: class MendouGame: field `players` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/mendou/mendou.py:27:0)

fn main() {}
