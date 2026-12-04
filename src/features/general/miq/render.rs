//! MIQ の描画基盤と quote (従来) / GIF レンダラ。
//!
//! 元: core/general/miq/miq.py の _miq_fallback_fonts / _miq_unit_font /
//!     _miq_unit_width / _miq_draw_units_line / _miq_draw_centered /
//!     _miq_draw_name_units / _miq_open_avatar / render_miq_frames /
//!     render_miq_png、core/general/miq/miq_styles.py の render_miq_gif。
//!
//! Python 版との主な差分:
//! - カラー絵文字 (Noto Color Emoji のビットマップフォント) は
//!   ab_glyph では描けないため、単位はフォントチェーンで描けるもの
//!   だけを描き、描けない単位は落とす (□ にはしない。Python 版で
//!   絵文字フォントが無い環境の挙動に近い)。
//! - フォントは TextFont (FontArc) でサイズ非依存に保持するため、
//!   チェーンは (パス, サイズ) でなくパス単位で組む。
//! - テキスト計測は ab_glyph の advance 基準で、PIL (FreeType) の
//!   textlength とピクセル単位では一致しない (shared::image と同じ)。
//! - GIF の disposal は image クレートの Frame に指定手段が無いため
//!   既定のまま (見た目への影響は通常ない)。
//! - ウォーターマークの _levelup_safe_name 変換は行わない
//!   (BOT のユーザー名は通常そのまま描ける)。

use std::rc::Rc;

use ab_glyph::Font as _;
use image::codecs::gif::{GifDecoder, GifEncoder, Repeat};
use image::imageops;
use image::{AnimationDecoder, Delay, Frame, GrayImage, Rgba, RgbaImage};
use rand::SeedableRng;

use crate::logic::general::miq::prefs::RenderOptions;
use crate::logic::general::miq::text::{self, fit, split_units, unit_bases, UnitMetrics};
use crate::logic::general::miq::{formats::MIQ_THEMES, text::Rgb};
use crate::shared::image::{draw_text, TextFont};

pub const W: i32 = 1200;
pub const H: i32 = 630;
pub const NEW_W: i32 = 1200;
pub const NEW_H: i32 = 675;

pub fn rgba(c: Rgb, a: u8) -> Rgba<u8> {
    Rgba([
        c.0.clamp(0, 255) as u8,
        c.1.clamp(0, 255) as u8,
        c.2.clamp(0, 255) as u8,
        a,
    ])
}

pub fn rgb_img(width: u32, height: u32, color: Rgb) -> RgbaImage {
    RgbaImage::from_pixel(width, height, rgba(color, 255))
}

// ------------------------------------------------------------
// フォントチェーンと単位計測 (_miq_fallback_fonts / _miq_unit_font)
// ------------------------------------------------------------

/// 描画用フォント列。先頭が主フォントで、単位ごとに最初に
/// その文字を持つフォントで描く (Python 版の chain と同じ役割)。
#[derive(Debug, Clone)]
pub struct FontChain {
    pub fonts: Vec<TextFont>,
}

impl FontChain {
    pub fn primary(&self) -> Option<&TextFont> {
        self.fonts.first()
    }

    /// フォントが文字列の全文字を持つか (フォントカバレッジ)。
    pub fn covers(font: &TextFont, text: &str) -> bool {
        let font = font.font();
        text.chars()
            .all(|c| font.glyph_id(c) != ab_glyph::GlyphId(0))
    }

    /// 単位を描けるフォントを返す (_miq_unit_font の font 経路)。
    /// 描けるフォントが無ければ None (単位は落とされる)。
    pub fn unit_font(&self, unit: &str) -> Option<&TextFont> {
        let bases = unit_bases(unit);
        let bases = if bases.is_empty() { unit } else { &bases };
        self.fonts.iter().find(|font| Self::covers(font, bases))
    }

    pub fn metrics(&self, size: i64) -> MiqMetrics {
        MiqMetrics {
            chain: self.clone(),
            size: size as f32,
        }
    }

    pub fn metrics_rc(self: &Rc<Self>, size: i64) -> MiqMetrics {
        MiqMetrics {
            chain: (**self).clone(),
            size: size as f32,
        }
    }
}

/// UnitMetrics の実装。サイズを持ち、チェーンで単位を測る。
#[derive(Debug, Clone)]
pub struct MiqMetrics {
    pub chain: FontChain,
    pub size: f32,
}

impl UnitMetrics for MiqMetrics {
    fn unit_width(&self, unit: &str) -> f64 {
        match self.chain.unit_font(unit) {
            Some(font) => {
                let bases = unit_bases(unit);
                let text = if bases.is_empty() { unit } else { &bases };
                font.text_width(text, self.size) as f64
            }
            None => 0.0,
        }
    }

    fn text_width(&self, text: &str) -> f64 {
        match self.chain.primary() {
            Some(font) => font.text_width(text, self.size) as f64,
            None => 0.0,
        }
    }

    /// カラー絵文字は描けないため常に false (単位はフォント経路に落ち、
    /// どのフォントにも無ければ幅0で落とされる)。
    fn is_emoji(&self, _unit: &str) -> bool {
        false
    }
}

