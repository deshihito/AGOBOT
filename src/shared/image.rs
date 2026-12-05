//! 画像描画の共通基盤（フォント読み込み・テキスト計測/描画・角丸
//! パネル描画・盤面画像キャッシュ）。
//! 元: core/game/hub/board_image.py（FONT_PATH / _font / _centered /
//! render_cached）と core/leaderboard_image.py（白基調テーマ /
//! _text_w / fit_text / fmt_int）、パス解決は core/paths.py
//! （DEFAULT_FONT_PATH = リポジトリ直下の font.ttf）。
//!
//! Python 版との対応:
//! - `TextFont::load` が ImageFont.truetype の試行（失敗したら None。
//!   Python 版は load_default へ落ちるが、Rust 側はフォント無しを
//!   呼び出し側へ明示する）。
//! - `TextFont::load_first` が leaderboard_image の候補順フォールバック
//!   （MPLUSRounded1c-Regular.ttf → font.ttf）。
//! - `draw_text_centered` が board_image._centered（textbbox の幅・高さで
//!   中心合わせ）。
//! - `RenderCache` が render_cached の LRU（プロセス全体で最大32件）。
//!
//! 既知の差分:
//! - テキスト計測は ab_glyph の advance + kerning で行う。PIL
//!   （FreeType）の textbbox とピクセル単位で完全には一致しない
//!   （ベアリングの扱いが異なるため、描画位置は最大で数ピクセル
//!   ずれることがある）。
//! - 角丸矩形は PIL の rounded_rectangle（両端を含む座標）と違い、
//!   x/y/幅/高さ（ピクセル数）で指定する。

use std::io::Cursor;
use std::path::Path;

use ab_glyph::{Font as _, FontArc, PxScale, ScaleFont};
use image::{ImageFormat, Rgba, RgbaImage};
use imageproc::drawing::draw_text_mut;

/// board_image の盤面テーマ（ダーク）。
pub mod board_theme {
    /// 盤面の背景色（board_image.BG）。
    pub const BG: (u8, u8, u8) = (24, 26, 32);
    /// 盤面の前景色（board_image.FG）。
    pub const FG: (u8, u8, u8) = (245, 245, 245);
    /// タイルの既定サイズ（board_image.TILE）。
    pub const TILE: u32 = 64;
    /// タイル間隔（board_image.GAP）。
    pub const GAP: u32 = 6;
    /// 余白（board_image.PAD）。
    pub const PAD: u32 = 12;
}

/// leaderboard_image の白基調テーマ。
pub mod board_white {
    /// ボード全体の背景。
    pub const BG: (u8, u8, u8) = (246, 247, 250);
    /// 行カードの背景。
    pub const CARD: (u8, u8, u8) = (255, 255, 255);
    /// カードの境界色。
    pub const CARD_BORDER: (u8, u8, u8) = (221, 225, 233);
    /// カードの影色。
    pub const SHADOW: (u8, u8, u8) = (230, 233, 240);
    /// 本文の文字色。
    pub const INK: (u8, u8, u8) = (27, 31, 42);
    /// 補助テキストの文字色。
    pub const MUTE: (u8, u8, u8) = (107, 114, 130);
    /// 進捗バーのトラック色。
    pub const TRACK: (u8, u8, u8) = (231, 234, 241);
    /// 1〜3位のメダル色（金・銀・銅）。
    pub const MEDAL_FILLS: [(u8, u8, u8); 3] = [(245, 197, 66), (203, 213, 225), (232, 168, 110)];
    /// メダル上の文字色。
    pub const MEDAL_INK: (u8, u8, u8) = (74, 56, 10);
    /// 1〜3位の順位文字色。
    pub const RANK_INKS: [(u8, u8, u8); 3] = [(184, 134, 11), (119, 130, 148), (176, 106, 54)];
    /// 既定のアクセントカラー。
    pub const DEFAULT_ACCENT: (u8, u8, u8) = (88, 101, 242);
    /// ボード幅。
    pub const BOARD_W: u32 = 1000;
    /// ヘッダー高さ。
    pub const HEADER_H: u32 = 68;
    /// 表彰台セクションの高さ。
    pub const PODIUM_H: u32 = 304;
    /// ランキング1行の高さ。
    pub const ROW_H: u32 = 92;
    /// セクション見出しの高さ。
    pub const SECTION_H: u32 = 52;
}

/// RGB 3つ組を不透明な Rgba へ変換する。
pub fn rgba(color: (u8, u8, u8)) -> Rgba<u8> {
    Rgba([color.0, color.1, color.2, 255])
}

