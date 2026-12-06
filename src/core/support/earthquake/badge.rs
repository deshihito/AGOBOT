//! 最大震度バッジ画像（PIL 自前描画）。
//!
//! 気象庁の震度階級色で塗った角丸の正方形に、「最大震度」の小見出しと
//! 震度ラベル（例: 5弱）を大きな字で描く。外部素材は使わない。
//! フォントは盤面画像系と同じ同梱フォント（M PLUS Rounded 1c）を優先し、
//! 無ければ font.ttf、最後は PIL 既定フォントへ落とす。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/support/earthquake/badge.py:9:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/support/earthquake/badge.py:11:0)

// UNIMPLEMENTED: import PIL (/home/hatch/workspace/BOT-xlate-src/core/support/earthquake/badge.py:13:0)

// UNIMPLEMENTED: import core.game.hub.board_image (/home/hatch/workspace/BOT-xlate-src/core/support/earthquake/badge.py:15:0)

// UNIMPLEMENTED: import core.support.earthquake (/home/hatch/workspace/BOT-xlate-src/core/support/earthquake/badge.py:16:0)

const BADGE_SIZE: i64 = 480;

const BADGE_FILENAME: &str = "earthquake_badge.png";

// UNIMPLEMENTED: function _font: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/core/support/earthquake/badge.py:25:0)

// UNIMPLEMENTED: function _centered: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/earthquake/badge.py:34:0)

fn render_badge_png(max_scale: i64) -> Vec<u8> {
    "最大震度バッジの PNG バイト列を返す。";
    let mut color = feed.scale_color(max_scale);
    let mut label = feed.scale_label(max_scale);
    let mut dark = feed.SCALE_DARK_TEXT.contains(&max_scale);
    let mut ink = if dark { (27, 31, 42) } else { (255, 255, 255) };
    let mut sub_ink = if dark { (90, 96, 110) } else { (235, 238, 245) };
    let mut image = Image.new("RGB", (BADGE_SIZE.clone(), BADGE_SIZE), color);
    let mut draw = ImageDraw.Draw(image);
    _centered(
        draw,
        BADGE_SIZE / 2,
        84,
        "最大震度".to_string(),
        _font(56),
        sub_ink,
    );
    let mut label_size = if (label.len() as i64) <= 1 { 250 } else { 190 };
    _centered(draw, BADGE_SIZE / 2, 168, label, _font(label_size), ink);
    let mut buffer = io::BytesIO();
    image.save(buffer);
    buffer.getvalue()
}

fn main() {
    let mut _BOARD_FONT_PATH = FONT_PATH.parent / "assets" / "fonts" / "MPLUSRounded1c-Regular.ttf";
}
