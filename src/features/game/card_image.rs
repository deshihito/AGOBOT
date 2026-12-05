//! 共通トランプ描画基盤（元: core/game/hub/board_image.py の
//! render_card / render_card_hand / render_card_pile とその内部描画）。
//!
//! カードの正規形（spec）は (ランク, スート) のタプル:
//!   ランク: "A","2",...,"10","J","Q","K" ／ スート: "S","H","D","C"
//!   ジョーカーは ("JOKER", "")、裏面は None。
//! スートは同梱フォントにグリフが無いためベクタ描画する（原本どおり）。
//!
//! Python 版との差分:
//! - テキスト描画は shared::image（ab_glyph）経由のため、PIL の
//!   textbbox 基準とは数ピクセルずれることがある（基盤側の既知差分）。
//! - フォントが読めない場合は文字だけを落として図形は描く（原本は
//!   PIL の load_default へフォールバックする）。

use image::RgbaImage;

use crate::shared::image::{
    draw_ellipse_outline_box, draw_filled_ellipse_box, draw_filled_polygon, draw_line,
    draw_rounded_rect, draw_text, draw_text_centered, new_canvas, paste, rgba, to_png_bytes,
    TextFont,
};

pub const CARD_RED: (u8, u8, u8) = (198, 34, 44);
pub const CARD_BLACK: (u8, u8, u8) = (28, 30, 38);
pub const CARD_FACE_BG: (u8, u8, u8) = (250, 249, 245);
pub const CARD_FACE_EDGE: (u8, u8, u8) = (110, 114, 128);
pub const CARD_BACK_BG: (u8, u8, u8) = (33, 47, 112);
pub const CARD_BACK_INNER: (u8, u8, u8) = (55, 75, 148);
pub const CARD_BACK_LINE: (u8, u8, u8) = (205, 216, 245);
pub const CARD_W: u32 = 104;
pub const CARD_H: u32 = 146;

const BG: (u8, u8, u8) = (24, 26, 32);
const FG: (u8, u8, u8) = (245, 245, 245);
const PAD: u32 = 12;
const GAP: u32 = 6;

pub const CARD_RANKS: [&str; 13] = [
    "A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K",
];
pub const CARD_SUITS: [&str; 4] = ["S", "H", "D", "C"];

/// カードの正規形（ランク, スート）。ジョーカーは ("JOKER", "")。
pub type CardSpec = (String, String);

/// ジョーカーの spec。
pub fn card_joker() -> CardSpec {
    ("JOKER".to_string(), String::new())
}

/// (ランク, スート) を検証して正規形で返す（元: card_spec）。
pub fn card_spec(rank: &str, suit: &str) -> Option<CardSpec> {
    let suit = suit.to_uppercase();
    if CARD_RANKS.contains(&rank) && CARD_SUITS.contains(&suit.as_str()) {
        Some((rank.to_string(), suit))
    } else {
        None
    }
}

/// 内部表記（"S5" / "HK" / ジョーカー）を描画基盤の正規形へ変換する
/// （元: suited_card_spec）。
pub fn suited_card_spec(card: &str, joker: &str) -> Option<CardSpec> {
    if card == joker {
        return Some(card_joker());
    }
    let mut chars = card.chars();
    let suit = chars.next()?;
    card_spec(chars.as_str(), &suit.to_string())
}

fn round(value: f64) -> i32 {
    value.round() as i32
}

fn polygon(img: &mut RgbaImage, points: &[(f64, f64)], color: (u8, u8, u8)) {
    let points: Vec<(i32, i32)> = points.iter().map(|&(x, y)| (round(x), round(y))).collect();
    draw_filled_polygon(img, &points, rgba(color));
}

fn ellipse_center(img: &mut RgbaImage, cx: f64, cy: f64, r: f64, color: (u8, u8, u8)) {
    draw_filled_ellipse_box(
        img,
        round(cx - r),
        round(cy - r),
        round(cx + r),
        round(cy + r),
        rgba(color),
    );
}