/// fit_units の呼び出しラッパ (metrics_for_size をチェーンから作る)。
pub fn fit_units(
    chain: &FontChain,
    text: &str,
    max_w: f64,
    max_h: f64,
    max_size: i64,
    min_size: i64,
    lh_factor: f64,
) -> (Vec<Vec<(String, f64)>>, i64, i64) {
    let chain = chain.clone();
    text::fit_units(
        text,
        max_w,
        max_h,
        max_size,
        min_size,
        lh_factor,
        &move |size| -> Box<dyn text::UnitMetrics> { Box::new(chain.metrics(size)) },
    )
}

/// _miq_fit (単一フォント計測の折り返し+サイズ調整)。
pub fn fit_plain(
    chain: &FontChain,
    text: &str,
    max_w: i64,
    max_h: i64,
    max_size: i64,
    min_size: i64,
) -> (Vec<String>, i64, i64) {
    let font = chain.primary().cloned();
    fit(
        text,
        max_w,
        max_h,
        max_size,
        min_size,
        &move |size, s| match &font {
            Some(font) => font.text_width(s, size as f32) as f64,
            None => 0.0,
        },
    )
}

/// 単位幅の合計 (_miq_units_width)。
pub fn units_width(chain: &FontChain, text: &str, size: i64) -> f64 {
    text::units_width(text, &chain.metrics(size))
}

/// 末尾切り捨て (_miq_truncate_units)。
pub fn truncate_units(
    chain: &FontChain,
    text: &str,
    size: i64,
    max_w: f64,
    ellipsis: bool,
) -> String {
    text::truncate_units(text, max_w, ellipsis, &chain.metrics(size))
}

// ------------------------------------------------------------
// テキスト描画
// ------------------------------------------------------------

/// 1単位を (x, y) 左上起点で描く。戻り値は使った幅。
#[allow(clippy::too_many_arguments)]
pub fn draw_unit(
    img: &mut RgbaImage,
    x: f32,
    y: f32,
    unit: &str,
    width: f64,
    chain: &FontChain,
    size: f32,
    color: Rgba<u8>,
    stroke_width: i32,
) -> f64 {
    if width <= 0.0 {
        return 0.0;
    }
    let Some(font) = chain.unit_font(unit) else {
        return width;
    };
    let bases = unit_bases(unit);
    let text: &str = if bases.is_empty() { unit } else { &bases };
    if stroke_width > 0 {
        // PIL の stroke は同色で周囲を太らせる。近傍オフセット描画で近似する。
        for dy in -stroke_width..=stroke_width {
            for dx in -stroke_width..=stroke_width {
                if dx == 0 && dy == 0 {
                    continue;
                }
                draw_text(
                    img,
                    x.round() as i32 + dx,
                    y.round() as i32 + dy,
                    text,
                    font,
                    size,
                    color,
                );
            }
        }
    }
    draw_text(
        img,
        x.round() as i32,
        y.round() as i32,
        text,
        font,
        size,
        color,
    );
    width
}

/// 折り返し済みの1行 (単位列) を左揃えで描く (_miq_draw_units_line)。
#[allow(clippy::too_many_arguments)]
pub fn draw_units_line(
    img: &mut RgbaImage,
    x: f32,
    y: f32,
    line: &[(String, f64)],
    chain: &FontChain,
    size: i64,
    color: Rgba<u8>,
    stroke_width: i32,
) {
    let mut cx = x;
    for (unit, w) in line {
        draw_unit(
            img,
            cx,
            y,
            unit,
            *w,
            chain,
            size as f32,
            color,
            stroke_width,
        );
        cx += *w as f32;
    }
}

/// 中央揃えで1行 (文字列) を描く (_miq_draw_centered)。
#[allow(clippy::too_many_arguments)]
pub fn draw_centered(
    img: &mut RgbaImage,
    cx: f32,
    y: f32,
    text: &str,
    chain: &FontChain,
    size: i64,
    color: Rgba<u8>,
    stroke_width: i32,
) {
    if text.is_empty() {
        return;
    }
    let metrics = chain.metrics(size);
    let units = split_units(text);
    let widths: Vec<f64> = units.iter().map(|u| metrics.unit_width(u)).collect();
    let total: f64 = widths.iter().sum();
    let mut x = cx - (total / 2.0) as f32;
    for (unit, w) in units.iter().zip(&widths) {
        if *w > 0.0 {
            draw_unit(img, x, y, unit, *w, chain, size as f32, color, stroke_width);
        }
        x += *w as f32;
    }
}

/// 名前の描画位置アンカー (PIL の anchor 相当)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    /// 左上 (la)。
    La,
    /// 左・上下中央 (lm)。
    Lm,
    /// 中央・上 (ma)。
    Ma,
    /// 中央・上下中央 (mm)。
    Mm,
    /// 右・上 (ra)。
    Ra,
}