/// 背景色で塗った RGBA キャンバスを作る（Image.new("RGB", ..., BG) 相当。
/// 盤面は PNG 化して送るため RGBA で統一する）。
pub fn new_canvas(width: u32, height: u32, bg: (u8, u8, u8)) -> RgbaImage {
    RgbaImage::from_pixel(width, height, rgba(bg))
}

/// 数値の桁区切りはカンマで統一する（leaderboard_image.fmt_int）。
pub fn fmt_int(value: i64) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut out = String::new();
    if value < 0 {
        out.push('-');
    }
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// TrueType フォント（ImageFont.truetype 相当）。
#[derive(Debug, Clone)]
pub struct TextFont {
    inner: FontArc,
}

impl TextFont {
    /// バイト列からフォントを作る。
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, ab_glyph::InvalidFont> {
        Ok(TextFont {
            inner: FontArc::try_from_vec(bytes)?,
        })
    }

    /// パスからフォントを読む。読めなければ None（Python 版は
    /// load_default へフォールバックするが、基盤層では明示する）。
    pub fn load(path: &Path) -> Option<Self> {
        let bytes = std::fs::read(path).ok()?;
        Self::from_bytes(bytes).ok()
    }

    /// 候補を順に試し、最初に読めたフォントを返す
    /// （leaderboard_image._font の候補順フォールバック）。
    pub fn load_first(paths: &[&Path]) -> Option<Self> {
        paths.iter().find_map(|path| Self::load(path))
    }

    pub fn font(&self) -> &FontArc {
        &self.inner
    }

    /// テキストの描画幅（draw.textbbox の幅相当）。advance と
    /// kerning の合計で測る。
    pub fn text_width(&self, text: &str, size: f32) -> f32 {
        let scaled = self.inner.as_scaled(PxScale::from(size));
        let mut width = 0.0f32;
        let mut prev = None;
        for c in text.chars() {
            let glyph = scaled.glyph_id(c);
            if let Some(prev_glyph) = prev {
                width += scaled.kern(prev_glyph, glyph);
            }
            width += scaled.h_advance(glyph);
            prev = Some(glyph);
        }
        width
    }

    /// 1行の高さ（ascent - descent）。
    pub fn line_height(&self, size: f32) -> f32 {
        let scaled = self.inner.as_scaled(PxScale::from(size));
        scaled.ascent() - scaled.descent()
    }
}

/// max_w に収まるよう末尾を「…」で切り詰める（leaderboard_image.fit_text）。
/// 収まる場合はそのまま返す。
pub fn fit_text(font: &TextFont, text: &str, size: f32, max_w: f32) -> String {
    if font.text_width(text, size) <= max_w {
        return text.to_string();
    }
    let ellipsis = "…";
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let candidate: String = chars[..mid].iter().collect::<String>() + ellipsis;
        if font.text_width(&candidate, size) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    chars[..lo].iter().collect::<String>() + ellipsis
}

/// 左上 (x, y) を起点にテキストを描く（draw.text 相当）。
pub fn draw_text(
    img: &mut RgbaImage,
    x: i32,
    y: i32,
    text: &str,
    font: &TextFont,
    size: f32,
    color: Rgba<u8>,
) {
    draw_text_mut(img, color, x, y, PxScale::from(size), &font.inner, text);
}

/// 中心 (cx, cy) にテキストを描く（board_image._centered 相当）。
pub fn draw_text_centered(
    img: &mut RgbaImage,
    cx: i32,
    cy: i32,
    text: &str,
    font: &TextFont,
    size: f32,
    color: Rgba<u8>,
) {
    let width = font.text_width(text, size);
    let height = font.line_height(size);
    let x = (cx as f32 - width / 2.0).round() as i32;
    let y = (cy as f32 - height / 2.0).round() as i32;
    draw_text(img, x, y, text, font, size, color);
}

/// 角円の中心区間 [lo, hi] へ値をクランプする。区間が反転している
/// （radius が半分以上で中心が交差する）場合は中央 mid を返す。
fn clamp_to_centers(value: i32, lo: i32, hi: i32, mid: i32) -> i32 {
    if lo <= hi {
        value.clamp(lo, hi)
    } else {
        mid
    }
}

