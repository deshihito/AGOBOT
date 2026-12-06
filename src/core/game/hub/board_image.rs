//! タイル盤面の PIL 画像描画（ラウンド4の画像盤面経路）。
//!
//! 方針（ユーザー指示 2026-11-06）: 格子/タイル状の盤面をテキストで再現すると
//! 安っぽくなるため、bot 既存の PIL 描画（将棋/チェスと同じ font.ttf 基盤）で
//! 画像化し、Components V2 では ui.File + MediaGallery で送る。
//!
//! - ``render_tiles``: (ラベル, 背景色) のタイルを行列で描く汎用描画。
//! - ``render_gauge``: 価値観ゲージの目盛り帯（中心帯・予想マーカー付き）。
//! - ``render_card`` / ``render_card_hand`` / ``render_card_rows`` /
//!   ``render_card_pile``: 共通トランプ描画（標準52枚＋ジョーカー、裏面）。
//!   スートは同梱フォントに ♠♦♣ のグリフが無いためベクタ描画する。
//! - ``render_hanafuda`` / ``render_hanafuda_hand`` / ``render_hanafuda_rows``:
//!   花札描画（48枚＋裏面）。月モチーフを幾何図形で手続き描画する。
//! - ``render_codenames_board`` / ``render_bingo_board`` / ``render_bars`` /
//!   ``render_mendou_rows`` / ``render_loveletter_cards`` / ``render_hoshi_board``:
//!   残存ギャップ対応（2026-11-08）で追加した盤面・集計・専用カード描画。
//! どちらも PNG の bytes を返す純関数で、単体テストで検証できる。

use std::collections::HashMap;

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:20:0)

// UNIMPLEMENTED: import core.paths (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:23:0)

// UNIMPLEMENTED: import PIL (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:25:0)

const TILE: i64 = 64;

const GAP: i64 = 6;

const PAD: i64 = 12;

const BG: (i64, i64, i64) = (24, 26, 32);

const FG: (i64, i64, i64) = (245, 245, 245);

// UNIMPLEMENTED: function _font: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:38:0)

const _CACHE_MAX: i64 = 32;

// UNIMPLEMENTED: function render_cached: parameter `key` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:55:0)

// UNIMPLEMENTED: function _centered: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:67:0)

// UNIMPLEMENTED: function render_tiles: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:73:0)

// UNIMPLEMENTED: function render_gauge: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:103:0)

const MS_NUMBER_COLORS: &[(i64, (i64, i64, i64))] = &[
    (1, (37, 99, 235)),
    (2, (22, 163, 74)),
    (3, (220, 38, 38)),
    (4, (30, 58, 138)),
    (5, (154, 52, 18)),
    (6, (13, 148, 136)),
    (7, (30, 30, 30)),
    (8, (107, 114, 128)),
];

const MS_HIDDEN: (i64, i64, i64) = (172, 182, 198);

const MS_HIDDEN_LIGHT: (i64, i64, i64) = (226, 232, 240);

const MS_HIDDEN_DARK: (i64, i64, i64) = (100, 110, 128);

const MS_OPEN_BG: (i64, i64, i64) = (224, 227, 232);

// UNIMPLEMENTED: function _ms_flag: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:164:0)

// UNIMPLEMENTED: function _ms_mine: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:176:0)

// UNIMPLEMENTED: function render_minesweeper: parameter `states` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:186:0)

const TILE2048_COLORS: &[(i64, (i64, i64, i64))] = &[
    (0, (205, 193, 180)),
    (2, (238, 228, 218)),
    (4, (237, 224, 200)),
    (8, (242, 177, 121)),
    (16, (245, 149, 99)),
    (32, (246, 124, 95)),
    (64, (246, 94, 59)),
    (128, (237, 207, 114)),
    (256, (237, 204, 97)),
    (512, (237, 200, 80)),
    (1024, (237, 197, 63)),
    (2048, (237, 194, 46)),
];

const TILE2048_SUPER: (i64, i64, i64) = (62, 58, 50);

// UNIMPLEMENTED: function render_2048: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:247:0)

// UNIMPLEMENTED: function render_sudoku: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:271:0)

// UNIMPLEMENTED: function render_nonogram: parameter `row_clues` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:319:0)

const WIRE_HIDDEN: (i64, i64, i64) = (96, 110, 130);

const WIRE_CUT: (i64, i64, i64) = (129, 199, 132);

const WIRE_RED: (i64, i64, i64) = (183, 28, 28);