/// 名前を単位フォールバックで描く (_miq_draw_name_units)。
#[allow(clippy::too_many_arguments)]
pub fn draw_name_units(
    img: &mut RgbaImage,
    x: f32,
    y: f32,
    anchor: Anchor,
    text: &str,
    chain: &FontChain,
    size: i64,
    color: Rgba<u8>,
    stroke_width: i32,
) {
    if text.is_empty() {
        return;
    }
    let metrics = chain.metrics(size);
    let w = text::units_width(text, &metrics) as f32;
    let x0 = match anchor {
        Anchor::La | Anchor::Lm => x,
        Anchor::Ma | Anchor::Mm => x - w / 2.0,
        Anchor::Ra => x - w,
    };
    let y0 = match anchor {
        Anchor::Lm | Anchor::Mm => {
            let font = chain.primary();
            let lh = font
                .map(|f| f.line_height(size as f32))
                .unwrap_or(size as f32);
            y - lh / 2.0
        }
        _ => y,
    };
    let units = split_units(text);
    let mut cx = x0;
    for unit in &units {
        let uw = metrics.unit_width(unit);
        if uw > 0.0 {
            draw_unit(
                img,
                cx,
                y0,
                unit,
                uw,
                chain,
                size as f32,
                color,
                stroke_width,
            );
        }
        cx += uw as f32;
    }
}

/// 単一フォントの素のテキスト描画 (PIL の draw.text 相当)。
/// anchor は la / ls / rs / ma / lm / mm / ra のみ対応する。
#[allow(clippy::too_many_arguments)]
pub fn draw_plain(
    img: &mut RgbaImage,
    x: f32,
    y: f32,
    anchor: &str,
    text: &str,
    font: Option<&TextFont>,
    size: i64,
    color: Rgba<u8>,
    stroke_width: i32,
) {
    let Some(font) = font else {
        return;
    };
    if text.is_empty() {
        return;
    }
    let w = font.text_width(text, size as f32);
    let lh = font.line_height(size as f32);
    let (x0, y0) = match anchor {
        "ma" | "mm" => (x - w / 2.0, if anchor == "mm" { y - lh / 2.0 } else { y }),
        "lm" => (x, y - lh / 2.0),
        "ra" => (x - w, y),
        "ls" => (x, y - lh),
        "rs" => (x - w, y - lh),
        _ => (x, y),
    };
    if stroke_width > 0 {
        for dy in -stroke_width..=stroke_width {
            for dx in -stroke_width..=stroke_width {
                if dx == 0 && dy == 0 {
                    continue;
                }
                draw_text(
                    img,
                    x0.round() as i32 + dx,
                    y0.round() as i32 + dy,
                    text,
                    font,
                    size as f32,
                    color,
                );
            }
        }
    }
    draw_text(
        img,
        x0.round() as i32,
        y0.round() as i32,
        text,
        font,
        size as f32,
        color,
    );
}

// ------------------------------------------------------------
// 図形描画 (PIL の ImageDraw 相当、αブレンドつき)
// ------------------------------------------------------------

/// 1ピクセルを α ブレンドで描く (範囲外は無視)。
pub fn blend_px(img: &mut RgbaImage, x: i32, y: i32, color: Rgba<u8>) {
    if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
        return;
    }
    let dst = img.get_pixel_mut(x as u32, y as u32);
    let a = color.0[3] as u32;
    if a == 255 {
        *dst = color;
        return;
    }
    if a == 0 {
        return;
    }
    let da = dst.0[3] as u32;
    let out_a = a + da * (255 - a) / 255;
    if out_a == 0 {
        *dst = Rgba([0, 0, 0, 0]);
        return;
    }
    let mut px = [0u8; 4];
    for i in 0..3 {
        px[i] = ((color.0[i] as u32 * a + dst.0[i] as u32 * da * (255 - a) / 255) / out_a) as u8;
    }
    px[3] = out_a as u8;
    *dst = Rgba(px);
}

/// 塗りつぶし円 (中心+半径)。線の太さ付けやドットに使う。
pub fn fill_circle(img: &mut RgbaImage, cx: f32, cy: f32, r: f32, color: Rgba<u8>) {
    let r2 = r * r;
    let x0 = (cx - r).floor() as i32;
    let x1 = (cx + r).ceil() as i32;
    let y0 = (cy - r).floor() as i32;
    let y1 = (cy + r).ceil() as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            if dx * dx + dy * dy <= r2 {
                blend_px(img, x, y, color);
            }
        }
    }
}

/// 線分を太さつきで描く (端点は丸くする)。
pub fn draw_line(
    img: &mut RgbaImage,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    color: Rgba<u8>,
    width: i32,
) {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let len = (dx * dx + dy * dy).sqrt();
    let steps = (len.ceil() as i32).max(1);
    let r = (width as f32) / 2.0;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        fill_circle(img, x0 + dx * t, y0 + dy * t, r, color);
    }
}

/// 矩形 [x0, y0, x1, y1] (両端含む、PIL 形式) の塗りつぶし。
pub fn fill_rect(img: &mut RgbaImage, x0: i32, y0: i32, x1: i32, y1: i32, color: Rgba<u8>) {
    for y in y0..=y1 {
        for x in x0..=x1 {
            blend_px(img, x, y, color);
        }
    }
}