/// 角丸矩形の枠線を width ピクセル分だけ重ねて描く（PIL の
/// rounded_rectangle(outline=..., width=...) 相当の近似）。
#[allow(clippy::too_many_arguments)]
fn rounded_outline(
    img: &mut RgbaImage,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    radius: u32,
    color: (u8, u8, u8),
    width: u32,
) {
    for inset in 0..width {
        let (iw, ih) = (w.saturating_sub(inset * 2), h.saturating_sub(inset * 2));
        if iw == 0 || ih == 0 {
            break;
        }
        draw_rounded_rect(
            img,
            x + inset as i32,
            y + inset as i32,
            iw,
            ih,
            radius.saturating_sub(inset),
            None,
            Some(rgba(color)),
        );
    }
}

fn rounded_contains(px: i32, py: i32, x: i32, y: i32, w: i32, h: i32, radius: i32) -> bool {
    if px < x || px >= x + w || py < y || py >= y + h {
        return false;
    }
    if radius <= 0 {
        return true;
    }
    let cx = px.clamp(x + radius, x + w - 1 - radius);
    let cy = py.clamp(y + radius, y + h - 1 - radius);
    let dx = px - cx;
    let dy = py - cy;
    dx * dx + dy * dy <= radius * radius
}

/// スートをベクタ描画する。size はスート全体の高さ（px）。
/// 中心は (cx, cy)（元: _draw_suit）。
fn draw_suit(img: &mut RgbaImage, suit: &str, cx: f64, cy: f64, size: f64, color: (u8, u8, u8)) {
    let h = size / 2.0;
    match suit {
        "D" => {
            polygon(
                img,
                &[
                    (cx, cy - h),
                    (cx + h * 0.68, cy),
                    (cx, cy + h),
                    (cx - h * 0.68, cy),
                ],
                color,
            );
        }
        "H" | "S" => {
            // ハートは「2円＋下向き三角」、スペードはその上下反転＋茎。
            let flip = if suit == "H" { 1.0 } else { -1.0 };
            let r = size * 0.235;
            let dy = -flip * size * 0.13;
            ellipse_center(img, cx - size * 0.235, cy + dy, r, color);
            ellipse_center(img, cx + size * 0.235, cy + dy, r, color);
            polygon(
                img,
                &[
                    (cx - size * 0.46, cy - flip * size * 0.02),
                    (cx + size * 0.46, cy - flip * size * 0.02),
                    (cx, cy + flip * h),
                ],
                color,
            );
            if suit == "S" {
                card_stem(img, cx, cy, size, color);
            }
        }
        "C" => {
            let r = size * 0.225;
            for (dx, dy) in [
                (0.0, -size * 0.21),
                (-size * 0.225, size * 0.075),
                (size * 0.225, size * 0.075),
            ] {
                ellipse_center(img, cx + dx, cy + dy, r, color);
            }
            card_stem(img, cx, cy, size, color);
        }
        _ => {}
    }
}

/// スペード/クラブの茎（下部の台形。元: _card_stem）。
fn card_stem(img: &mut RgbaImage, cx: f64, cy: f64, size: f64, color: (u8, u8, u8)) {
    let top = cy + size * 0.08;
    let bottom = cy + size * 0.5;
    polygon(
        img,
        &[
            (cx, top),
            (cx - size * 0.07, bottom),
            (cx - size * 0.19, bottom),
            (cx - size * 0.05, top),
        ],
        color,
    );
    polygon(
        img,
        &[
            (cx, top),
            (cx + size * 0.05, top),
            (cx + size * 0.19, bottom),
            (cx + size * 0.07, bottom),
        ],
        color,
    );
}

/// 5芒星をベクタ描画する（ジョーカー用。元: _draw_star）。
fn draw_star(img: &mut RgbaImage, cx: f64, cy: f64, r: f64, color: (u8, u8, u8)) {
    let mut points = Vec::new();
    for i in 0..10 {
        let ang = -std::f64::consts::FRAC_PI_2 + i as f64 * std::f64::consts::PI / 5.0;
        let rad = if i % 2 == 0 { r } else { r * 0.45 };
        points.push((cx + rad * ang.cos(), cy + rad * ang.sin()));
    }
    polygon(img, &points, color);
}

