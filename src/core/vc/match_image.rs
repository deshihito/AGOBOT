//! ランダム通話の開始カード画像。
//!
//! 通話が始まったときに、両サーバーのアイコンと名前を並べたカードを描く。
//! アイコンが無いサーバーは名前の頭文字のプレースホルダで描く。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/vc/match_image.py:7:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/vc/match_image.py:9:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/vc/match_image.py:10:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/vc/match_image.py:11:0)

// UNIMPLEMENTED: import PIL (/home/hatch/workspace/BOT-xlate-src/core/vc/match_image.py:13:0)

// UNIMPLEMENTED: import core.game.hub.board_image (/home/hatch/workspace/BOT-xlate-src/core/vc/match_image.py:15:0)

// UNIMPLEMENTED: import core.leaderboard_image (/home/hatch/workspace/BOT-xlate-src/core/vc/match_image.py:16:0)

const _BG: (i64, i64, i64) = (248, 249, 252);

const _INK: (i64, i64, i64) = (32, 34, 42);

const _SUB: (i64, i64, i64) = (105, 112, 125);

const _ACCENT: (i64, i64, i64) = (37, 99, 235);

const _ACCENT2: (i64, i64, i64) = (16, 163, 127);

// UNIMPLEMENTED: function _font: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/core/vc/match_image.py:29:0)

// UNIMPLEMENTED: function _fit_font: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/vc/match_image.py:38:0)

// UNIMPLEMENTED: function _circle_icon: parameter `color` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/vc/match_image.py:50:0)

// UNIMPLEMENTED: function _draw_arrows: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/vc/match_image.py:76:0)

fn render_match_card(
    name_a: String,
    name_b: String,
    icon_a: Option<Vec<u8>>,
    icon_b: Option<Vec<u8>>,
    members_a: Option<i64>,
    members_b: Option<i64>,
) -> Vec<u8> {
    "通話開始カード（両サーバーのアイコン・名前・参加人数）を PNG で返す。";
    let mut img = Image.new("RGB", (CARD_W, CARD_H), _BG);
    let mut draw = ImageDraw.Draw(img);
    draw.rectangle((0, 0, CARD_W, 10));
    let mut title_font = _font("DelaGothicOne-Regular.ttf".to_string(), 44);
    let mut title = "ランダム通話";
    let mut bbox = draw.textbbox((0, 0), title);
    draw.text((CARD_W - bbox[2] - bbox[0] / 2 - bbox[0], 30), title);
    let mut sub_font = _font("MPLUSRounded1c-Regular.ttf".to_string(), 22);
    let mut sub = "通話を開始しました";
    bbox = draw.textbbox((0, 0), sub);
    draw.text((CARD_W - bbox[2] - bbox[0] / 2 - bbox[0], 88), sub);
    let mut icon_size = 168;
    let mut centers = vec![(215, 215), (705, 215)];
    let mut names = vec![board_safe_name(name_a), board_safe_name(name_b)];
    let mut icons = vec![icon_a, icon_b];
    let mut counts = vec![members_a, members_b];
    let mut colors = vec![_ACCENT, _ACCENT2];
    for ((cx, cy), name, icon, count, color) in zip(centers, names, icons, counts, colors) {
        let mut icon_img = _circle_icon(
            Some(icon),
            if name {
                name[unimplemented!()]
            } else {
                "?".to_string()
            },
            icon_size,
            color,
        );
        img.paste(icon_img, (cx - icon_size / 2, cy - icon_size / 2), icon_img);
        let mut name_font = _fit_font(
            draw,
            name || "サーバー",
            "MPLUSRounded1c-Regular.ttf".to_string(),
            30,
            16,
            360,
        );
        bbox = draw.textbbox((0, 0), name || "サーバー");
        draw.text(
            (
                cx - bbox[2] - bbox[0] / 2 - bbox[0],
                cy + icon_size / 2 + 14,
            ),
            name || "サーバー",
        );
        if count != () {
            let mut count_text = format!("{}人が参加中", count);
            let mut count_font = _font("MPLUSRounded1c-Regular.ttf".to_string(), 20);
            bbox = draw.textbbox((0, 0), count_text);
            draw.text(
                (
                    cx - bbox[2] - bbox[0] / 2 - bbox[0],
                    cy + icon_size / 2 + 56,
                ),
                count_text,
            );
        }
    }
    _draw_arrows(draw, CARD_W / 2, 215);
    let mut buf = io::BytesIO();
    img.save(buf);
    buf.getvalue()
}

fn main() {
    let mut logger = logging::getLogger("cogs.sio_saito");
    let mut _FONTS_DIR = FONT_PATH.parent / "assets" / "fonts";
    (CARD_W, CARD_H) = (920, 400);
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/vc/match_image.py:141:0)
}