/// 矩形の枠線 (内側に width ピクセル)。
pub fn outline_rect(
    img: &mut RgbaImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    color: Rgba<u8>,
    width: i32,
) {
    for i in 0..width {
        let (ax, ay, bx, by) = (x0 + i, y0 + i, x1 - i, y1 - i);
        if ax > bx || ay > by {
            break;
        }
        for x in ax..=bx {
            blend_px(img, x, ay, color);
            blend_px(img, x, by, color);
        }
        for y in ay..=by {
            blend_px(img, ax, y, color);
            blend_px(img, bx, y, color);
        }
    }
}

/// 楕円 [x0, y0, x1, y1] の塗りつぶし。
pub fn fill_ellipse(img: &mut RgbaImage, x0: f32, y0: f32, x1: f32, y1: f32, color: Rgba<u8>) {
    let cx = (x0 + x1) / 2.0;
    let cy = (y0 + y1) / 2.0;
    let rx = ((x1 - x0) / 2.0).abs().max(0.5);
    let ry = ((y1 - y0) / 2.0).abs().max(0.5);
    for y in y0.floor() as i32..=y1.ceil() as i32 {
        for x in x0.floor() as i32..=x1.ceil() as i32 {
            let dx = (x as f32 - cx) / rx;
            let dy = (y as f32 - cy) / ry;
            if dx * dx + dy * dy <= 1.0 {
                blend_px(img, x, y, color);
            }
        }
    }
}

/// 楕円の枠線 (width ピクセル分だけ内側の楕円との差分で描く近似)。
pub fn outline_ellipse(
    img: &mut RgbaImage,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    color: Rgba<u8>,
    width: i32,
) {
    let cx = (x0 + x1) / 2.0;
    let cy = (y0 + y1) / 2.0;
    let rx = ((x1 - x0) / 2.0).abs().max(0.5);
    let ry = ((y1 - y0) / 2.0).abs().max(0.5);
    let w = width as f32;
    for y in y0.floor() as i32..=y1.ceil() as i32 {
        for x in x0.floor() as i32..=x1.ceil() as i32 {
            let dx = (x as f32 - cx) / rx;
            let dy = (y as f32 - cy) / ry;
            let outer = dx * dx + dy * dy;
            let ix = (x as f32 - cx) / (rx - w).max(0.5);
            let iy = (y as f32 - cy) / (ry - w).max(0.5);
            let inner = ix * ix + iy * iy;
            if outer <= 1.0 && inner > 1.0 {
                blend_px(img, x, y, color);
            }
        }
    }
}

/// 多角形の塗りつぶし (偶奇規則のスキャンライン)。
pub fn fill_polygon(img: &mut RgbaImage, pts: &[(f32, f32)], color: Rgba<u8>) {
    if pts.len() < 3 {
        return;
    }
    let min_y = pts.iter().map(|p| p.1).fold(f32::MAX, f32::min).floor() as i32;
    let max_y = pts.iter().map(|p| p.1).fold(f32::MIN, f32::max).ceil() as i32;
    let n = pts.len();
    for y in min_y..=max_y {
        let yc = y as f32 + 0.5;
        let mut nodes: Vec<f32> = Vec::new();
        for i in 0..n {
            let (x0, y0) = pts[i];
            let (x1, y1) = pts[(i + 1) % n];
            if (y0 <= yc && y1 > yc) || (y1 <= yc && y0 > yc) {
                nodes.push(x0 + (yc - y0) / (y1 - y0) * (x1 - x0));
            }
        }
        nodes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        for pair in nodes.as_chunks::<2>().0 {
            let xa = pair[0].ceil() as i32;
            let xb = pair[1].floor() as i32;
            for x in xa..=xb {
                blend_px(img, x, y, color);
            }
        }
    }
}

/// 多角形の輪郭。
pub fn outline_polygon(img: &mut RgbaImage, pts: &[(f32, f32)], color: Rgba<u8>, width: i32) {
    if pts.len() < 2 {
        return;
    }
    for i in 0..pts.len() {
        let (x0, y0) = pts[i];
        let (x1, y1) = pts[(i + 1) % pts.len()];
        draw_line(img, x0, y0, x1, y1, color, width);
    }
}

/// 角丸矩形 (PIL の rounded_rectangle [x0,y0,x1,y1] 形式)。
/// fill / outline (width) の両方を指定できる。
#[allow(clippy::too_many_arguments)]
pub fn rounded_rect(
    img: &mut RgbaImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    radius: i32,
    fill: Option<Rgba<u8>>,
    outline: Option<(Rgba<u8>, i32)>,
) {
    let w = (x1 - x0 + 1).max(0);
    let h = (y1 - y0 + 1).max(0);
    let contains = |px: i32, py: i32, inset: i32| -> bool {
        let (ax, ay, bx, by) = (x0 + inset, y0 + inset, x1 - inset, y1 - inset);
        if px < ax || px > bx || py < ay || py > by {
            return false;
        }
        let r = (radius - inset).max(0) as f32;
        if r <= 0.0 {
            return true;
        }
        let cx = (px as f32).clamp(ax as f32 + r, bx as f32 - r);
        let cy = (py as f32).clamp(ay as f32 + r, by as f32 - r);
        let dx = px as f32 - cx;
        let dy = py as f32 - cy;
        dx * dx + dy * dy <= r * r
    };
    for y in y0..y0 + h {
        for x in x0..x0 + w {
            if !contains(x, y, 0) {
                continue;
            }
            if let Some(fill) = fill {
                blend_px(img, x, y, fill);
            }
            if let Some((color, width)) = outline {
                if !contains(x, y, width) {
                    blend_px(img, x, y, color);
                }
            }
        }
    }
}

