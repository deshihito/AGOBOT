//! ブラックジャックの盤面画像（PIL）レンダラ。
//!
//! 対局状態を「フェルト＋実物カード絵＋アバター＋合計バッジ」の1枚画像で
//! 見せるための純関数群。ゲームの判定・確率・配当は一切持たず、表示専用
//! （ロジックは core/game/gambling/gambling.py が正）。
//!
//! 情報開示規則（現行テキスト表示と厳密に一致させる）:
//! - ディーラーの伏せ札は裏面で描く。隠れている間は dealer_hand の
//!   先頭1枚しか描画に使わず、2枚目以降の値には一切触れない
//!   （画像から隠し情報が漏れないことをテストで担保する）。
//! - ディーラーの合計バッジは、伏せ札がある間は「見えている分の合計 + ?」
//!   とし、オープン後にだけ実合計を出す。
//!
//! AGO 側の作り替えポイント（競合UIの模倣にしない）:
//! - フェルトは紺→ティールのグラデーション＋金細線のテーブルアーク。
//! - カード裏面は紺地にティールのダイヤ格子＋金円に「AGO」の独自デザイン。
//! - 手札の値は gambling.py の値モデル（1〜10、A は 1）そのまま。
//!   スートは値と位置から決まる演出専用の飾りで、判定には無関係。

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/game/gambling/blackjack_image.py:21:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/game/gambling/blackjack_image.py:23:0)

// UNIMPLEMENTED: import PIL (/home/hatch/workspace/BOT-xlate-src/core/game/gambling/blackjack_image.py:25:0)

// UNIMPLEMENTED: import core.game.gambling.gambling (/home/hatch/workspace/BOT-xlate-src/core/game/gambling/blackjack_image.py:27:0)

// UNIMPLEMENTED: import core.leaderboard_image (/home/hatch/workspace/BOT-xlate-src/core/game/gambling/blackjack_image.py:28:0)

const FILENAME: &str = "blackjack_board.png";

const BOARD_W: i64 = 1000;

const BOARD_H: i64 = 600;

const CARD_W: i64 = 118;

const CARD_H: i64 = 164;

const _CARD_GAP: i64 = 14;

const FELT_TOP: (i64, i64, i64) = (15, 23, 52);

const FELT_BOTTOM: (i64, i64, i64) = (7, 55, 62);

const FELT_ARC: (i64, i64, i64) = (52, 168, 158);

const GOLD: (i64, i64, i64) = (240, 200, 92);

const PAPER: (i64, i64, i64) = (250, 250, 247);

const CARD_BORDER: (i64, i64, i64) = (196, 202, 214);

const INK: (i64, i64, i64) = (24, 28, 40);

const SUIT_RED: (i64, i64, i64) = (198, 42, 60);

const BADGE_BG: (i64, i64, i64) = (10, 14, 28);

const BADGE_INK: (i64, i64, i64) = (240, 244, 252);

const LABEL_INK: (i64, i64, i64) = (214, 226, 238);

const WIN_INK: (i64, i64, i64) = (92, 224, 148);

const LOSE_INK: (i64, i64, i64) = (255, 110, 110);

const PUSH_INK: (i64, i64, i64) = (200, 208, 224);

const _BACK_BASE: (i64, i64, i64) = (18, 26, 58);

const _BACK_LINE: (i64, i64, i64) = (46, 140, 132);

const _SUITS: (&str, &str, &str, &str) = ("spade", "heart", "diamond", "club");

const _OUTCOME_TEXT: &[(&str, &str)] = &[
    ("win", "勝ち"),
    ("lose", "負け"),
    ("push", "引き分け"),
    ("bust", "バースト"),
];

fn card_rank_label(value: i64) -> String {
    "値モデル（1〜10）からカードのランク表記を作る。1 は A。";
    value = (value as i64);
    if value == 1 {
        return "A".to_string();
    }
    (value.to_string())
}

fn card_suit(value: i64, index: i64) -> String {
    "演出専用スート。値と手札内の位置から決定的に決まる。\n\n    手札は末尾への追加しか起きないため、既存カードの (値, 位置) は\n    不変で、再描画のたびに同じスートになる（判定には無関係）。\n    ";
    _SUITS[((value as i64) * 5 + (index as i64) * 3 % (_SUITS.len() as i64)) as usize]
}

fn dealer_visible_total(dealer_hand: Vec<i64>) -> i64 {
    "伏せ札がある間に開示できるディーラー合計（先頭1枚分のみ）。\n\n    現行テキスト表示（先頭の値だけを見せる）と同じ規則。\n    ";
    if dealer_hand.is_empty() {
        return 0;
    }
    calc_total(list(dealer_hand[unimplemented!()]))
}

// UNIMPLEMENTED: function dealer_badge_text: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/gambling/blackjack_image.py:103:0)

fn player_badge_text(player_hand: Vec<i64>) -> String {
    "プレイヤーの合計バッジ文字列（calc_total と一致）。";
    (calc_total(list(player_hand)).to_string())
}

fn format_delta(delta: i64) -> String {
    "精算時の増減表示。通貨表記は現行の経済表示（AGO）に統一。";
    delta = (delta as i64);
    if delta == 0 {
        return "±0 AGO".to_string();
    }
    unimplemented!()
}

// UNIMPLEMENTED: function _draw_suit: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/gambling/blackjack_image.py:127:0)

// UNIMPLEMENTED: function _draw_card_face: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/gambling/blackjack_image.py:171:0)

// UNIMPLEMENTED: function _card_back_tile: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/gambling/blackjack_image.py:186:0)

// UNIMPLEMENTED: function _draw_badge: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/gambling/blackjack_image.py:213:0)

fn _hand_xs(count: i64) -> Vec<i64> {
    "手札カードの左端 x 列。多いときは重ねて盤面幅に収める。";
    if count <= 0 {
        return vec![];
    }
    if count == 1 {
        return vec![BOARD_W - CARD_W / 2];
    }
    let mut step = CARD_W + _CARD_GAP;
    let mut total_w = CARD_W + step * count - 1;
    if total_w > _HAND_MAX_W {
        step = _HAND_MAX_W - CARD_W / count - 1;
        total_w = CARD_W + step * count - 1;
    }
    let mut start = BOARD_W - total_w / 2;
    (0..count).iter().map(|i| start + step * *i).collect()
}

// UNIMPLEMENTED: function _felt_background: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/gambling/blackjack_image.py:241:0)

// UNIMPLEMENTED: function render_blackjack_png: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/gambling/blackjack_image.py:266:0)

fn main() {
    let mut _HAND_MAX_W = BOARD_W - 80;
    let mut _RED_SUITS = frozenset(("heart", "diamond"));
    let mut _OUTCOME_INK = HashMap::from([
        ("win", WIN_INK),
        ("lose", LOSE_INK),
        ("push", PUSH_INK),
        ("bust", LOSE_INK),
    ]);
}