/// カード左上の隅表示（ランク＋小スート）を RGBA 小画像で作る
/// （元: _card_corner）。右下の隅はこれを 180° 回転させて使う。
fn card_corner(spec: &CardSpec, w: u32, h: u32, font: Option<&TextFont>) -> RgbaImage {
    let (rank, suit) = spec;
    let color = if suit == "H" || suit == "D" {
        CARD_RED
    } else {
        CARD_BLACK
    };
    let cw = (w as f64 * 0.34) as u32;
    let ch = (h as f64 * 0.36) as u32;
    let mut img = RgbaImage::new(cw.max(1), ch.max(1));
    if let Some(font) = font {
        let size = w as f64 * if rank.chars().count() > 1 { 0.20 } else { 0.24 };
        draw_text_centered(
            &mut img,
            (cw / 2) as i32,
            round(ch as f64 * 0.22),
            rank,
            font,
            size as f32,
            rgba(color),
        );
    }
    draw_suit(
        &mut img,
        suit,
        cw as f64 / 2.0,
        ch as f64 * 0.68,
        w as f64 * 0.17,
        color,
    );
    img
}

/// canvas の (x, y) に w×h のカードを1枚描く。spec=None は裏面
/// （元: _paint_card）。
fn paint_card(
    canvas: &mut RgbaImage,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    spec: Option<&CardSpec>,
    font: Option<&TextFont>,
) {
    let radius = ((w as f64 * 0.09) as u32).max(6);
    let Some(spec) = spec else {
        // 裏面: 地色＋内枠＋菱形の格子模様＋金のリングと星。
        draw_rounded_rect(canvas, x, y, w, h, radius, Some(rgba(CARD_BACK_BG)), None);
        let m = ((w as f64 * 0.07) as u32).max(4);
        rounded_outline(
            canvas,
            x + m as i32,
            y + m as i32,
            w - m * 2,
            h - m * 2,
            radius.saturating_sub(2),
            CARD_BACK_LINE,
            (w / 36).max(2),
        );
        // 格子模様（内枠の角丸でクリップする）。
        let mut lattice = RgbaImage::new(w, h);
        let step = (w / 5).max(12) as i32;
        let (wi, hi) = (w as i32, h as i32);
        let mut gy = -hi;
        while gy < hi * 2 {
            draw_line(&mut lattice, 0, gy, wi, gy + wi, rgba(CARD_BACK_INNER), 2);
            draw_line(&mut lattice, 0, gy, wi, gy - wi, rgba(CARD_BACK_INNER), 2);
            gy += step;
        }
        let inset = (m + 2) as i32;
        for py in 0..hi {
            for px in 0..wi {
                if !rounded_contains(
                    px,
                    py,
                    inset,
                    inset,
                    wi - inset * 2,
                    hi - inset * 2,
                    (radius as i32 - 2).max(0),
                ) {
                    continue;
                }
                let pixel = lattice.get_pixel(px as u32, py as u32);
                if pixel.0[3] > 0 {
                    let target_x = x + px;
                    let target_y = y + py;
                    if target_x >= 0
                        && target_y >= 0
                        && (target_x as u32) < canvas.width()
                        && (target_y as u32) < canvas.height()
                    {
                        canvas.put_pixel(target_x as u32, target_y as u32, *pixel);
                    }
                }
            }
        }
        let ring = w as f64 * 0.20;
        draw_ellipse_outline_box(
            canvas,
            round(x as f64 + w as f64 / 2.0 - ring),
            round(y as f64 + h as f64 / 2.0 - ring),
            round(x as f64 + w as f64 / 2.0 + ring),
            round(y as f64 + h as f64 / 2.0 + ring),
            rgba((245, 197, 66)),
            (w / 30).max(2),
        );
        draw_star(
            canvas,
            x as f64 + w as f64 / 2.0,
            y as f64 + h as f64 / 2.0,
            w as f64 * 0.10,
            (245, 197, 66),
        );
        rounded_outline(canvas, x, y, w, h, radius, CARD_FACE_EDGE, 2);
        return;
    };

    draw_rounded_rect(canvas, x, y, w, h, radius, Some(rgba(CARD_FACE_BG)), None);
    rounded_outline(canvas, x, y, w, h, radius, CARD_FACE_EDGE, 2);
    if *spec == card_joker() {
        draw_star(
            canvas,
            x as f64 + w as f64 / 2.0,
            y as f64 + h as f64 * 0.13,
            w as f64 * 0.11,
            CARD_RED,
        );
        if let Some(font) = font {
            let size = (w as f64 * 0.19) as f32;
            for (i, ch) in "JOKER".chars().enumerate() {
                let color = if i % 2 == 0 { CARD_RED } else { CARD_BLACK };
                draw_text_centered(
                    canvas,
                    round(x as f64 + w as f64 / 2.0),
                    round(y as f64 + h as f64 * (0.315 + i as f64 * 0.118)),
                    &ch.to_string(),
                    font,
                    size,
                    rgba(color),
                );
            }
        }
        draw_star(
            canvas,
            x as f64 + w as f64 / 2.0,
            y as f64 + h as f64 * 0.93,
            w as f64 * 0.08,
            CARD_BLACK,
        );
        return;
    }
    let (rank, suit) = spec;
    let _ = rank;
    let color = if suit == "H" || suit == "D" {
        CARD_RED
    } else {
        CARD_BLACK
    };
    let corner = card_corner(spec, w, h, font);
    paste(
        canvas,
        &corner,
        round(x as f64 + w as f64 * 0.045),
        round(y as f64 + h as f64 * 0.03),
    );
    let flipped = image::imageops::rotate180(&corner);
    paste(
        canvas,
        &flipped,
        round(x as f64 + w as f64 - corner.width() as f64 - w as f64 * 0.045),
        round(y as f64 + h as f64 - corner.height() as f64 - h as f64 * 0.03),
    );
    draw_suit(
        canvas,
        suit,
        x as f64 + w as f64 / 2.0,
        y as f64 + h as f64 / 2.0,
        w as f64 * 0.52,
        color,
    );
}