// ------------------------------------------------------------
// 画像操作 (PIL の ImageOps / paste 相当)
// ------------------------------------------------------------

/// バイト列から画像を開く (_miq_open_avatar)。
/// 読めない/無い場合は (70, 70, 78) の 512x512 プレースホルダ。
pub fn open_avatar(bytes: Option<&[u8]>) -> RgbaImage {
    if let Some(bytes) = bytes {
        if let Ok(img) = image::load_from_memory(bytes) {
            return img.to_rgba8();
        }
    }
    RgbaImage::from_pixel(512, 512, Rgba([70, 70, 78, 255]))
}

/// 中央クロップつきフィット (ImageOps.fit 相当)。
pub fn fit_crop(src: &RgbaImage, w: u32, h: u32) -> RgbaImage {
    let (sw, sh) = (src.width(), src.height());
    if sw == 0 || sh == 0 || w == 0 || h == 0 {
        return src.clone();
    }
    let scale = (w as f64 / sw as f64).max(h as f64 / sh as f64);
    let nw = ((sw as f64 * scale).round() as u32).max(w);
    let nh = ((sh as f64 * scale).round() as u32).max(h);
    let resized = imageops::resize(src, nw, nh, imageops::FilterType::Lanczos3);
    let x = (nw - w) / 2;
    let y = (nh - h) / 2;
    image::imageops::crop_imm(&resized, x, y, w, h).to_image()
}

/// 円形マスク (L 画像、内側 255)。
pub fn circle_mask(size: u32) -> GrayImage {
    let mut mask = GrayImage::new(size, size);
    let c = (size as f32 - 1.0) / 2.0;
    let r = size as f32 / 2.0;
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - c;
            let dy = y as f32 - c;
            if dx * dx + dy * dy <= r * r {
                mask.put_pixel(x, y, image::Luma([255]));
            }
        }
    }
    mask
}

/// 角丸マスク (L 画像)。
pub fn rounded_mask(w: u32, h: u32, radius: u32) -> GrayImage {
    let mut mask = GrayImage::new(w, h);
    let r = (radius as f32).min(w as f32 / 2.0).min(h as f32 / 2.0);
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let cx = (x as f32).clamp(r, w as f32 - 1.0 - r);
            let cy = (y as f32).clamp(r, h as f32 - 1.0 - r);
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            if dx * dx + dy * dy <= r * r {
                mask.put_pixel(x as u32, y as u32, image::Luma([255]));
            }
        }
    }
    mask
}

/// マスクつき貼り付け (PIL の paste(mask=...) 相当、αブレンド)。
pub fn paste_masked(dst: &mut RgbaImage, src: &RgbaImage, x: i32, y: i32, mask: &GrayImage) {
    for sy in 0..src.height() as i32 {
        for sx in 0..src.width() as i32 {
            let m = mask.get_pixel(sx as u32, sy as u32).0[0] as u32;
            if m == 0 {
                continue;
            }
            let px = src.get_pixel(sx as u32, sy as u32);
            let a = px.0[3] as u32 * m / 255;
            blend_px(
                dst,
                x + sx,
                y + sy,
                Rgba([px.0[0], px.0[1], px.0[2], a as u8]),
            );
        }
    }
}

/// αつき画像をそのまま貼る (PIL の paste(img, mask=img) 相当)。
pub fn paste_alpha(dst: &mut RgbaImage, src: &RgbaImage, x: i32, y: i32) {
    for sy in 0..src.height() as i32 {
        for sx in 0..src.width() as i32 {
            let px = *src.get_pixel(sx as u32, sy as u32);
            blend_px(dst, x + sx, y + sy, px);
        }
    }
}

/// 不透明に貼る (PIL の paste 相当、αは無視して RGB を置く)。
pub fn paste_opaque(dst: &mut RgbaImage, src: &RgbaImage, x: i32, y: i32) {
    for sy in 0..src.height() as i32 {
        for sx in 0..src.width() as i32 {
            let dx = x + sx;
            let dy = y + sy;
            if dx < 0 || dy < 0 || dx >= dst.width() as i32 || dy >= dst.height() as i32 {
                continue;
            }
            let px = src.get_pixel(sx as u32, sy as u32);
            dst.put_pixel(dx as u32, dy as u32, Rgba([px.0[0], px.0[1], px.0[2], 255]));
        }
    }
}

/// 丸アバター (_miq_circle_avatar)。
pub fn circle_avatar(bytes: Option<&[u8]>, size: u32) -> RgbaImage {
    let src = open_avatar(bytes);
    let mut av = fit_crop(&src, size, size);
    let mask = circle_mask(size);
    for y in 0..size {
        for x in 0..size {
            let m = mask.get_pixel(x, y).0[0];
            let px = av.get_pixel_mut(x, y);
            px.0[3] = (px.0[3] as u32 * m as u32 / 255) as u8;
        }
    }
    av
}