// UNIMPLEMENTED: function render_wirecut_board: parameter `players` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:386:0)

const BINGO_LETTERS: &str = "BINGO";

const BINGO_MARKED: (i64, i64, i64) = (255, 152, 0);

const BINGO_FREE: (i64, i64, i64) = (255, 193, 7);

const BINGO_UNMARKED: (i64, i64, i64) = (236, 239, 241);

// UNIMPLEMENTED: function render_bingo_card: parameter `grid` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:446:0)

const CARD_RANKS: (
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
) = (
    "A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K",
);

const CARD_SUITS: (&str, &str, &str, &str) = ("S", "H", "D", "C");

const CARD_JOKER: (&str, &str) = ("JOKER", "");

const CARD_RED: (i64, i64, i64) = (198, 34, 44);

const CARD_BLACK: (i64, i64, i64) = (28, 30, 38);

const CARD_FACE_BG: (i64, i64, i64) = (250, 249, 245);

const CARD_FACE_EDGE: (i64, i64, i64) = (110, 114, 128);

const CARD_BACK_BG: (i64, i64, i64) = (33, 47, 112);

const CARD_BACK_INNER: (i64, i64, i64) = (55, 75, 148);

const CARD_BACK_LINE: (i64, i64, i64) = (205, 216, 245);

const CARD_W: i64 = 104;

const CARD_H: i64 = 146;

// UNIMPLEMENTED: function suited_card_spec: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:501:0)

// UNIMPLEMENTED: function card_hand_file: parameter `specs` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:508:0)

// UNIMPLEMENTED: function card_spec: parameter `rank` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:519:0)

// UNIMPLEMENTED: function _draw_suit: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:528:0)

// UNIMPLEMENTED: function _card_stem: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:560:0)

// UNIMPLEMENTED: function _draw_star: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:570:0)

// UNIMPLEMENTED: function _card_corner: parameter `spec` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:581:0)

// UNIMPLEMENTED: function _paint_card: parameter `canvas` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:600:0)

// UNIMPLEMENTED: function render_card: parameter `spec` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:652:0)

// UNIMPLEMENTED: function render_card_hand: parameter `cards` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:663:0)

// UNIMPLEMENTED: function render_card_rows: parameter `rows` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:703:0)

// UNIMPLEMENTED: function render_card_pile: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:741:0)

// UNIMPLEMENTED: function render_yotsuba: parameter `words` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:766:0)

// UNIMPLEMENTED: import math (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:817:0)

// UNIMPLEMENTED: import core.game.koikoi.koikoi (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:819:0)

const HANA_W: i64 = 88;

const HANA_H: i64 = 140;

const HANA_FACE: (i64, i64, i64) = (248, 244, 231);

const HANA_EDGE: (i64, i64, i64) = (96, 74, 52);

const HANA_GOLD: (i64, i64, i64) = (206, 156, 44);

const HANA_BAND: (i64, i64, i64) = (197, 48, 49);

const HANA_BACK_BG: (i64, i64, i64) = (146, 38, 34);

const HANA_BACK_EDGE: (i64, i64, i64) = (70, 22, 20);

const HANA_BACK_INNER: (i64, i64, i64) = (110, 26, 24);

const HANA_TAN_COLORS: &[(&str, (i64, i64, i64))] =
    &[("redtan", (203, 44, 44)), ("bluetan", (72, 82, 178))];

const HANA_TAN_PLAIN: (i64, i64, i64) = (238, 228, 196);

// UNIMPLEMENTED: function _hana_fade: parameter `color` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:834:0)

// UNIMPLEMENTED: function _hana_lens: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:839:0)

// UNIMPLEMENTED: function _hana_blossom: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:858:0)

// UNIMPLEMENTED: function _hana_bird: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:869:0)

// UNIMPLEMENTED: function _motif_pine: parameter `d` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:892:0)

// UNIMPLEMENTED: function _motif_plum: parameter `d` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:935:0)

// UNIMPLEMENTED: function _motif_cherry: parameter `d` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:952:0)

// UNIMPLEMENTED: function _motif_wisteria: parameter `d` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:979:0)

// UNIMPLEMENTED: function _motif_iris: parameter `d` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:999:0)

// UNIMPLEMENTED: function _motif_peony: parameter `d` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:1029:0)

// UNIMPLEMENTED: function _motif_hagi: parameter `d` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:1060:0)