/// カード1枚だけの画像（元: render_card、既定 card_w=168）。
pub fn render_card(spec: &CardSpec, font: Option<&TextFont>) -> Vec<u8> {
    render_card_sized(spec, font, 168)
}

/// カード1枚だけの画像（幅指定。元: render_card）。
pub fn render_card_sized(spec: &CardSpec, font: Option<&TextFont>, card_w: u32) -> Vec<u8> {
    let w = card_w;
    let h = (w as f64 * CARD_H as f64 / CARD_W as f64) as u32;
    let mut img = new_canvas(w + PAD * 2, h + PAD * 2, BG);
    paint_card(&mut img, PAD as i32, PAD as i32, w, h, Some(spec), font);
    to_png_bytes(&img)
}

/// カードの並びを描く（元: render_card_hand）。
/// 枚数が多いときは左上隅が見える幅で重ね、それでも横幅に
/// 収まらない場合は複数行に折り返す。
pub fn render_card_hand(
    cards: &[Option<CardSpec>],
    title: Option<&str>,
    font: Option<&TextFont>,
) -> Vec<u8> {
    render_card_hand_sized(cards, title, font, CARD_W, 1024)
}

/// カードの並びを描く（幅指定。元: render_card_hand）。
pub fn render_card_hand_sized(
    cards: &[Option<CardSpec>],
    title: Option<&str>,
    font: Option<&TextFont>,
    card_w: u32,
    max_width: u32,
) -> Vec<u8> {
    let w = card_w;
    let h = (w as f64 * CARD_H as f64 / CARD_W as f64) as u32;
    let title_h = if title.is_some() { 30 } else { 0 };
    // 1行に入る最大枚数（重ねても隅表示が読める最小ステップ 34px を確保）
    let min_step = 34i32;
    let per_row = (((max_width - PAD * 2 - w) as i32 / min_step) + 1).max(1) as usize;
    let rows: Vec<&[Option<CardSpec>]> = if cards.is_empty() {
        vec![&[][..]]
    } else {
        cards.chunks(per_row).collect()
    };
    let width = if cards.len() > 1 {
        max_width
    } else {
        PAD * 2 + w
    };
    let height = PAD + title_h + rows.len() as u32 * h + (rows.len() as u32 - 1) * GAP + PAD;
    let mut img = new_canvas(width.max(120), height.max(80), BG);
    if let (Some(title), Some(font)) = (title, font) {
        draw_text(
            &mut img,
            PAD as i32,
            PAD as i32,
            title,
            font,
            20.0,
            rgba(FG),
        );
    }
    let mut y = (PAD + title_h) as i32;
    for row in &rows {
        let n = row.len() as i32;
        let step = if n <= 1 {
            w as i32 + GAP as i32
        } else {
            let fitted = (max_width - PAD * 2 - w) as i32 / (n - 1);
            (w as i32 + GAP as i32).min(fitted).max(min_step)
        };
        let row_w = w as i32 + step * (n - 1);
        let mut x = if n > 1 {
            PAD as i32 + ((max_width - PAD * 2 - row_w as u32) / 2) as i32
        } else {
            PAD as i32
        };
        for spec in row.iter() {
            paint_card(&mut img, x, y, w, h, spec.as_ref(), font);
            x += step;
        }
        y += h as i32 + GAP as i32;
    }
    to_png_bytes(&img)
}