/// 角丸アバター (_miq_rounded_avatar)。
pub fn rounded_avatar(bytes: Option<&[u8]>, size: u32, radius: u32) -> RgbaImage {
    let src = open_avatar(bytes);
    let mut av = fit_crop(&src, size, size);
    let mask = rounded_mask(size, size, radius);
    for y in 0..size {
        for x in 0..size {
            let m = mask.get_pixel(x, y).0[0];
            let px = av.get_pixel_mut(x, y);
            px.0[3] = (px.0[3] as u32 * m as u32 / 255) as u8;
        }
    }
    av
}

/// 縦グラデーション画像を作る。
pub fn vertical_gradient(w: u32, h: u32, top: Rgb, bottom: Rgb) -> RgbaImage {
    let mut img = RgbaImage::new(w, h);
    for y in 0..h {
        let t = if h <= 1 {
            0.0
        } else {
            y as f64 / (h - 1) as f64
        };
        let c = text::mix(top, bottom, t);
        for x in 0..w {
            img.put_pixel(x, y, rgba(c, 255));
        }
    }
    img
}

/// 横グラデーション (複数 stops の補間)。
pub fn horizontal_gradient(w: u32, h: u32, stops: &[Rgb]) -> RgbaImage {
    let mut img = RgbaImage::new(w, h);
    if stops.is_empty() {
        return img;
    }
    for x in 0..w {
        let t = if w <= 1 {
            0.0
        } else {
            x as f64 / (w - 1) as f64
        };
        let pos = t * (stops.len() - 1) as f64;
        let i0 = (pos.floor() as usize).min(stops.len() - 2);
        let c = if stops.len() == 1 {
            stops[0]
        } else {
            text::mix(stops[i0], stops[i0 + 1], pos - i0 as f64)
        };
        for y in 0..h {
            img.put_pixel(x, y, rgba(c, 255));
        }
    }
    img
}

/// ガウシアンぼかし (PIL の GaussianBlur 相当)。
/// 大きな σ では縮小してからぼかして戻す (見た目はほぼ同等で、
/// image クレートの素朴な実装だと σ に比例して重くなるための対策)。
pub fn blur(img: &RgbaImage, sigma: f32) -> RgbaImage {
    if sigma <= 16.0 || img.width() < 8 || img.height() < 8 {
        return imageops::blur(img, sigma);
    }
    let factor = (sigma / 16.0).ceil() as u32;
    let small = imageops::resize(
        img,
        (img.width() / factor).max(1),
        (img.height() / factor).max(1),
        imageops::FilterType::Triangle,
    );
    let blurred = imageops::blur(&small, sigma / factor as f32);
    imageops::resize(
        &blurred,
        img.width(),
        img.height(),
        imageops::FilterType::Triangle,
    )
}

/// グレースケール化して RGBA に戻す (ImageOps.grayscale().convert 相当)。
pub fn to_grayscale(img: &RgbaImage) -> RgbaImage {
    let gray = imageops::grayscale(img);
    let mut out = RgbaImage::new(img.width(), img.height());
    for (x, y, px) in out.enumerate_pixels_mut() {
        let g = gray.get_pixel(x, y).0[0];
        *px = Rgba([g, g, g, 255]);
    }
    out
}

/// PNG バイト列にする (_miq_save_png)。
pub fn save_png(img: &RgbaImage) -> Vec<u8> {
    crate::shared::image::to_png_bytes(img)
}

/// テーマ (背景, 前景) を引く。未知キーは bw。
pub fn theme_colors(theme: &str) -> (Rgb, Rgb) {
    for (key, _label, _emoji, bg, fg) in MIQ_THEMES {
        if *key == theme {
            return (
                (bg.0 as i64, bg.1 as i64, bg.2 as i64),
                (fg.0 as i64, fg.1 as i64, fg.2 as i64),
            );
        }
    }
    ((0, 0, 0), (255, 255, 255))
}

/// 決定的乱数 (本文+ソルトの MD5 種 → StdRng)。
/// Python 版 random.Random の列とは一致しない (分布・範囲は同一)。
pub fn det_rng(text: &str, salt: &str) -> rand::rngs::StdRng {
    rand::rngs::StdRng::seed_from_u64(crate::logic::general::miq::rng_seed(text, salt))
}

// ------------------------------------------------------------
// quote (従来) レンダラ (render_miq_frames / render_miq_png)
// ------------------------------------------------------------