// UNIMPLEMENTED: function _motif_susuki: parameter `d` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:1098:0)

// UNIMPLEMENTED: function _motif_chrysanth: parameter `d` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:1135:0)

// UNIMPLEMENTED: function _motif_maple: parameter `d` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:1168:0)

// UNIMPLEMENTED: function _motif_rain: parameter `d` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:1208:0)

// UNIMPLEMENTED: function _motif_paulownia: parameter `d` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:1249:0)

// UNIMPLEMENTED: function _paint_hanafuda: parameter `canvas` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:1302:0)

fn hanafuda_size(card_w: i64) -> (i64, i64) {
    "花札1枚の (幅, 高さ)。花札比の細長（88×140 が基準）。";
    (card_w.clone(), (card_w * HANA_H / HANA_W as i64))
}

// UNIMPLEMENTED: function render_hanafuda: parameter `card_id` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:1362:0)

// UNIMPLEMENTED: function render_hanafuda_hand: parameter `cards` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:1374:0)

// UNIMPLEMENTED: function render_hanafuda_rows: parameter `rows` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:1420:0)

// UNIMPLEMENTED: function _fit_font: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:1468:0)

const CODENAMES_COLORS: &[(&str, (i64, i64, i64))] = &[
    ("red", (198, 52, 60)),
    ("blue", (44, 96, 196)),
    ("neutral", (196, 178, 138)),
    ("assassin", (38, 38, 46)),
];

const CODENAMES_FACE: (i64, i64, i64) = (238, 233, 218);

// UNIMPLEMENTED: function render_codenames_board: parameter `words` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:1488:0)

// UNIMPLEMENTED: function codenames_public_cells: parameter `key` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:1528:0)

// UNIMPLEMENTED: function codenames_key_cells: parameter `key` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:1533:0)

const BINGO_DRAWN: (i64, i64, i64) = (232, 126, 32);

const BINGO_UNDRAWN: (i64, i64, i64) = (52, 56, 68);

// UNIMPLEMENTED: function render_bingo_board: parameter `drawn` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:1546:0)

const BAR_BG: (i64, i64, i64) = (246, 247, 250);

const BAR_INK: (i64, i64, i64) = (27, 31, 42);

const BAR_TRACK: (i64, i64, i64) = (231, 234, 241);

const BAR_DEFAULT: (i64, i64, i64) = (66, 110, 210);

// UNIMPLEMENTED: function render_bars: parameter `rows` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:1587:0)

const MENDOU_COLORS: &[(&str, (i64, i64, i64))] = &[
    ("宿題", (64, 110, 190)),
    ("残業", (96, 84, 170)),
    ("掃除当番", (38, 148, 120)),
    ("ゴミ出し", (110, 140, 60)),
    ("買い出し", (200, 130, 40)),
    ("プレゼン", (178, 74, 92)),
    ("修理", (90, 100, 116)),
    ("洗濯", (52, 140, 178)),
];

// UNIMPLEMENTED: function _mendou_tiles_height: parameter `rows` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:1641:0)

// UNIMPLEMENTED: function render_mendou_rows: parameter `rows` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:1651:0)

const LOVELETTER_COLORS: &[(i64, (i64, i64, i64))] = &[
    (1, (96, 104, 118)),
    (2, (64, 110, 190)),
    (3, (178, 74, 92)),
    (4, (64, 158, 120)),
    (5, (150, 96, 190)),
    (6, (200, 140, 40)),
    (7, (190, 84, 150)),
    (8, (210, 170, 60)),
];

// UNIMPLEMENTED: function render_loveletter_cards: parameter `cards` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:1706:0)

// UNIMPLEMENTED: function render_hoshi_board: parameter `rows` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:1742:0)

fn main() {
    let mut FONT_PATH = DEFAULT_FONT_PATH;
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/game/hub/board_image.py:52:0)
    let mut _HANA_MOTIFS = HashMap::from([
        (1, _motif_pine),
        (2, _motif_plum),
        (3, _motif_cherry),
        (4, _motif_wisteria),
        (5, _motif_iris),
        (6, _motif_peony),
        (7, _motif_hagi),
        (8, _motif_susuki),
        (9, _motif_chrysanth),
        (10, _motif_maple),
        (11, _motif_rain),
        (12, _motif_paulownia),
    ]);
    (MENDOU_TILE_W, MENDOU_TILE_H) = (104, 64);
    (LOVELETTER_W, LOVELETTER_H) = (132, 184);
}
