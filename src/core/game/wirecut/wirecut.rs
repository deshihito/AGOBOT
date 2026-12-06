//! 「爆弾処理班」（Bomb Busters 系の協力推理ゲーム）の純ロジック。
//!
//! ルール（AGO版 v1・原典からの適応は実装ログ参照）:
//! - 数字ワイヤー（1〜12・各4枚）と赤ワイヤー（爆弾）を全員に配る。
//!   各自のラックは数字が小さい順に並ぶ（赤ワイヤーの位置だけは分からない）。
//!   自分のタイルは自分だけが見える。他人のタイルは枚数と位置だけが公開。
//! - 手番の人は、他人のタイル1枚について「○番だ」と宣言し、自分の同じ数字の
//!   タイルと対でカットする。当たれば両方カット、外せばミス（ヒューズ減）。
//! - 情報トークン（1人2個）を使うと、他人のタイル1枚の偶奇（または赤）を公開できる。
//! - 赤ワイヤーを宣言で触るか、ヒューズが尽きたら失敗。
//!   数字ワイヤーを全部カットできれば成功。

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/wirecut/wirecut.py:14:0)

const COPIES: i64 = 4;

const RED: i64 = 0;

const MAX_MISS: i64 = 4;

const INFO_TOKENS: i64 = 2;

// UNIMPLEMENTED: class WireCutGame: field `players` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/wirecut/wirecut.py:23:0)

fn main() {
    let mut NUMBERS = tuple((1..13));
}