/// アバターのフレームごとに引用画像を合成する (render_miq_frames)。
/// frames はアバター画像 (RGBA) の列。戻り値は合成済み画像の列。
pub fn render_miq_frames(
    frames: &[RgbaImage],
    text: &str,
    name: &str,
    username: &str,
    chain: &FontChain,
    opts: &RenderOptions,
) -> Vec<RgbaImage> {
    let (bg, theme_fg) = theme_colors(&opts.theme);
    let dark_bg = text::lum(bg) < 128.0;
    let mut fg = theme_fg;
    if opts.color_text {
        if let Some(first) = frames.first() {
            let tiny = imageops::resize(first, 1, 1, imageops::FilterType::Triangle);
            let px = tiny.get_pixel(0, 0);
            fg = text::contrast((px.0[0] as i64, px.0[1] as i64, px.0[2] as i64), dark_bg);
        }
    }
    let sub = text::mix(fg, bg, 0.42);

    // ---- 文字レイヤ (全フレーム共通) ----
    let mut layer = RgbaImage::new(W as u32, H as u32);
    let (cx, text_w) = if opts.full {
        (W / 2, 960)
    } else {
        let side = W - H;
        (if opts.flip { side / 2 } else { H + side / 2 }, side - 80)
    };
    let shown_name = {
        let n = text::display_text(Some(name));
        if !n.is_empty() {
            n
        } else {
            let u = text::display_text(Some(username));
            if u.is_empty() {
                "unknown".to_string()
            } else {
                u
            }
        }
    };
    let shown_user = text::display_text(Some(username));

    let (lines, lh, size) = fit_plain(chain, text, text_w as i64, 350, 72, 22);
    let mut name_size: i64 = 34;
    while name_size > 18
        && units_width(chain, &format!("- {shown_name}"), name_size) > text_w as f64
    {
        name_size -= 2;
    }
    let name_lh = (name_size as f64 * 1.4) as i64;
    let user_lh = 32;
    let gap = 26;
    let block_h =
        lines.len() as i64 * lh + gap + name_lh + if shown_user.is_empty() { 0 } else { user_lh };
    let mut y: i64 = ((H as i64 - block_h) / 2).max(24);

    let sw = if opts.bold { (size / 36).max(1) } else { 0 };
    let fg4 = rgba(fg, 255);
    for line in &lines {
        if !line.is_empty() {
            draw_centered(
                &mut layer, cx as f32, y as f32, line, chain, size, fg4, sw as i32,
            );
        }
        y += lh;
    }
    y += gap;
    let nsw = if opts.bold { 1 } else { 0 };
    draw_centered(
        &mut layer,
        cx as f32,
        y as f32,
        &format!("- {shown_name}"),
        chain,
        name_size,
        fg4,
        nsw,
    );
    y += name_lh;
    if !shown_user.is_empty() {
        draw_centered(
            &mut layer,
            cx as f32,
            y as f32,
            &format!("@{shown_user}"),
            chain,
            22,
            rgba(sub, 255),
            0,
        );
    }
    if !opts.watermark.is_empty() {
        if let Some(font) = chain.primary() {
            if opts.flip && !opts.full {
                draw_plain(
                    &mut layer,
                    24.0,
                    (H - 18) as f32,
                    "ls",
                    &opts.watermark,
                    Some(font),
                    20,
                    rgba(sub, 255),
                    0,
                );
            } else {
                draw_plain(
                    &mut layer,
                    (W - 24) as f32,
                    (H - 18) as f32,
                    "rs",
                    &opts.watermark,
                    Some(font),
                    20,
                    rgba(sub, 255),
                    0,
                );
            }
        }
    }

    // ---- アバターのフェード用マスク (通常レイアウトのみ) ----
    let mask = if opts.full {
        None
    } else {
        let mut m = GrayImage::new(H as u32, H as u32);
        for x in 0..H {
            let t = x as f64 / (H - 1) as f64;
            let a = if t <= 0.32 {
                255.0
            } else {
                255.0 * (1.0 - (t - 0.32) / 0.68).max(0.0).powf(1.15)
            };
            let px = if opts.flip { H - 1 - x } else { x };
            for yy in 0..H {
                m.put_pixel(px as u32, yy as u32, image::Luma([a as u8]));
            }
        }
        Some(m)
    };

    let mut out = Vec::new();
    for frame in frames {
        // α持ちは背景色の上に合成して RGB 化する
        let mut av = rgb_img(frame.width(), frame.height(), bg);
        paste_alpha(&mut av, frame, 0, 0);
        if opts.grayscale {
            av = to_grayscale(&av);
        }
        let mut base;
        if opts.full {
            let fitted = fit_crop(&av, W as u32, H as u32);
            base = rgb_img(W as u32, H as u32, bg);
            for (x, y, px) in base.enumerate_pixels_mut() {
                let src = fitted.get_pixel(x, y);
                let c = text::mix(
                    (src.0[0] as i64, src.0[1] as i64, src.0[2] as i64),
                    bg,
                    0.74,
                );
                *px = rgba(c, 255);
            }
        } else {
            let fitted = fit_crop(&av, H as u32, H as u32);
            base = rgb_img(W as u32, H as u32, bg);
            let x = if opts.flip { W - H } else { 0 };
            if let Some(mask) = &mask {
                paste_masked(&mut base, &fitted, x, 0, mask);
            }
        }
        paste_alpha(&mut base, &layer, 0, 0);
        out.push(base);
    }
    out
}

/// 引用画像 (PNG) を作る (render_miq_png)。
pub fn render_miq_png(
    avatar_bytes: Option<&[u8]>,
    text: &str,
    name: &str,
    username: &str,
    chain: &FontChain,
    opts: &RenderOptions,
) -> Vec<u8> {
    let src = open_avatar(avatar_bytes);
    let frames = render_miq_frames(&[src], text, name, username, chain, opts);
    save_png(&frames[0])
}

