//! 54字の物語（54字ぴったりの文章を原稿用紙風の画像にする）。元は新規追加。
//!
//! ユーザーが入力した54字ぴったりの文章を、縦書き9行×6列のマス目に
//! 1マス1文字で流し込んだ原稿用紙風画像 (PNG) にして返す。
//! 文字数は、改行と前後の空白を取り除いた上で残りの全文字
//! （句読点・記号・スペース含む）を各1字として数える。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/general/story54.py:9:0)

// UNIMPLEMENTED: import common (/home/hatch/workspace/BOT-xlate-src/core/general/story54.py:11:0)

// UNIMPLEMENTED: import miq.miq (/home/hatch/workspace/BOT-xlate-src/core/general/story54.py:12:0)

const STORY54_REQUIRED: i64 = 54;

const STORY54_ROWS: i64 = 9;

const STORY54_COLS: i64 = 6;

const STORY54_CANVAS: i64 = 1080;

const _PAPER: (i64, i64, i64) = (247, 242, 231);

const _INK: (i64, i64, i64) = (43, 39, 34);

const _BROWN: (i64, i64, i64) = (149, 95, 49);

const _DASH: (i64, i64, i64) = (178, 158, 124);

const _FRAME_OUTER: i64 = 74;

const _FRAME_OUTER_W: i64 = 8;

const _FRAME_INNER: i64 = 94;

const _FRAME_INNER_W: i64 = 3;

const _GRID_X: i64 = 108;

const _GRID_Y: i64 = 108;

const _GRID_W: i64 = 864;

const _GRID_H: i64 = 864;

const _CHAR_SIZE: i64 = 66;

const _FOOTER_SIZE: i64 = 34;

const _FOOTER_Y: i64 = 1042;

const _PUNCT_TOP_RIGHT: (&str, &str) = ("、", "。");

fn _story54_font_path() -> Option<String> {
    "明朝系の同梱フォント (ZenOldMincho) を優先し、無ければ None。";
    let mut path = _MIQ_ASSET_FONTS / "ZenOldMincho-Regular.ttf";
    Some(if path.exists() {
        (path.to_string())
    } else {
        ()
    })
}

fn normalize_story54_text(text: String) -> String {
    "改行をすべて取り除き、前後の空白を落とす（中の空白は1字として残す）。";
    text || "".replace("\r", "").replace("\n", "").strip()
}

fn story54_char_count(text: String) -> i64 {
    "54字判定に使う正規化後の文字数。";
    (normalize_story54_text(text).len() as i64)
}

fn render_story54_png(text: String) -> Vec<u8> {
    "54字ぴったりの文章を原稿用紙風画像 (PNG) にして返す。\n\n    54字でなければ ValueError。文字 i は 列 = i // 9（右端が0列目、左へ進む）、\n    行 = i % 9（上から下）へ縦書きで配置する。\n    ";
    // UNIMPLEMENTED: import PIL (/home/hatch/workspace/BOT-xlate-src/core/general/story54.py:62:4)
    let mut chars = normalize_story54_text(text);
    if (chars.len() as i64) != STORY54_REQUIRED {
        // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/core/general/story54.py:66:8)
        panic!("raise");
    }
    let mut img = Image.new("RGB", (STORY54_CANVAS.clone(), STORY54_CANVAS), _PAPER);
    let mut draw = ImageDraw.Draw(img);
    let mut edge = STORY54_CANVAS - _FRAME_OUTER;
    draw.rectangle(vec![_FRAME_OUTER, _FRAME_OUTER, edge, edge]);
    edge = STORY54_CANVAS - _FRAME_INNER;
    draw.rectangle(vec![_FRAME_INNER, _FRAME_INNER, edge, edge]);
    let mut cell_w = _GRID_W / STORY54_COLS;
    let mut cell_h = _GRID_H / STORY54_ROWS;
    fn dashed_v(x: i64) {
        for y in (_GRID_Y.._GRID_Y + _GRID_H).step_by(12 as usize) {
            draw.line(vec![(x, y), (x, std::cmp::min(y + 6, _GRID_Y + _GRID_H))]);
        }
    }
    fn dashed_h(y: i64) {
        for x in (_GRID_X.._GRID_X + _GRID_W).step_by(12 as usize) {
            draw.line(vec![(x, y), (std::cmp::min(x + 6, _GRID_X + _GRID_W), y)]);
        }
    }
    for col in 0..STORY54_COLS + 1 {
        dashed_v(_GRID_X + col * cell_w);
    }
    for row in 0..STORY54_ROWS + 1 {
        dashed_h(_GRID_Y + row * cell_h);
    }
    let mut font_path = _story54_font_path();
    let mut font = _miq_load_font(font_path, _CHAR_SIZE);
    for (i, ch) in enumerate(chars) {
        col = i / STORY54_ROWS;
        row = i % STORY54_ROWS;
        let mut cx = _GRID_X + STORY54_COLS - 1 - col * cell_w + cell_w / 2;
        let mut cy = _GRID_Y + row * cell_h + cell_h / 2;
        if _PUNCT_TOP_RIGHT.contains(&ch) {
            cx += cell_w / 6;
            cy -= cell_h / 6;
        }
        draw.text((cx, cy), ch);
    }
    let mut footer_font = _miq_load_font(font_path, _FOOTER_SIZE);
    draw.text((_FRAME_OUTER + 2, _FOOTER_Y), "54字の物語");
    draw.text((STORY54_CANVAS - _FRAME_OUTER - 2, _FOOTER_Y), "9×6");
    let mut buf = io.BytesIO();
    img.save(buf, "PNG");
    buf.getvalue()
}

// UNIMPLEMENTED: class Story54Modal: inheritance from discord.ui.Modal is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/story54.py:121:0)

struct Story54Mixin {}

impl Story54Mixin {
    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/story54.py:154:4)
}

fn main() {}
