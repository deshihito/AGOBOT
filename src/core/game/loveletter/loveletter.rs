//! ラブレター型カードゲーム（AGO オリジナル名称）の純粋ロジック。
//!
//! アゴ姫へ手紙を届ける宮廷が舞台。カードは全て AGO オリジナルの名前で、
//! 構成（16枚）と効果の型だけを古典的な小箱ゲームに倣う。
//!
//! - 1 門番（×5）: 相手の手札を当てる。当たれば相手は脱落
//! - 2 密偵（×2）: 相手の手札を見る
//! - 3 騎士（×2）: 相手と手札を見せ合い、数字の小さい方が脱落
//! - 4 侍女（×2）: 次の自分の番まで、他人のカードの対象にならない
//! - 5 道化（×2）: 指名した相手（自分も可）の手札を捨てさせ、1枚引かせる
//! - 6 王子（×2）: 指名した相手と手札を交換する
//! - 7 女伯爵（×1）: 道化か王子を手札に持っている間は必ず出さなければならない
//! - 8 アゴ姫（×1）: 捨てたら脱落
//!
//! ラウンド制で、先に規定数の「届いた手紙」（トークン）を集めた人が勝ち。
//! 規定数は人数で変わる（2人: 3、3人: 2、4人: 2）。最大6ラウンドで打ち切り、
//! その場合はトークン数→最終ラウンド勝者の順で決める。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/game/loveletter/loveletter.py:20:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/loveletter/loveletter.py:22:0)

const CARD_INFO: &[(i64, (&str, i64, &str))] = &[
    (1, ("門番", 5, "相手の手札（門番以外）を当てると相手が脱落")),
    (2, ("密偵", 2, "相手の手札を見る")),
    (3, ("騎士", 2, "相手と手札を見せ合い、小さい方が脱落")),
    (4, ("侍女", 2, "次の自分の番まで対象にならない")),
    (
        5,
        ("道化", 2, "相手（自分可）の手札を捨てさせ、1枚引かせる"),
    ),
    (6, ("王子", 1, "相手と手札を交換する")),
    (7, ("女伯爵", 1, "道化か王子を持っている間は必ず出す")),
    (8, ("アゴ姫", 1, "捨てたら脱落")),
];

const TARGET_TOKENS: &[(i64, i64)] = &[(2, 3), (3, 2), (4, 2)];

const MAX_ROUNDS: i64 = 6;

fn card_name(rank: i64) -> String {
    CARD_INFO
        .iter()
        .find(|(k, _)| *k == rank)
        .map(|(_, v)| *v)
        .unwrap()[0]
}

// UNIMPLEMENTED: function build_deck: parameter `rng` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/loveletter/loveletter.py:44:0)

// UNIMPLEMENTED: class LoveLetterGame: field `players` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/loveletter/loveletter.py:50:0)

fn main() {
    let mut NEEDS_TARGET = unimplemented!();
    let mut SELF_TARGET_OK = unimplemented!();
}