/// 伏せたカードの山を描く（元: render_card_pile）。
/// 受けるのは枚数だけ。カードの中身は引数に存在しないので、共有画像に
/// 秘匿情報が混入する余地が構造的に無い。
pub fn render_card_pile(count: usize, label: Option<&str>, font: Option<&TextFont>) -> Vec<u8> {
    let w = CARD_W;
    let h = (w as f64 * CARD_H as f64 / CARD_W as f64) as u32;
    let fan = 14i32;
    let width = w + fan as u32 * 2 + 190 + PAD * 2;
    let height = h + fan as u32 + PAD * 2;
    let mut img = new_canvas(width, height.max(120), BG);
    for i in 0..3 {
        paint_card(
            &mut img,
            PAD as i32 + i * fan,
            PAD as i32 + (2 - i) * (fan / 2),
            w,
            h,
            None,
            font,
        );
    }
    if let Some(font) = font {
        let tx = PAD as i32 + w as i32 + fan * 2 + 22;
        draw_text_centered(
            &mut img,
            tx + 80,
            PAD as i32 + (h / 2) as i32 - 18,
            &format!("{count}枚"),
            font,
            40.0,
            rgba(FG),
        );
        if let Some(label) = label {
            draw_text_centered(
                &mut img,
                tx + 80,
                PAD as i32 + (h / 2) as i32 + 26,
                label,
                font,
                19.0,
                rgba((170, 178, 195)),
            );
        }
    }
    to_png_bytes(&img)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_validation() {
        assert_eq!(
            card_spec("10", "h"),
            Some(("10".to_string(), "H".to_string()))
        );
        assert_eq!(card_spec("1", "S"), None);
        assert_eq!(card_spec("A", "X"), None);
        assert_eq!(suited_card_spec("DK", "JOKER"), card_spec("K", "D"));
        assert_eq!(suited_card_spec("JOKER", "JOKER"), Some(card_joker()));
    }

    #[test]
    fn render_sizes_match_python() {
        // フォント無しでも図形は描ける。寸法は PIL 版の計算式に一致する。
        let single = render_card_sized(&card_spec("A", "S").unwrap(), None, 168);
        let img = image::load_from_memory(&single).unwrap();
        assert_eq!((img.width(), img.height()), (192, 259));

        let pile = render_card_pile(7, Some("場のカード"), None);
        let img = image::load_from_memory(&pile).unwrap();
        assert_eq!((img.width(), img.height()), (346, 184));

        let hand = render_card_hand(
            &[Some(card_spec("A", "S").unwrap()), Some(card_joker()), None],
            Some("あなたの手札"),
            None,
        );
        let img = image::load_from_memory(&hand).unwrap();
        assert_eq!((img.width(), img.height()), (1024, 200));
    }
}