fn rounded_rect_contains(px: i32, py: i32, x: i32, y: i32, w: i32, h: i32, radius: i32) -> bool {
    if px < x || px >= x + w || py < y || py >= y + h {
        return false;
    }
    if radius <= 0 {
        return true;
    }
    // 角の円の中心へクランプした点との距離で判定する。
    // radius が幅/高さの半分以上（カプセル形）のときは左右（上下）の中心が
    // 交差してクランプ範囲が反転する。その場合の最近中心は箱の中央になる。
    let cx = clamp_to_centers(px, x + radius, x + w - 1 - radius, x + (w - 1) / 2);
    let cy = clamp_to_centers(py, y + radius, y + h - 1 - radius, y + (h - 1) / 2);
    let dx = px - cx;
    let dy = py - cy;
    dx * dx + dy * dy <= radius * radius
}

/// 角丸矩形を描く（PIL の rounded_rectangle 相当）。fill で塗り、
/// outline で1ピクセルの枠線を描く（両方指定可）。
/// 座標は PIL の [x0, y0, x1, y1]（両端含む）と違い、左上＋幅/高さ。
#[allow(clippy::too_many_arguments)]
pub fn draw_rounded_rect(
    img: &mut RgbaImage,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    radius: u32,
    fill: Option<Rgba<u8>>,
    outline: Option<Rgba<u8>>,
) {
    if width == 0 || height == 0 {
        return;
    }
    let (w, h) = (width as i32, height as i32);
    let radius = (radius as i32).min(w / 2).min(h / 2).max(0);
    let (img_w, img_h) = (img.width() as i32, img.height() as i32);
    for py in y.max(0)..(y + h).min(img_h) {
        for px in x.max(0)..(x + w).min(img_w) {
            if !rounded_rect_contains(px, py, x, y, w, h, radius) {
                continue;
            }
            let is_edge =
                !rounded_rect_contains(px, py, x + 1, y + 1, w - 2, h - 2, (radius - 1).max(0));
            let color = match (fill, outline) {
                (Some(fill), Some(outline)) => {
                    if is_edge {
                        outline
                    } else {
                        fill
                    }
                }
                (Some(fill), None) => fill,
                (None, Some(outline)) => {
                    if !is_edge {
                        continue;
                    }
                    outline
                }
                (None, None) => continue,
            };
            img.put_pixel(px as u32, py as u32, color);
        }
    }
}

/// 画像を PNG のバイト列にする（各 render_* が BytesIO へ save する
/// のに相当）。
pub fn to_png_bytes(img: &RgbaImage) -> Vec<u8> {
    let mut out = Vec::new();
    if let Err(error) = img.write_to(&mut Cursor::new(&mut out), ImageFormat::Png) {
        tracing::error!("PNG への変換に失敗しました: {}", error);
        return Vec::new();
    }
    out
}

/// 盤面画像キャッシュの最大件数（board_image._CACHE_MAX）。
pub const RENDER_CACHE_MAX: usize = 32;

/// render_cached の LRU キャッシュ。key があればそれを返し、無ければ
/// producer() で生成して保持する。保持は最大 `max` 件で、最も古い
/// ものから捨てる。
pub struct RenderCache<K, V> {
    entries: Vec<(K, V)>,
    max: usize,
}

impl<K: Eq, V: Clone> RenderCache<K, V> {
    pub fn new() -> Self {
        Self::with_max(RENDER_CACHE_MAX)
    }