/// 引用画像 (GIF) を作る (render_miq_gif)。
/// アバターが GIF アニメなら動く GIF、静止画なら1フレームの GIF。
/// サイズ超過時は段階的に縮小する。
pub fn render_miq_gif(
    avatar_bytes: Option<&[u8]>,
    text: &str,
    name: &str,
    username: &str,
    chain: &FontChain,
    opts: &RenderOptions,
    max_bytes: usize,
) -> Vec<u8> {
    // フレームと表示時間を取り出す
    let mut raw: Vec<RgbaImage> = Vec::new();
    let mut durs: Vec<i64> = Vec::new();
    if let Some(bytes) = avatar_bytes {
        let decoder = GifDecoder::new(std::io::Cursor::new(bytes));
        if let Ok(decoder) = decoder {
            if let Ok(frames) = decoder.into_frames().collect_frames() {
                for frame in frames.into_iter().take(120) {
                    let (num, den) = frame.delay().numer_denom_ms();
                    let ms = num.checked_div(den).unwrap_or(0);
                    durs.push(if ms == 0 { 80 } else { ms as i64 });
                    raw.push(frame.into_buffer());
                }
            }
        }
    }
    if raw.is_empty() {
        raw.push(open_avatar(avatar_bytes));
        durs.push(100);
    }
    let (indices, picked_durs) = crate::logic::general::miq::gif_frame_plan(&durs);
    let picked: Vec<RgbaImage> = indices.iter().map(|&i| raw[i].clone()).collect();
    let frames = render_miq_frames(&picked, text, name, username, chain, opts);

    let mut data: Vec<u8> = Vec::new();
    for width in [800u32, 600, 420] {
        let height = (width as f64 * H as f64 / W as f64).round() as u32;
        let small: Vec<RgbaImage> = frames
            .iter()
            .map(|f| imageops::resize(f, width, height, imageops::FilterType::Lanczos3))
            .collect();
        let mut buf: Vec<u8> = Vec::new();
        {
            let mut encoder = GifEncoder::new_with_speed(&mut buf, 10);
            let _ = encoder.set_repeat(Repeat::Infinite);
            let gif_frames: Vec<Frame> = small
                .into_iter()
                .zip(picked_durs.iter())
                .map(|(buffer, &ms)| {
                    Frame::from_parts(buffer, 0, 0, Delay::from_numer_denom_ms(ms as u32, 1))
                })
                .collect();
            if encoder.encode_frames(gif_frames).is_err() {
                return data;
            }
        }
        data = buf;
        if data.len() <= max_bytes {
            break;
        }
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_chain() -> Option<FontChain> {
        let path = std::path::Path::new("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf");
        let font = TextFont::load(path)?;
        Some(FontChain { fonts: vec![font] })
    }

    fn test_opts() -> RenderOptions {
        RenderOptions {
            watermark: "testbot".to_string(),
            grayscale: true,
            color_text: false,
            flip: false,
            bold: false,
            full: false,
            font_path: None,
            theme: "bw".to_string(),
            format: "quote".to_string(),
        }
    }

    #[test]
    fn quote_png_renders() {
        let Some(chain) = test_chain() else {
            return; // フォントの無い環境ではスキップ
        };
        let png = render_miq_png(
            None,
            "Hello MIQ world",
            "Alice",
            "alice",
            &chain,
            &test_opts(),
        );
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let img = image::load_from_memory(&png).unwrap();
        assert_eq!(img.width(), 1200);
        assert_eq!(img.height(), 630);
    }

    #[test]
    fn quote_full_and_flip_render() {
        let Some(chain) = test_chain() else {
            return;
        };
        let mut opts = test_opts();
        opts.full = true;
        let png = render_miq_png(None, "full layout", "Bob", "bob", &chain, &opts);
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        opts.full = false;
        opts.flip = true;
        let png = render_miq_png(None, "flipped", "Bob", "bob", &chain, &opts);
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    }

    #[test]
    fn gif_renders_single_frame() {
        let Some(chain) = test_chain() else {
            return;
        };
        let gif = render_miq_gif(
            None,
            "static",
            "Alice",
            "alice",
            &chain,
            &test_opts(),
            8 * 1024 * 1024,
        );
        assert_eq!(&gif[..6], b"GIF89a");
    }

    #[test]
    fn metrics_drop_uncoverable_units() {
        let Some(chain) = test_chain() else {
            return;
        };
        let metrics = chain.metrics(20);
        // DejaVu にある ASCII は幅を持ち、日本語は持たない (この環境では
        // チェーンに日本語フォントが無いため落とされる)
        assert!(metrics.unit_width("A") > 0.0);
        assert_eq!(metrics.unit_width("あ"), 0.0);
    }

    #[test]
    fn open_avatar_placeholder() {
        let img = open_avatar(None);
        assert_eq!(img.width(), 512);
        assert_eq!(img.get_pixel(0, 0).0, [70, 70, 78, 255]);
        let img = open_avatar(Some(b"not an image"));
        assert_eq!(img.get_pixel(0, 0).0, [70, 70, 78, 255]);
    }
}
