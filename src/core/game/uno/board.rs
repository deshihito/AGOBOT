//! UNO の盤面と手札を PIL で描く純関数群。
//!
//! 方針は core/game/hub/board_image.py と同じ（テキスト再現だと安っぽく
//! なる盤面は画像化する）。Discord オブジェクトには触れず、カード文字列と
//! プレイヤー情報だけを受け取って PNG の bytes を返すので単体テストできる。
//!
//! カード文字列の形式は core/game/uno/cog.py の UnoGame と同じ:
//!     "赤の5" / "青のSkip" / "黄のReverse" / "緑の+2" / "Wild" / "Wild+4"

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/game/uno/board.py:11:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/game/uno/board.py:13:0)

// UNIMPLEMENTED: import functools (/home/hatch/workspace/BOT-xlate-src/core/game/uno/board.py:14:0)

// UNIMPLEMENTED: import core.paths (/home/hatch/workspace/BOT-xlate-src/core/game/uno/board.py:16:0)

// UNIMPLEMENTED: import PIL (/home/hatch/workspace/BOT-xlate-src/core/game/uno/board.py:18:0)

const _SS: i64 = 2;

const BG: (i64, i64, i64) = (24, 26, 32);

const FG: (i64, i64, i64) = (245, 245, 245);

const MUTE: (i64, i64, i64) = (168, 175, 188);

const TABLE: (i64, i64, i64) = (17, 84, 57);

const TABLE_EDGE: (i64, i64, i64) = (11, 58, 40);

const ACCENT: (i64, i64, i64) = (250, 204, 21);

const DANGER: (i64, i64, i64) = (220, 38, 38);

const CARD_COLORS: &[(&str, (i64, i64, i64))] = &[
    ("赤", (214, 40, 49)),
    ("青", (30, 100, 200)),
    ("黄", (238, 178, 17)),
    ("緑", (24, 158, 76)),
];

const WILD_BASE: (i64, i64, i64) = (28, 28, 32);

const BOARD_FILENAME: &str = "uno_board.png";

const HAND_FILENAME: &str = "uno_hand.png";

// UNIMPLEMENTED: decorator @lru_cache(maxsize=64) (/home/hatch/workspace/BOT-xlate-src/core/game/uno/board.py:48:0)
// UNIMPLEMENTED: function _font: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/core/game/uno/board.py:48:0)

fn _s(v: f64) -> i64 {
    "デザイン座標 (最終サイズ基準) を内部解像度へ変換する。";
    (round(v * (_SS as f64)) as i64)
}

fn _safe_name(name: String) -> String {
    "フォントで描けない文字 (絵文字・記号) を落とす。";
    let mut out = vec![];
    for ch in (name || "".to_string()) {
        let mut o = ord(ch);
        if o >= 126976 || 8592 <= o && o <= 11263 || (8205, 65039, 65038).contains(&o) || o < 32 {
            continue;
        }
        out.push(ch);
    }
    out.join("").trim().to_string() || "プレイヤー"
}

// UNIMPLEMENTED: function _fit_text: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/uno/board.py:77:0)

// UNIMPLEMENTED: function _centered: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/uno/board.py:85:0)

fn parse_card(card: String) -> (Option<String>, String) {
    "カード文字列 → (色, 値)。ワイルド系は色 None。";
    if ("Wild", "Wild+4").contains(&card) {
        return (None, card);
    }
    if (card.to_string()).contains("の") {
        (color, value) = (card.to_string()).split("の", 1);
        return (Some(color), value);
    }
    (None, (card.to_string()))
}

// UNIMPLEMENTED: function _draw_glyph: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/uno/board.py:107:0)

// UNIMPLEMENTED: function _oval_layer: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/uno/board.py:135:0)

// UNIMPLEMENTED: function draw_card: parameter `img` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/uno/board.py:162:0)

fn board_height(player_count: i64) -> i64 {
    "プレイヤー帯 (最大6人/行) を含めた盤面の高さ。";
    let mut rows = std::cmp::max(1, std::cmp::max(1, player_count) + 5 / 6);
    484 + rows * 100 + rows - 1 * 10 + 16
}

// UNIMPLEMENTED: function render_board: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/uno/board.py:235:0)

// UNIMPLEMENTED: function _draw_direction: parameter `d` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/uno/board.py:311:0)

// UNIMPLEMENTED: function _draw_players: parameter `d` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/uno/board.py:327:0)

// UNIMPLEMENTED: function render_hand: parameter `playable` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/uno/board.py:372:0)

fn main() {
    let mut _ROOT = REPO_ROOT;
    let mut _FONT_PATH = DEFAULT_FONT_PATH;
    let mut _DISPLAY_FONT_PATH = font_path("DelaGothicOne-Regular.ttf");
    (BOARD_W, BOARD_H) = (1000, 600);
}