    pub fn with_max(max: usize) -> Self {
        RenderCache {
            entries: Vec::new(),
            max: max.max(1),
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get_or_insert_with(&mut self, key: K, producer: impl FnOnce() -> V) -> V {
        if let Some(pos) = self.entries.iter().position(|(k, _)| *k == key) {
            let (k, v) = self.entries.remove(pos);
            let value = v.clone();
            self.entries.push((k, v));
            return value;
        }
        let value = producer();
        self.entries.push((key, value.clone()));
        while self.entries.len() > self.max {
            self.entries.remove(0);
        }
        value
    }
}

impl<K: Eq, V: Clone> Default for RenderCache<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

/// 盤面 PNG のキャッシュ（キーは呼び出し側が状態を文字列化して渡す。
/// render_cached のキー化は呼び出し側の責務という Python 版の分担に
/// 合わせる）。
pub type BoardCache = RenderCache<String, Vec<u8>>;

// ============================================================
// 追加プリミティブ（leaderboard_image / economy_image / 各 render.py
// の移植用。座標は PIL の [x0, y0, x1, y1]（両端含む）を基本とする）
// ============================================================

/// 色を ratio 倍に暗くする（leaderboard_image._darken）。
pub fn darken(color: (u8, u8, u8), ratio: f32) -> (u8, u8, u8) {
    let f = |c: u8| -> u8 { ((c as f32 * ratio) as i32).clamp(0, 255) as u8 };
    (f(color.0), f(color.1), f(color.2))
}

/// 白にアクセントを ratio だけ混ぜた淡色（leaderboard_image._tint）。
pub fn tint(color: (u8, u8, u8), ratio: f32) -> (u8, u8, u8) {
    let f = |c: u8| -> u8 { (c as f32 * ratio + 255.0 * (1.0 - ratio)) as u8 };
    (f(color.0), f(color.1), f(color.2))
}

/// 矩形を塗る（PIL の rectangle 相当。[x0, x1] × [y0, y1] の両端含む）。
pub fn draw_filled_rect_box(
    img: &mut RgbaImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    color: Rgba<u8>,
) {
    let (img_w, img_h) = (img.width() as i32, img.height() as i32);
    for py in y0.max(0)..=(y1.min(img_h - 1)) {
        for px in x0.max(0)..=(x1.min(img_w - 1)) {
            img.put_pixel(px as u32, py as u32, color);
        }
    }
}

/// 直線を引く（PIL の line 相当。width は線の太さで、水平/垂直では
/// 垂直方向へ、斜線では y 方向へずらして重ねる近似）。
pub fn draw_line(
    img: &mut RgbaImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    color: Rgba<u8>,
    width: u32,
) {
    let width = width.max(1) as i32;
    let start = -(width / 2);
    for offset in start..(start + width) {
        let (oy, ox) = if (x1 - x0).abs() >= (y1 - y0).abs() {
            (offset, 0)
        } else {
            (0, offset)
        };
        imageproc::drawing::draw_line_segment_mut(
            img,
            ((x0 + ox) as f32, (y0 + oy) as f32),
            ((x1 + ox) as f32, (y1 + oy) as f32),
            color,
        );
    }
}

/// 楕円を塗る（PIL の ellipse 相当。[x0, y0, x1, y1] の箱に内接）。
pub fn draw_filled_ellipse_box(
    img: &mut RgbaImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    color: Rgba<u8>,
) {
    let cx = (x0 + x1) as f64 / 2.0;
    let cy = (y0 + y1) as f64 / 2.0;
    let rx = ((x1 - x0) as f64 / 2.0).max(0.5);
    let ry = ((y1 - y0) as f64 / 2.0).max(0.5);
    let (img_w, img_h) = (img.width() as i32, img.height() as i32);
    for py in y0.max(0)..=(y1.min(img_h - 1)) {
        for px in x0.max(0)..=(x1.min(img_w - 1)) {
            let dx = (px as f64 - cx) / rx;
            let dy = (py as f64 - cy) / ry;
            if dx * dx + dy * dy <= 1.0 {
                img.put_pixel(px as u32, py as u32, color);
            }
        }
    }
}

/// 楕円の輪郭を描く（PIL の ellipse outline + width 相当）。
pub fn draw_ellipse_outline_box(
    img: &mut RgbaImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    color: Rgba<u8>,
    width: u32,
) {
    let cx = (x0 + x1) as f64 / 2.0;
    let cy = (y0 + y1) as f64 / 2.0;
    let rx = ((x1 - x0) as f64 / 2.0).max(0.5);
    let ry = ((y1 - y0) as f64 / 2.0).max(0.5);
    let w = width.max(1) as f64;
    let (img_w, img_h) = (img.width() as i32, img.height() as i32);
    for py in y0.max(0)..=(y1.min(img_h - 1)) {
        for px in x0.max(0)..=(x1.min(img_w - 1)) {
            let dx = (px as f64 - cx) / rx;
            let dy = (py as f64 - cy) / ry;
            let outer = dx * dx + dy * dy <= 1.0;
            let irx = (rx - w).max(0.1);
            let iry = (ry - w).max(0.1);
            let idx = (px as f64 - cx) / irx;
            let idy = (py as f64 - cy) / iry;
            let inner = idx * idx + idy * idy <= 1.0;
            if outer && !inner {
                img.put_pixel(px as u32, py as u32, color);
            }
        }
    }
}

/// 多角形を塗る（PIL の polygon 相当）。
pub fn draw_filled_polygon(img: &mut RgbaImage, points: &[(i32, i32)], color: Rgba<u8>) {
    if points.len() < 3 {
        return;
    }
    let polygon: Vec<imageproc::point::Point<i32>> = points
        .iter()
        .map(|&(x, y)| imageproc::point::Point::new(x, y))
        .collect();
    imageproc::drawing::draw_polygon_mut(img, &polygon, color);
}

/// バイト列（PNG/JPEG 等）を RGBA 画像として読む（PIL の Image.open 相当）。
pub fn decode_image(bytes: &[u8]) -> Option<RgbaImage> {
    image::load_from_memory(bytes)
        .ok()
        .map(|img| img.to_rgba8())
}

/// 幅×高さにぴったりリサイズする（PIL の resize 相当、LANCZOS）。
pub fn resize_exact(img: &RgbaImage, width: u32, height: u32) -> RgbaImage {
    image::imageops::resize(img, width, height, image::imageops::FilterType::Lanczos3)
}

/// (width, height) の箱を覆うよう拡大縮小し、中央で切り抜く
/// （leaderboard_image.circle_avatar の cover 合成相当）。
pub fn resize_cover(img: &RgbaImage, width: u32, height: u32) -> RgbaImage {
    let scale = (width as f32 / img.width() as f32).max(height as f32 / img.height() as f32);
    let new_w = ((img.width() as f32 * scale).round() as u32)
        .max(width)
        .max(1);
    let new_h = ((img.height() as f32 * scale).round() as u32)
        .max(height)
        .max(1);
    let resized = image::imageops::resize(img, new_w, new_h, image::imageops::FilterType::Lanczos3);
    let x = (new_w - width) / 2;
    let y = (new_h - height) / 2;
    image::imageops::crop_imm(&resized, x, y, width, height).to_image()
}

/// src を (x, y) へアルファ合成で貼る（PIL の paste（マスク付き）相当）。
pub fn paste(img: &mut RgbaImage, src: &RgbaImage, x: i32, y: i32) {
    image::imageops::overlay(img, src, x as i64, y as i64);
}

/// 右端が right_x になるようテキストを描く（右寄せ）。
#[allow(clippy::too_many_arguments)]
pub fn draw_text_right(
    img: &mut RgbaImage,
    right_x: i32,
    y: i32,
    text: &str,
    font: &TextFont,
    size: f32,
    color: Rgba<u8>,
) {
    let width = font.text_width(text, size);
    draw_text(
        img,
        right_x - width.round() as i32,
        y,
        text,
        font,
        size,
        color,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn test_font() -> Option<TextFont> {
        // 実行環境にあるフォントを探す（無ければテキスト系テストを
        // スキップする）。本番のフォントは font.ttf（core/paths.py）。
        if let Ok(path) = std::env::var("AGOBOT_TEST_FONT") {
            if let Some(font) = TextFont::load(Path::new(&path)) {
                return Some(font);
            }
        }
        TextFont::load_first(&[
            Path::new("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
            Path::new("font.ttf"),
            Path::new("../font.ttf"),
        ])
    }

    #[test]
    fn canvas_has_requested_size_and_bg() {
        let img = new_canvas(120, 80, board_theme::BG);
        assert_eq!((img.width(), img.height()), (120, 80));
        assert_eq!(*img.get_pixel(0, 0), rgba(board_theme::BG));
        assert_eq!(*img.get_pixel(119, 79), rgba(board_theme::BG));
    }

    #[test]
    fn rounded_rect_fill_paints_center_not_corner() {
        let mut img = new_canvas(100, 60, (0, 0, 0));
        let fill = rgba((200, 30, 30));
        draw_rounded_rect(&mut img, 10, 10, 80, 40, 10, Some(fill), None);
        // 中央と辺の中点は塗られる。
        assert_eq!(*img.get_pixel(50, 30), fill);
        assert_eq!(*img.get_pixel(50, 10), fill);
        assert_eq!(*img.get_pixel(10, 30), fill);
        // 角は丸みの分だけ塗られない。
        assert_eq!(*img.get_pixel(10, 10), rgba((0, 0, 0)));
        assert_eq!(*img.get_pixel(89, 49), rgba((0, 0, 0)));
        // 範囲外は塗られない。
        assert_eq!(*img.get_pixel(9, 30), rgba((0, 0, 0)));
        assert_eq!(*img.get_pixel(50, 50), rgba((0, 0, 0)));
    }

    #[test]
    fn rounded_rect_outline_only_draws_edge() {
        let mut img = new_canvas(60, 60, (0, 0, 0));
        let line = rgba((255, 255, 255));
        draw_rounded_rect(&mut img, 5, 5, 50, 50, 8, None, Some(line));
        assert_eq!(*img.get_pixel(30, 5), line);
        assert_eq!(*img.get_pixel(30, 30), rgba((0, 0, 0)));
    }

    #[test]
    fn rounded_rect_fill_and_outline() {
        let mut img = new_canvas(60, 60, (0, 0, 0));
        let fill = rgba((10, 10, 200));
        let line = rgba((255, 255, 0));
        draw_rounded_rect(&mut img, 5, 5, 50, 50, 0, Some(fill), Some(line));
        assert_eq!(*img.get_pixel(5, 30), line);
        assert_eq!(*img.get_pixel(30, 30), fill);
    }

    #[test]
    fn fmt_int_groups_thousands() {
        assert_eq!(fmt_int(38000), "38,000");
        assert_eq!(fmt_int(0), "0");
        assert_eq!(fmt_int(999), "999");
        assert_eq!(fmt_int(1000), "1,000");
        assert_eq!(fmt_int(-1234567), "-1,234,567");
    }

    #[test]
    fn render_cache_evicts_oldest() {
        let mut cache: RenderCache<String, Vec<u8>> = RenderCache::with_max(3);
        let calls = Cell::new(0);
        let produce = |cache: &mut RenderCache<String, Vec<u8>>, key: &str| {
            cache.get_or_insert_with(key.to_string(), || {
                calls.set(calls.get() + 1);
                key.as_bytes().to_vec()
            })
        };
        assert_eq!(produce(&mut cache, "a"), b"a".to_vec());
        assert_eq!(produce(&mut cache, "b"), b"b".to_vec());
        assert_eq!(produce(&mut cache, "c"), b"c".to_vec());
        // ヒットは producer を呼ばず、LRU の並びが更新される。
        assert_eq!(produce(&mut cache, "a"), b"a".to_vec());
        assert_eq!(calls.get(), 3);
        // 4件目で最も古い b が落ちる。
        assert_eq!(produce(&mut cache, "d"), b"d".to_vec());
        assert_eq!(cache.len(), 3);
        assert_eq!(produce(&mut cache, "b"), b"b".to_vec());
        assert_eq!(calls.get(), 5);
    }

    #[test]
    fn png_bytes_have_png_magic() {
        let img = new_canvas(8, 8, board_white::BG);
        let bytes = to_png_bytes(&img);
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    }

    #[test]
    fn font_metrics_and_fit_text() {
        let Some(font) = test_font() else {
            return;
        };
        let w1 = font.text_width("Hello", 32.0);
        assert!(w1 > 0.0);
        let w2 = font.text_width("HelloHello", 32.0);
        assert!((w2 - w1 * 2.0).abs() < 1.0);
        assert!(font.line_height(32.0) > 0.0);
        // 収まる場合はそのまま。
        assert_eq!(fit_text(&font, "abc", 32.0, 10000.0), "abc");
        // 長い場合は … で切り詰められ、幅に収まる。
        let fitted = fit_text(&font, "Hello World Hello World", 32.0, 60.0);
        assert!(fitted.ends_with('…'));
        assert!(font.text_width(&fitted, 32.0) <= 60.0);
    }

    #[test]
    fn draw_text_centered_paints_ink_near_center() {
        let Some(font) = test_font() else {
            return;
        };
        let mut img = new_canvas(200, 100, (0, 0, 0));
        draw_text_centered(&mut img, 100, 50, "Hi", &font, 40.0, rgba((255, 255, 255)));
        // インクの重心が中心付近にあること。
        let (mut sx, mut sy, mut n) = (0u64, 0u64, 0u64);
        for (x, y, pixel) in img.enumerate_pixels() {
            if pixel.0[0] > 100 {
                sx += x as u64;
                sy += y as u64;
                n += 1;
            }
        }
        assert!(n > 0);
        let cx = sx as f32 / n as f32;
        let cy = sy as f32 / n as f32;
        assert!((cx - 100.0).abs() < 6.0, "cx={cx}");
        assert!((cy - 50.0).abs() < 10.0, "cy={cy}");
    }

    #[test]
    fn load_first_skips_missing_paths() {
        let font = TextFont::load_first(&[
            Path::new("/definitely/missing.ttf"),
            Path::new("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
        ]);
        // 環境に DejaVu が無い場合は None でもよい（存在すれば Some）。
        if Path::new("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf").exists() {
            assert!(font.is_some());
        }
    }
}
