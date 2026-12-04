//! MIQ のスタイル別レンダラ (漫画/音楽/ニュース/X/RPG/設計図/
//! レトロゲーム/ゴールド縦書き/和風縦書き/小説)。
//!
//! 元: core/general/miq/miq_styles.py の render_miq_manga_png /
//!     render_miq_music_png / render_miq_news_png / render_miq_xpost_png /
//!     render_miq_rpg_png / render_miq_blueprint_png /
//!     render_miq_pixel_png / render_miq_luxury_png / render_miq_tate_png /
//!     render_miq_novel_png と共通ヘルパー (_miq_star4 / _miq_star5 /
//!     _miq_heart / _miq_glow_lines_units / _miq_draw_vertical)。
//!
//! Python 版との主な差分 (render.rs の差分に加えて):
//! - 散布系 (星空・山影・スピード線) の乱数列は Python の
//!   random.Random と一致しない (種の導出と分布は同一)。
//! - グローは「発光色で描いた層をぼかして2回合成」で近似する。
//! - autocontrast / posterize / FIND_EDGES は同等の画素演算で再現する。

use std::sync::Arc;

use image::{GrayImage, Rgba, RgbaImage};
use rand::Rng;

use crate::logic::general::miq::text::{self, display_text, mix, Rgb, UnitMetrics};
use crate::logic::general::miq::{fmt_play_time, music_times, xpost_counts};

use super::render::*;

/// レンダラ群が使うフォントチェーン一式。
/// main は prefs のフォント、serif/dela/hand は assets/fonts 内の
/// 専用フォント (無ければ main にフォールバック)。
#[derive(Clone)]
pub struct StyleFonts {
    pub main: Arc<FontChain>,
    pub serif: Arc<FontChain>,
    pub dela: Arc<FontChain>,
    pub hand: Arc<FontChain>,
}

const NW: i32 = NEW_W;
const NH: i32 = NEW_H;

pub fn shown_name(name: &str, username: &str) -> String {
    let n = display_text(Some(name));
    if !n.is_empty() {
        return n;
    }
    let u = display_text(Some(username));
    if u.is_empty() {
        "unknown".to_string()
    } else {
        u
    }
}

pub fn shown_text(text: &str) -> String {
    let t = display_text(Some(text));
    if t.is_empty() {
        text.to_string()
    } else {
        t
    }
}

/// 4点星 (キラキラ) を描く (_miq_star4)。
pub fn star4(
    img: &mut RgbaImage,
    cx: f32,
    cy: f32,
    r: f32,
    fill: Rgba<u8>,
    outline: Option<(Rgba<u8>, i32)>,
) {
    let k = 0.22;
    let pts: [(f32, f32); 8] = [
        (cx, cy - r),
        (cx + r * k, cy - r * k),
        (cx + r, cy),
        (cx + r * k, cy + r * k),
        (cx, cy + r),
        (cx - r * k, cy + r * k),
        (cx - r, cy),
        (cx - r * k, cy - r * k),
    ];
    fill_polygon(img, &pts, fill);
    if let Some((color, width)) = outline {
        outline_polygon(img, &pts, color, width);
    }
}

/// 5点星を描く (_miq_star5、トレカのレアリティ表示用)。
pub fn star5(img: &mut RgbaImage, cx: f32, cy: f32, r: f32, fill: Rgba<u8>) {
    let mut pts = Vec::new();
    for i in 0..10 {
        let ang = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
        let rad = if i % 2 == 0 { r } else { r * 0.45 };
        pts.push((cx + rad * ang.cos(), cy + rad * ang.sin()));
    }
    fill_polygon(img, &pts, fill);
}

/// ハートを描く (_miq_heart、size はおおよその幅)。
pub fn heart(img: &mut RgbaImage, cx: f32, cy: f32, size: f32, fill: Rgba<u8>) {
    let w = size;
    let h = w * 0.92;
    let x0 = cx - w / 2.0;
    let y0 = cy - h / 2.0;
    fill_ellipse(img, x0, y0, x0 + w / 2.0, y0 + h / 2.0, fill);
    fill_ellipse(img, x0 + w / 2.0, y0, x0 + w, y0 + h / 2.0, fill);
    fill_polygon(
        img,
        &[
            (x0 + 2.0, y0 + h * 0.34),
            (x0 + w - 2.0, y0 + h * 0.34),
            (cx, y0 + h),
        ],
        fill,
    );
}

/// グロー (発光) 付きで複数行を描く (_miq_glow_lines_units)。
#[allow(clippy::too_many_arguments)]
pub fn glow_lines_units(
    img: &mut RgbaImage,
    lines: &[Vec<(String, f64)>],
    x: f32,
    y: f32,
    lh: i64,
    chain: &FontChain,
    size: i64,
    core: Rgb,
    glow: Rgb,
    blur_sigma: f32,
) {
    let mut layer = RgbaImage::new(img.width(), img.height());
    let mut ty = y;
    for line in lines {
        if !line.is_empty() {
            draw_units_line(&mut layer, x, ty, line, chain, size, rgba(glow, 255), 0);
        }
        ty += lh as f32;
    }
    let blurred = blur(&layer, blur_sigma);
    paste_alpha(img, &blurred, 0, 0);
    paste_alpha(img, &blurred, 0, 0);
    let mut ty = y;
    for line in lines {
        if !line.is_empty() {
            draw_units_line(img, x, ty, line, chain, size, rgba(core, 255), 0);
        }
        ty += lh as f32;
    }
}

/// 縦書きの列群を描く (_miq_draw_vertical)。
/// right_cx は最右列の中心 x、列は右から左へ進む。
#[allow(clippy::too_many_arguments)]
pub fn draw_vertical(
    img: &mut RgbaImage,
    columns: &[Vec<String>],
    right_cx: i64,
    top: i64,
    adv_y: i64,
    adv_x: i64,
    size: i64,
    chain: &FontChain,
    fill: Rgb,
) {
    let metrics = chain.metrics(size);
    for (i, col) in columns.iter().enumerate() {
        let x = right_cx - i as i64 * adv_x;
        for (j, unit) in col.iter().enumerate() {
            let w = metrics.unit_width(unit);
            if w <= 0.0 {
                continue;
            }
            let line = vec![(unit.clone(), w)];
            draw_units_line(
                img,
                (x as f64 - w / 2.0) as f32,
                (top + j as i64 * adv_y) as f32,
                &line,
                chain,
                size,
                rgba(fill, 255),
                0,
            );
        }
    }
}

/// 明るさ倍率 (ImageEnhance.Brightness 相当)。
pub fn brightness(img: &RgbaImage, factor: f32) -> RgbaImage {
    let mut out = img.clone();
    for px in out.pixels_mut() {
        for ch in px.0.iter_mut().take(3) {
            *ch = (*ch as f32 * factor).clamp(0.0, 255.0) as u8;
        }
    }
    out
}

/// 2画像のブレンド (Image.blend 相当、alpha は t)。
pub fn blend(a: &RgbaImage, b: &RgbaImage, t: f32) -> RgbaImage {
    let mut out = a.clone();
    for (px, other) in out.pixels_mut().zip(b.pixels()) {
        for i in 0..3 {
            px.0[i] = (px.0[i] as f32 * (1.0 - t) + other.0[i] as f32 * t).clamp(0.0, 255.0) as u8;
        }
    }
    out
}

/// グレースケール値への autocontrast (cutoff% を切って伸張)。
pub fn autocontrast_gray(gray: &GrayImage, cutoff_percent: f64) -> GrayImage {
    let mut hist = [0u64; 256];
    for px in gray.pixels() {
        hist[px.0[0] as usize] += 1;
    }
    let total: u64 = hist.iter().sum();
    let cut = (total as f64 * cutoff_percent / 100.0) as u64;
    let (mut lo, mut acc) = (0usize, 0u64);
    for (i, &count) in hist.iter().enumerate() {
        acc += count;
        if acc > cut {
            lo = i;
            break;
        }
    }
    let (mut hi, mut acc) = (255usize, 0u64);
    for (i, &count) in hist.iter().enumerate().rev() {
        acc += count;
        if acc > cut {
            hi = i;
            break;
        }
    }
    let mut out = gray.clone();
    if hi <= lo {
        return out;
    }
    for px in out.pixels_mut() {
        let v = px.0[0] as f64;
        px.0[0] = ((v - lo as f64) * 255.0 / (hi - lo) as f64).clamp(0.0, 255.0) as u8;
    }
    out
}

/// 平均色 (1x1 へ縮小した画素)。
pub fn average_color(img: &RgbaImage) -> Rgb {
    let tiny = image::imageops::resize(img, 1, 1, image::imageops::FilterType::Triangle);
    let px = tiny.get_pixel(0, 0);
    (px.0[0] as i64, px.0[1] as i64, px.0[2] as i64)
}

// ------------------------------------------------------------
// 漫画風 (render_miq_manga_png)
// ------------------------------------------------------------

pub fn render_manga(
    avatar_bytes: Option<&[u8]>,
    text: &str,
    name: &str,
    username: &str,
    fonts: &StyleFonts,
) -> Vec<u8> {
    let chain = &fonts.main;
    let mut img = rgb_img(NW as u32, NH as u32, (255, 255, 255));
    let left_w = (NW as f64 * 0.38) as i32;

    // 左コマ: グレースケール+強いコントラストで劇画調に
    let src = open_avatar(avatar_bytes);
    let fitted = fit_crop(&src, left_w as u32, NH as u32);
    let gray = image::imageops::grayscale(&fitted);
    let gray = autocontrast_gray(&gray, 1.0);
    // コントラスト 1.55 (平均を軸に)
    let mean = {
        let sum: u64 = gray.pixels().map(|p| p.0[0] as u64).sum();
        sum as f64 / (gray.width() as f64 * gray.height() as f64)
    };
    let mut av = RgbaImage::new(left_w as u32, NH as u32);
    for (x, y, px) in av.enumerate_pixels_mut() {
        let v = gray.get_pixel(x, y).0[0] as f64;
        let v = (mean + (v - mean) * 1.55).clamp(0.0, 255.0) as u8;
        let v = v & 0xC0; // posterize 2bit
        *px = Rgba([v, v, v, 255]);
    }
    paste_opaque(&mut img, &av, 0, 0);

    // 右コマ: 集中線
    let cx = (left_w + NW) / 2;
    let cy = NH / 2;
    let mut lines_layer = rgb_img(NW as u32, NH as u32, (255, 255, 255));
    for deg in (0..360).step_by(3) {
        let rad = ((deg + (deg % 7)) as f32).to_radians();
        let x2 = cx as f32 + 900.0 * rad.cos();
        let y2 = cy as f32 + 900.0 * rad.sin();
        draw_line(
            &mut lines_layer,
            cx as f32,
            cy as f32,
            x2,
            y2,
            rgba((175, 175, 175), 255),
            2,
        );
    }
    let right = image::imageops::crop_imm(
        &lines_layer,
        left_w as u32,
        0,
        (NW - left_w) as u32,
        NH as u32,
    )
    .to_image();
    paste_opaque(&mut img, &right, left_w, 0);

    // フキダシ (楕円+左コマ方向への尾)
    let bubble = [left_w + 72, 104, NW - 56, NH - 104];
    let tail: [(f32, f32); 3] = [
        ((bubble[0] + 26) as f32, 428.0),
        ((bubble[0] + 118) as f32, 486.0),
        ((left_w + 18) as f32, 548.0),
    ];
    fill_polygon(&mut img, &tail, rgba((255, 255, 255), 255));
    draw_line(
        &mut img,
        tail[0].0,
        tail[0].1,
        tail[2].0,
        tail[2].1,
        rgba((0, 0, 0), 255),
        6,
    );
    draw_line(
        &mut img,
        tail[1].0,
        tail[1].1,
        tail[2].0,
        tail[2].1,
        rgba((0, 0, 0), 255),
        6,
    );
    fill_ellipse(
        &mut img,
        bubble[0] as f32,
        bubble[1] as f32,
        bubble[2] as f32,
        bubble[3] as f32,
        rgba((255, 255, 255), 255),
    );
    outline_ellipse(
        &mut img,
        bubble[0] as f32,
        bubble[1] as f32,
        bubble[2] as f32,
        bubble[3] as f32,
        rgba((0, 0, 0), 255),
        6,
    );

    // 本文 (中央揃え)
    let body = shown_text(text);
    let (lines, lh, size) = fit_units(
        chain,
        &body,
        (bubble[2] - bubble[0] - 130) as f64,
        (bubble[3] - bubble[1] - 120) as f64,
        64,
        20,
        1.34,
    );
    let mut ty: i64 = cy as i64 - (lines.len() as i64 * lh) / 2;
    for line in &lines {
        if !line.is_empty() {
            let joined: String = line.iter().map(|(u, _)| u.as_str()).collect();
            draw_centered(
                &mut img,
                cx as f32,
                ty as f32,
                &joined,
                chain,
                size,
                rgba((0, 0, 0), 255),
                0,
            );
        }
        ty += lh;
    }

    // 作者名の札 (右コマ左上)
    let name = shown_name(name, username);
    let name_w = units_width(chain, &name, 26);
    let tag = [left_w + 26, 24, left_w + 26 + name_w as i32 + 24, 24 + 44];
    fill_rect(
        &mut img,
        tag[0],
        tag[1],
        tag[2],
        tag[3],
        rgba((255, 255, 255), 255),
    );
    outline_rect(
        &mut img,
        tag[0],
        tag[1],
        tag[2],
        tag[3],
        rgba((0, 0, 0), 255),
        3,
    );
    draw_name_units(
        &mut img,
        (tag[0] + 12) as f32,
        (tag[1] + 8) as f32,
        Anchor::La,
        &name,
        chain,
        26,
        rgba((0, 0, 0), 255),
        0,
    );

    // コマ枠
    outline_rect(&mut img, 5, 5, NW - 6, NH - 6, rgba((0, 0, 0), 255), 10);
    draw_line(
        &mut img,
        left_w as f32,
        0.0,
        left_w as f32,
        NH as f32,
        rgba((0, 0, 0), 255),
        8,
    );
    save_png(&img)
}

// ------------------------------------------------------------
// 音楽再生風 (render_miq_music_png)
// ------------------------------------------------------------

pub fn render_music(
    avatar_bytes: Option<&[u8]>,
    text: &str,
    name: &str,
    username: &str,
    fonts: &StyleFonts,
) -> Vec<u8> {
    let chain = &fonts.main;
    let src = open_avatar(avatar_bytes);
    let avg = average_color(&src);

    let mut img = fit_crop(&src, NW as u32, NH as u32);
    img = blur(&img, 55.0);
    img = brightness(&img, 0.55);
    img = blend(&img, &rgb_img(NW as u32, NH as u32, avg), 0.32);

    // アートワーク (角丸の正方形)
    let art_size = 360u32;
    let art = fit_crop(&src, art_size, art_size);
    let mask = rounded_mask(art_size, art_size, 28);
    let (art_x, art_y) = (70, (NH - art_size as i32) / 2);
    paste_masked(&mut img, &art, art_x, art_y, &mask);

    let rx = 500;
    let right_edge = NW - 60;

    draw_plain(
        &mut img,
        rx as f32,
        64.0,
        "la",
        "N O W  P L A Y I N G",
        chain.primary(),
        22,
        rgba((255, 255, 255), 190),
        0,
    );
    let name = shown_name(name, username);
    let mut name_size: i64 = 46;
    while name_size > 22 && units_width(chain, &name, name_size) > (right_edge - rx) as f64 {
        name_size -= 2;
    }
    draw_name_units(
        &mut img,
        rx as f32,
        98.0,
        Anchor::La,
        &name,
        chain,
        name_size,
        rgba((255, 255, 255), 255),
        0,
    );
    let user = display_text(Some(username));
    if !user.is_empty() {
        draw_name_units(
            &mut img,
            rx as f32,
            158.0,
            Anchor::La,
            &format!("@{user}"),
            chain,
            26,
            rgba((235, 235, 235), 170),
            0,
        );
    }

    // 本文
    let body = shown_text(text);
    let (lines, lh, size) = fit_units(chain, &body, (right_edge - rx) as f64, 210.0, 54, 20, 1.34);
    let mut ty: i64 = 248;
    for line in &lines {
        if !line.is_empty() {
            draw_units_line(
                &mut img,
                rx as f32,
                ty as f32,
                line,
                chain,
                size,
                rgba((255, 255, 255), 255),
                0,
            );
        }
        ty += lh;
    }

    // 再生バー (本文ハッシュから決定的)
    let (total, elapsed) = music_times(&body);
    let bar_y = 528;
    draw_line(
        &mut img,
        rx as f32,
        bar_y as f32,
        right_edge as f32,
        bar_y as f32,
        rgba((255, 255, 255), 110),
        4,
    );
    let prog_x = if total > 0 {
        rx + ((right_edge - rx) as f64 * (elapsed as f64 / total as f64)) as i32
    } else {
        rx
    };
    draw_line(
        &mut img,
        rx as f32,
        bar_y as f32,
        prog_x as f32,
        bar_y as f32,
        rgba((255, 255, 255), 255),
        6,
    );
    if let Some(font) = chain.primary() {
        draw_plain(
            &mut img,
            rx as f32,
            (bar_y + 12) as f32,
            "la",
            &fmt_play_time(elapsed),
            Some(font),
            20,
            rgba((255, 255, 255), 210),
            0,
        );
        draw_plain(
            &mut img,
            right_edge as f32,
            (bar_y + 12) as f32,
            "ra",
            &format!("-{}", fmt_play_time(total - elapsed)),
            Some(font),
            20,
            rgba((255, 255, 255), 210),
            0,
        );
    }

    // 再生コントロール (図形のみ)
    let ctrl_y = 624;
    let ccx = (rx + right_edge) / 2;
    let dark = mix(avg, (0, 0, 0), 0.55);
    fill_rect(
        &mut img,
        ccx - 168,
        ctrl_y - 16,
        ccx - 162,
        ctrl_y + 16,
        rgba((255, 255, 255), 255),
    );
    fill_polygon(
        &mut img,
        &[
            ((ccx - 160) as f32, ctrl_y as f32),
            ((ccx - 128) as f32, (ctrl_y - 17) as f32),
            ((ccx - 128) as f32, (ctrl_y + 17) as f32),
        ],
        rgba((255, 255, 255), 255),
    );
    fill_polygon(
        &mut img,
        &[
            ((ccx + 160) as f32, ctrl_y as f32),
            ((ccx + 128) as f32, (ctrl_y - 17) as f32),
            ((ccx + 128) as f32, (ctrl_y + 17) as f32),
        ],
        rgba((255, 255, 255), 255),
    );
    fill_rect(
        &mut img,
        ccx + 162,
        ctrl_y - 16,
        ccx + 168,
        ctrl_y + 16,
        rgba((255, 255, 255), 255),
    );
    fill_ellipse(
        &mut img,
        (ccx - 32) as f32,
        (ctrl_y - 32) as f32,
        (ccx + 32) as f32,
        (ctrl_y + 32) as f32,
        rgba((255, 255, 255), 255),
    );
    fill_rect(
        &mut img,
        ccx - 11,
        ctrl_y - 15,
        ccx - 3,
        ctrl_y + 15,
        rgba(dark, 255),
    );
    fill_rect(
        &mut img,
        ccx + 3,
        ctrl_y - 15,
        ccx + 11,
        ctrl_y + 15,
        rgba(dark, 255),
    );
    save_png(&img)
}

// ------------------------------------------------------------
// ニュース速報風 (render_miq_news_png)
// ------------------------------------------------------------

pub fn render_news(
    avatar_bytes: Option<&[u8]>,
    text: &str,
    name: &str,
    username: &str,
    fonts: &StyleFonts,
) -> Vec<u8> {
    let chain = &fonts.main;
    let src = open_avatar(avatar_bytes);
    let mut img = fit_crop(&src, NW as u32, NH as u32);
    img = blur(&img, 42.0);
    img = brightness(&img, 0.62);
    img = blend(&img, &rgb_img(NW as u32, NH as u32, (10, 22, 52)), 0.45);

    let shown = shown_name(name, username);
    let user = display_text(Some(username));
    let body = shown_text(text);

    // 左上: 赤い「速報」バッジ
    rounded_rect(
        &mut img,
        36,
        32,
        176,
        88,
        10,
        Some(rgba((208, 28, 38), 255)),
        None,
    );
    draw_plain(
        &mut img,
        106.0,
        60.0,
        "mm",
        "速報",
        chain.primary(),
        36,
        rgba((255, 255, 255), 255),
        0,
    );
    draw_plain(
        &mut img,
        196.0,
        62.0,
        "lm",
        "MIQ NEWS",
        chain.primary(),
        24,
        rgba((255, 255, 255), 200),
        0,
    );

    // 下部: 細い青帯 (名前) → 白い見出し帯 → ティッカー帯
    let ticker_h = 42;
    let band_top = 452;
    let band_bottom = NH - ticker_h;
    let blue_top = band_top - 44;
    fill_rect(
        &mut img,
        0,
        blue_top,
        NW,
        band_top,
        rgba((18, 56, 132), 255),
    );
    let who = if !user.is_empty() && user != shown {
        format!("{shown}  @{user}")
    } else {
        shown.clone()
    };
    let who = truncate_units(chain, &who, 25, (NW - 72) as f64, false);
    draw_name_units(
        &mut img,
        36.0,
        (blue_top + 22) as f32,
        Anchor::Lm,
        &who,
        chain,
        25,
        rgba((255, 255, 255), 255),
        0,
    );

    fill_rect(
        &mut img,
        0,
        band_top,
        NW,
        band_bottom,
        rgba((255, 255, 255), 255),
    );
    let (lines, lh, size) = fit_units(
        chain,
        &body,
        (NW - 72) as f64,
        (band_bottom - band_top - 28) as f64,
        58,
        20,
        1.34,
    );
    let mut ty: i64 =
        band_top as i64 + (band_bottom as i64 - band_top as i64 - lines.len() as i64 * lh) / 2;
    for line in &lines {
        if !line.is_empty() {
            draw_units_line(
                &mut img,
                36.0,
                ty as f32,
                line,
                chain,
                size,
                rgba((16, 20, 28), 255),
                0,
            );
        }
        ty += lh;
    }

    fill_rect(&mut img, 0, band_bottom, NW, NH, rgba((6, 10, 24), 255));
    let ticker = format!("◆ {shown} さんの投稿を速報でお伝えしています ◆ MIQ NEWS");
    let ticker = truncate_units(chain, &ticker, 21, (NW - 72) as f64, false);
    draw_name_units(
        &mut img,
        36.0,
        (band_bottom + ticker_h / 2) as f32,
        Anchor::Lm,
        &ticker,
        chain,
        21,
        rgba((210, 222, 245), 255),
        0,
    );
    save_png(&img)
}

// ------------------------------------------------------------
// X投稿風 (render_miq_xpost_png)
// ------------------------------------------------------------

pub fn render_xpost(
    avatar_bytes: Option<&[u8]>,
    text: &str,
    name: &str,
    username: &str,
    fonts: &StyleFonts,
) -> Vec<u8> {
    let chain = &fonts.main;
    let mut img = rgb_img(NW as u32, NH as u32, (255, 255, 255));
    let ink: Rgb = (15, 20, 25);
    let sub: Rgb = (83, 100, 113);
    let line_color: Rgb = (207, 217, 222);

    let shown = shown_name(name, username);
    let user = display_text(Some(username));
    let body = shown_text(text);

    outline_rect(&mut img, 0, 0, NW - 1, NH - 1, rgba(line_color, 255), 2);

    // 丸アバター
    let av = circle_avatar(avatar_bytes, 96);
    paste_alpha(&mut img, &av, 48, 48);

    // 表示名 (太字気味に二度描き) + @username
    let nm = truncate_units(chain, &shown, 34, (NW - 200) as f64, false);
    draw_name_units(
        &mut img,
        168.0,
        56.0,
        Anchor::La,
        &nm,
        chain,
        34,
        rgba(ink, 255),
        1,
    );
    if !user.is_empty() {
        draw_name_units(
            &mut img,
            168.0,
            102.0,
            Anchor::La,
            &format!("@{user}"),
            chain,
            26,
            rgba(sub, 255),
            0,
        );
    }

    // 本文 (左揃え)
    let (lines, lh, size) = fit_units(chain, &body, (NW - 96) as f64, 268.0, 46, 20, 1.34);
    let mut ty: i64 = 178;
    for line in &lines {
        if !line.is_empty() {
            draw_units_line(
                &mut img,
                48.0,
                ty as f32,
                line,
                chain,
                size,
                rgba(ink, 255),
                0,
            );
        }
        ty += lh;
    }

    // アクション行 (数字は本文ハッシュから決定的)
    let counts = xpost_counts(&body);
    let row_y = 566;
    draw_line(
        &mut img,
        48.0,
        (row_y - 34) as f32,
        (NW - 48) as f32,
        (row_y - 34) as f32,
        rgba(line_color, 255),
        2,
    );
    let col_x = [70, 360, 650, 940];
    for (i, &cx0) in col_x.iter().enumerate() {
        let cy = row_y;
        match i {
            0 => {
                rounded_rect(
                    &mut img,
                    cx0,
                    cy - 13,
                    cx0 + 30,
                    cy + 9,
                    8,
                    None,
                    Some((rgba(sub, 255), 3)),
                );
                fill_polygon(
                    &mut img,
                    &[
                        ((cx0 + 8) as f32, (cy + 8) as f32),
                        ((cx0 + 8) as f32, (cy + 18) as f32),
                        ((cx0 + 18) as f32, (cy + 8) as f32),
                    ],
                    rgba(sub, 255),
                );
            }
            1 => {
                draw_line(
                    &mut img,
                    cx0 as f32,
                    (cy - 8) as f32,
                    (cx0 + 26) as f32,
                    (cy - 8) as f32,
                    rgba(sub, 255),
                    3,
                );
                fill_polygon(
                    &mut img,
                    &[
                        ((cx0 + 26) as f32, (cy - 14) as f32),
                        ((cx0 + 26) as f32, (cy - 2) as f32),
                        ((cx0 + 36) as f32, (cy - 8) as f32),
                    ],
                    rgba(sub, 255),
                );
                draw_line(
                    &mut img,
                    (cx0 + 8) as f32,
                    (cy + 10) as f32,
                    (cx0 + 34) as f32,
                    (cy + 10) as f32,
                    rgba(sub, 255),
                    3,
                );
                fill_polygon(
                    &mut img,
                    &[
                        ((cx0 + 8) as f32, (cy + 4) as f32),
                        ((cx0 + 8) as f32, (cy + 16) as f32),
                        ((cx0 - 2) as f32, (cy + 10) as f32),
                    ],
                    rgba(sub, 255),
                );
            }
            2 => {
                heart(
                    &mut img,
                    (cx0 + 14) as f32,
                    (cy + 3) as f32,
                    30.0,
                    rgba(sub, 255),
                );
            }
            _ => {
                for (j, bh) in [10, 17, 24].iter().enumerate() {
                    let bx = cx0 + j as i32 * 10;
                    fill_rect(&mut img, bx, cy + 12 - bh, bx + 6, cy + 12, rgba(sub, 255));
                }
            }
        }
        draw_plain(
            &mut img,
            (cx0 + 46) as f32,
            (cy + 1) as f32,
            "lm",
            &counts[i],
            chain.primary(),
            25,
            rgba(sub, 255),
            0,
        );
    }
    save_png(&img)
}

// ------------------------------------------------------------
// RPG風 (render_miq_rpg_png)
// ------------------------------------------------------------

pub fn render_rpg(
    avatar_bytes: Option<&[u8]>,
    text: &str,
    name: &str,
    username: &str,
    fonts: &StyleFonts,
) -> Vec<u8> {
    let chain = &fonts.main;
    let src = open_avatar(avatar_bytes);
    let mut img = fit_crop(&src, NW as u32, NH as u32);
    img = brightness(&img, 0.5);
    img = blend(&img, &rgb_img(NW as u32, NH as u32, (10, 14, 38)), 0.35);

    let shown = shown_name(name, username);
    let body = shown_text(text);

    // ウィンドウ本体 (下半分、紺グラデーション)
    let (wx0, wy0, wx1, wy1) = (28, 392, NW - 28, NH - 28);
    let win = vertical_gradient(
        (wx1 - wx0) as u32,
        (wy1 - wy0) as u32,
        (24, 36, 84),
        (8, 12, 36),
    );
    paste_opaque(&mut img, &win, wx0, wy0);
    rounded_rect(
        &mut img,
        wx0,
        wy0,
        wx1,
        wy1,
        14,
        None,
        Some((rgba((255, 255, 255), 255), 4)),
    );
    rounded_rect(
        &mut img,
        wx0 + 9,
        wy0 + 9,
        wx1 - 9,
        wy1 - 9,
        9,
        None,
        Some((rgba((150, 180, 255), 200), 2)),
    );

    // 名前プレート
    let nm = truncate_units(chain, &shown, 28, 380.0, false);
    let plate_w = units_width(chain, &nm, 28) as i32 + 40;
    let (px0, py0) = (wx0 + 24, wy0 - 24);
    rounded_rect(
        &mut img,
        px0,
        py0,
        px0 + plate_w,
        py0 + 48,
        8,
        Some(rgba((10, 16, 44), 255)),
        Some((rgba((255, 255, 255), 255), 3)),
    );
    draw_name_units(
        &mut img,
        (px0 + plate_w / 2) as f32,
        (py0 + 24) as f32,
        Anchor::Mm,
        &nm,
        chain,
        28,
        rgba((255, 255, 255), 255),
        0,
    );

    // 本文
    let (lines, lh, size) = fit_units(
        chain,
        &body,
        (wx1 - wx0 - 72) as f64,
        (wy1 - wy0 - 84) as f64,
        42,
        20,
        1.34,
    );
    let mut ty: i64 = wy0 as i64 + 40;
    for line in &lines {
        if !line.is_empty() {
            draw_units_line(
                &mut img,
                (wx0 + 36) as f32,
                ty as f32,
                line,
                chain,
                size,
                rgba((255, 255, 255), 255),
                0,
            );
        }
        ty += lh;
    }

    // 右下の送り印 ▼
    let (tx, ty2) = (wx1 - 58, wy1 - 44);
    fill_polygon(
        &mut img,
        &[
            ((tx - 13) as f32, ty2 as f32),
            ((tx + 13) as f32, ty2 as f32),
            (tx as f32, (ty2 + 15) as f32),
        ],
        rgba((255, 255, 255), 235),
    );
    save_png(&img)
}

// ------------------------------------------------------------
// 設計図風 (render_miq_blueprint_png)
// ------------------------------------------------------------

pub fn render_blueprint(
    avatar_bytes: Option<&[u8]>,
    text: &str,
    name: &str,
    username: &str,
    fonts: &StyleFonts,
    date: &str,
) -> Vec<u8> {
    let chain = &fonts.main;
    let mut img = rgb_img(NW as u32, NH as u32, (27, 90, 190));

    // グリッド (細・太の2段階)
    let mut grid = RgbaImage::new(NW as u32, NH as u32);
    for gx in (0..=NW).step_by(24) {
        draw_line(
            &mut grid,
            gx as f32,
            0.0,
            gx as f32,
            NH as f32,
            rgba((255, 255, 255), 26),
            1,
        );
    }
    for gy in (0..=NH).step_by(24) {
        draw_line(
            &mut grid,
            0.0,
            gy as f32,
            NW as f32,
            gy as f32,
            rgba((255, 255, 255), 26),
            1,
        );
    }
    for gx in (0..=NW).step_by(120) {
        draw_line(
            &mut grid,
            gx as f32,
            0.0,
            gx as f32,
            NH as f32,
            rgba((255, 255, 255), 64),
            1,
        );
    }
    for gy in (0..=NH).step_by(120) {
        draw_line(
            &mut grid,
            0.0,
            gy as f32,
            NW as f32,
            gy as f32,
            rgba((255, 255, 255), 64),
            1,
        );
    }
    paste_alpha(&mut img, &grid, 0, 0);

    let shown = shown_name(name, username);
    let user = display_text(Some(username));
    let body = shown_text(text);

    // 右: アバターの線画 (薄い反転塗り + 白いエッジ線)
    let src = open_avatar(avatar_bytes);
    let (native_w, native_h) = (src.width(), src.height());
    let box_size = 330u32;
    let (bx, by) = (NW - 70 - box_size as i32, 52);
    let gray = image::imageops::grayscale(&fit_crop(&src, box_size, box_size));
    let mut inverted = gray.clone();
    image::imageops::invert(&mut inverted);
    let faint_mask = GrayImage::from_pixel(box_size, box_size, image::Luma([44]));
    let inverted_rgba = {
        let mut rgba_img = RgbaImage::new(box_size, box_size);
        for (x, y, px) in rgba_img.enumerate_pixels_mut() {
            let g = inverted.get_pixel(x, y).0[0];
            *px = Rgba([g, g, g, 255]);
        }
        rgba_img
    };
    paste_masked(&mut img, &inverted_rgba, bx, by, &faint_mask);
    // エッジ (FIND_EDGES → autocontrast → 強調をマスクに)
    let edges = imageproc::filter::filter3x3(
        &gray,
        &[-1.0f32, -1.0, -1.0, -1.0, 8.0, -1.0, -1.0, -1.0, -1.0],
    );
    let edges = autocontrast_gray(&edges, 0.0);
    let mut edge_mask = GrayImage::new(box_size, box_size);
    for (x, y, px) in edge_mask.enumerate_pixels_mut() {
        let v = edges.get_pixel(x, y).0[0] as f32;
        *px = image::Luma([(v * 1.9).min(255.0) as u8]);
    }
    let white = rgb_img(box_size, box_size, (255, 255, 255));
    paste_masked(&mut img, &white, bx, by, &edge_mask);
    outline_rect(
        &mut img,
        bx,
        by,
        bx + box_size as i32,
        by + box_size as i32,
        rgba((255, 255, 255), 255),
        3,
    );

    // 寸法線
    let dim_y = by + box_size as i32 + 24;
    draw_line(
        &mut img,
        bx as f32,
        dim_y as f32,
        (bx + box_size as i32) as f32,
        dim_y as f32,
        rgba((255, 255, 255), 255),
        2,
    );
    draw_line(
        &mut img,
        bx as f32,
        (dim_y - 6) as f32,
        bx as f32,
        (dim_y + 6) as f32,
        rgba((255, 255, 255), 255),
        2,
    );
    draw_line(
        &mut img,
        (bx + box_size as i32) as f32,
        (dim_y - 6) as f32,
        (bx + box_size as i32) as f32,
        (dim_y + 6) as f32,
        rgba((255, 255, 255), 255),
        2,
    );
    draw_plain(
        &mut img,
        (bx + box_size as i32 / 2) as f32,
        (dim_y + 10) as f32,
        "ma",
        &format!("FIG.1  {native_w}x{native_h}"),
        chain.primary(),
        19,
        rgba((255, 255, 255), 255),
        0,
    );

    // 諸元表 (NAME / ID / DATE)
    let (tx0, tx1) = (bx, bx + box_size as i32);
    let ty0 = dim_y + 48;
    let row_h = 46;
    let rows: [(&str, String); 3] = [
        ("NAME", shown.clone()),
        (
            "ID",
            if user.is_empty() {
                "-".to_string()
            } else {
                format!("@{user}")
            },
        ),
        ("DATE", date.to_string()),
    ];
    outline_rect(
        &mut img,
        tx0,
        ty0,
        tx1,
        ty0 + row_h * 3,
        rgba((255, 255, 255), 255),
        2,
    );
    for (i, (label, value)) in rows.iter().enumerate() {
        let ry = ty0 + i as i32 * row_h;
        if i > 0 {
            draw_line(
                &mut img,
                tx0 as f32,
                ry as f32,
                tx1 as f32,
                ry as f32,
                rgba((255, 255, 255), 255),
                1,
            );
        }
        draw_plain(
            &mut img,
            (tx0 + 10) as f32,
            (ry + row_h / 2) as f32,
            "lm",
            label,
            chain.primary(),
            15,
            rgba((210, 228, 255), 255),
            0,
        );
        let value = truncate_units(chain, value, 21, (tx1 - tx0 - 84) as f64, true);
        draw_name_units(
            &mut img,
            (tx0 + 72) as f32,
            (ry + row_h / 2) as f32,
            Anchor::Lm,
            &value,
            chain,
            21,
            rgba((255, 255, 255), 255),
            0,
        );
    }
    draw_line(
        &mut img,
        (tx0 + 62) as f32,
        ty0 as f32,
        (tx0 + 62) as f32,
        (ty0 + row_h * 3) as f32,
        rgba((255, 255, 255), 255),
        1,
    );

    // 左: 本文 (白・太字・左揃え、縦中央)
    let (lines, lh, size) = fit_units(chain, &body, 620.0, 440.0, 58, 22, 1.34);
    let mut ty: i64 = (NH as i64 - lines.len() as i64 * lh) / 2;
    for line in &lines {
        if !line.is_empty() {
            draw_units_line(
                &mut img,
                56.0,
                ty as f32,
                line,
                chain,
                size,
                rgba((255, 255, 255), 255),
                1,
            );
        }
        ty += lh;
    }
    save_png(&img)
}

// ------------------------------------------------------------
// レトロゲーム風 (render_miq_pixel_png)
// ------------------------------------------------------------

pub fn render_pixel(
    avatar_bytes: Option<&[u8]>,
    text: &str,
    name: &str,
    username: &str,
    fonts: &StyleFonts,
) -> Vec<u8> {
    let chain = &fonts.main;
    let body = shown_text(text);
    let shown = shown_name(name, username);
    let mut img = rgb_img(NW as u32, NH as u32, (10, 10, 34));

    // 星空 (本文ハッシュで決定的に散布)
    {
        let mut rng = det_rng(&body, "pixel-stars");
        for _ in 0..110 {
            let sx = rng.gen_range(0..NW);
            let sy = rng.gen_range(0..430);
            let s = [2, 2, 3][rng.gen_range(0..3)];
            // PIL の RGB 画像への描画では α は無視されるため不透明で描く
            let shade = [(255, 255, 255), (205, 208, 230), (150, 155, 190)][rng.gen_range(0..3)];
            fill_rect(&mut img, sx, sy, sx + s, sy + s, rgba(shade, 255));
        }
    }
    // 山影シルエット (2層)
    for (salt, base_y, span, color) in [
        ("pixel-mtn-far", 320, 110, (21, 21, 50)),
        ("pixel-mtn-near", 396, 84, (15, 15, 40)),
    ] {
        let mut mrng = det_rng(&body, salt);
        let mut pts: Vec<(f32, f32)> = vec![(0.0, NH as f32)];
        let mut x = 0;
        while x < NW {
            pts.push((x as f32, (base_y + mrng.gen_range(0..span)) as f32));
            x += 48;
        }
        pts.push((NW as f32, (base_y + mrng.gen_range(0..span)) as f32));
        pts.push((NW as f32, NH as f32));
        fill_polygon(&mut img, &pts, rgba(color, 255));
    }

    // ウィンドウ (白い二重枠)
    let (wx0, wy0, wx1, wy1) = (24, 436, NW - 24, NH - 24);
    fill_rect(&mut img, wx0, wy0, wx1, wy1, rgba((8, 10, 36), 255));
    outline_rect(&mut img, wx0, wy0, wx1, wy1, rgba((255, 255, 255), 255), 4);
    outline_rect(
        &mut img,
        wx0 + 9,
        wy0 + 9,
        wx1 - 9,
        wy1 - 9,
        rgba((255, 255, 255), 255),
        2,
    );

    // 名前タブ
    let tab_name = truncate_units(chain, &shown, 22, 320.0, true);
    let tab_w = units_width(chain, &tab_name, 22) as i32 + 28;
    let tab = [wx0 + 14, wy0 - 38, wx0 + 14 + tab_w, wy0 + 4];
    fill_rect(
        &mut img,
        tab[0],
        tab[1],
        tab[2],
        tab[3],
        rgba((8, 10, 36), 255),
    );
    outline_rect(
        &mut img,
        tab[0],
        tab[1],
        tab[2],
        tab[3],
        rgba((255, 255, 255), 255),
        3,
    );
    draw_name_units(
        &mut img,
        ((tab[0] + tab[2]) / 2) as f32,
        ((tab[1] + tab[3]) / 2) as f32,
        Anchor::Mm,
        &tab_name,
        chain,
        22,
        rgba((255, 255, 255), 255),
        0,
    );

    // ポートレート (ドット絵化したアバター)
    let p_size = 148u32;
    let (px, py) = (wx0 + 26, wy0 + 24);
    let src = open_avatar(avatar_bytes);
    let av = fit_crop(&src, p_size, p_size);
    let av = image::imageops::resize(&av, 30, 30, image::imageops::FilterType::Triangle);
    let av = image::imageops::resize(&av, p_size, p_size, image::imageops::FilterType::Nearest);
    paste_opaque(&mut img, &av, px, py);
    outline_rect(
        &mut img,
        px,
        py,
        px + p_size as i32,
        py + p_size as i32,
        rgba((255, 255, 255), 255),
        3,
    );

    // 本文
    let tx = px + p_size as i32 + 28;
    let (lines, lh, size) = fit_units(
        chain,
        &body,
        (wx1 - tx - 30) as f64,
        (wy1 - wy0 - 56) as f64,
        38,
        16,
        1.34,
    );
    let mut ty: i64 = wy0 as i64 + 30;
    for line in &lines {
        if !line.is_empty() {
            draw_units_line(
                &mut img,
                tx as f32,
                ty as f32,
                line,
                chain,
                size,
                rgba((255, 255, 255), 255),
                0,
            );
        }
        ty += lh;
    }

    // 右下の送り印 ▼
    let (vx, vy) = (wx1 - 52, wy1 - 42);
    fill_polygon(
        &mut img,
        &[
            ((vx - 12) as f32, vy as f32),
            ((vx + 12) as f32, vy as f32),
            (vx as f32, (vy + 14) as f32),
        ],
        rgba((255, 255, 255), 255),
    );
    save_png(&img)
}

// ------------------------------------------------------------
// ゴールド縦書き風 (render_miq_luxury_png)
// ------------------------------------------------------------

pub fn render_luxury(
    avatar_bytes: Option<&[u8]>,
    text: &str,
    name: &str,
    username: &str,
    fonts: &StyleFonts,
) -> Vec<u8> {
    let serif = &fonts.serif;
    let chain = &fonts.main;
    let shown = shown_name(name, username);
    let user = display_text(Some(username));
    let body = shown_text(text);
    let gold: Rgb = (206, 172, 102);
    let gold_bright: Rgb = (232, 201, 128);

    // 背景: 中央が少し明るい深緑 (放射グラデーション相当)
    let mut img = rgb_img(NW as u32, NH as u32, (4, 24, 16));
    {
        let mut glow = rgb_img(NW as u32, NH as u32, (4, 24, 16));
        fill_ellipse(
            &mut glow,
            -260.0,
            -300.0,
            (NW + 260) as f32,
            (NH + 180) as f32,
            rgba((18, 66, 46), 255),
        );
        let glow = blur(&glow, 120.0);
        img = blend(&img, &glow, 0.85);
    }

    // 金の二重細枠 + 四隅のダイヤ装飾
    outline_rect(&mut img, 26, 26, NW - 26, NH - 26, rgba(gold, 255), 3);
    outline_rect(&mut img, 38, 38, NW - 38, NH - 38, rgba(gold, 255), 1);
    for (cx, cy) in [(26, 26), (NW - 26, 26), (26, NH - 26), (NW - 26, NH - 26)] {
        let r = 9.0;
        fill_polygon(
            &mut img,
            &[
                (cx as f32, cy as f32 - r),
                (cx as f32 + r, cy as f32),
                (cx as f32, cy as f32 + r),
                (cx as f32 - r, cy as f32),
            ],
            rgba(gold_bright, 255),
        );
    }

    // 中央上: 金リング付き丸アバター
    let av_size = 148i32;
    let ccx = NW / 2;
    let top = 64;
    outline_ellipse(
        &mut img,
        (ccx - av_size / 2 - 7) as f32,
        (top - 7) as f32,
        (ccx + av_size / 2 + 7) as f32,
        (top + av_size + 7) as f32,
        rgba(gold_bright, 255),
        4,
    );
    outline_ellipse(
        &mut img,
        (ccx - av_size / 2 - 12) as f32,
        (top - 12) as f32,
        (ccx + av_size / 2 + 12) as f32,
        (top + av_size + 12) as f32,
        rgba(gold, 255),
        1,
    );
    let av = circle_avatar(avatar_bytes, av_size as u32);
    paste_alpha(&mut img, &av, ccx - av_size / 2, top);

    // 本文: 金色・明朝の縦書き
    let (columns, adv_y, adv_x, size) = text::fit_vertical(&body, 236, 880, 56, 22);
    let block_w = columns.len() as i64 * adv_x;
    let right_cx = (NW as i64 + block_w) / 2 - adv_x / 2;
    draw_vertical(
        &mut img,
        &columns,
        right_cx,
        252,
        adv_y,
        adv_x,
        size,
        serif,
        gold_bright,
    );

    // 下部: 区切り線付きの名前と @ID
    let disp_name = truncate_units(serif, &shown, 29, 560.0, true);
    let nw = units_width(serif, &disp_name, 29);
    let name_y = 540;
    let line_len = 64.0;
    let gap = 26.0;
    let total_w = line_len * 2.0 + gap * 2.0 + nw;
    let lx = (NW as f64 - total_w) / 2.0;
    draw_line(
        &mut img,
        lx as f32,
        (name_y + 18) as f32,
        (lx + line_len) as f32,
        (name_y + 18) as f32,
        rgba(gold, 255),
        2,
    );
    draw_line(
        &mut img,
        (lx + line_len + gap + nw + gap) as f32,
        (name_y + 18) as f32,
        (lx + total_w) as f32,
        (name_y + 18) as f32,
        rgba(gold, 255),
        2,
    );
    draw_name_units(
        &mut img,
        (lx + line_len + gap) as f32,
        name_y as f32,
        Anchor::La,
        &disp_name,
        serif,
        29,
        rgba(gold_bright, 255),
        0,
    );
    if !user.is_empty() {
        draw_name_units(
            &mut img,
            (NW / 2) as f32,
            (name_y + 52) as f32,
            Anchor::Ma,
            &format!("@{user}"),
            chain,
            21,
            rgba(gold, 255),
            0,
        );
    }
    save_png(&img)
}

// ------------------------------------------------------------
// 和風縦書き風 (render_miq_tate_png)
// ------------------------------------------------------------

pub fn render_tate(
    avatar_bytes: Option<&[u8]>,
    text: &str,
    name: &str,
    username: &str,
    fonts: &StyleFonts,
) -> Vec<u8> {
    let serif = &fonts.serif;
    let chain = &fonts.main;
    let shown = shown_name(name, username);
    let user = display_text(Some(username));
    let body = shown_text(text);
    let ink: Rgb = (34, 32, 30);
    let sub: Rgb = (110, 104, 96);

    let mut img = rgb_img(NW as u32, NH as u32, (247, 243, 233));

    // 左: 正方形アバター
    let av_size = 300u32;
    let av = rounded_avatar(avatar_bytes, av_size, 4);
    paste_alpha(&mut img, &av, 56, 56);
    outline_rect(
        &mut img,
        56,
        56,
        56 + av_size as i32,
        56 + av_size as i32,
        rgba((198, 190, 174), 255),
        2,
    );

    // 名前 (小さなハート装飾つき) と @ID
    let disp_name = truncate_units(chain, &shown, 27, 300.0, true);
    let nw = units_width(chain, &disp_name, 27);
    draw_name_units(
        &mut img,
        62.0,
        408.0,
        Anchor::La,
        &disp_name,
        chain,
        27,
        rgba(ink, 255),
        0,
    );
    heart(
        &mut img,
        62.0 + nw as f32 + 22.0,
        424.0,
        16.0,
        rgba((196, 80, 90), 255),
    );
    if !user.is_empty() {
        draw_name_units(
            &mut img,
            62.0,
            448.0,
            Anchor::La,
            &format!("@{user}"),
            chain,
            21,
            rgba(sub, 255),
            0,
        );
    }

    // 赤い角丸四角 + 白ハートのスタンプ
    rounded_rect(
        &mut img,
        56,
        512,
        128,
        584,
        14,
        Some(rgba((196, 44, 44), 255)),
        None,
    );
    heart(&mut img, 92.0, 550.0, 40.0, rgba((255, 255, 255), 255));

    // 細い縦の区切り線
    draw_line(
        &mut img,
        428.0,
        64.0,
        428.0,
        (NH - 64) as f32,
        rgba((203, 196, 182), 255),
        2,
    );

    // 右: 本文の縦書き
    let (columns, adv_y, adv_x, size) = text::fit_vertical(&body, 500, 620, 50, 20);
    let block_w = columns.len() as i64 * adv_x;
    let right_cx = 470 + (680 - block_w) / 2 + block_w - adv_x / 2;
    draw_vertical(
        &mut img, &columns, right_cx, 84, adv_y, adv_x, size, serif, ink,
    );
    save_png(&img)
}

// ------------------------------------------------------------
// 小説風 (render_miq_novel_png)
// ------------------------------------------------------------

pub fn render_novel(
    avatar_bytes: Option<&[u8]>,
    text: &str,
    name: &str,
    username: &str,
    fonts: &StyleFonts,
) -> Vec<u8> {
    let serif = &fonts.serif;
    let chain = &fonts.main;
    let shown = shown_name(name, username);
    let user = display_text(Some(username));
    let body = shown_text(text);
    let ink: Rgb = (28, 28, 28);
    let sub: Rgb = (120, 118, 112);

    let mut img = rgb_img(NW as u32, NH as u32, (250, 249, 246));

    // 本文: 左 約62% に上揃え、行間広め
    let (lines, lh, size) = fit_units(serif, &body, 668.0, 520.0, 40, 20, 1.85);
    let mut ty: i64 = 76;
    for line in &lines {
        if !line.is_empty() {
            draw_units_line(
                &mut img,
                64.0,
                ty as f32,
                line,
                serif,
                size,
                rgba(ink, 255),
                0,
            );
        }
        ty += lh;
    }

    // 右: 正方形アバター (柔らかい影つき)
    let av_size = 300u32;
    let (ax, ay) = (816, 84);
    {
        let mut shadow = RgbaImage::new(av_size + 40, av_size + 40);
        fill_rect(
            &mut shadow,
            20,
            20,
            (av_size + 20) as i32,
            (av_size + 20) as i32,
            rgba((0, 0, 0), 90),
        );
        let shadow = blur(&shadow, 12.0);
        paste_alpha(&mut img, &shadow, ax - 14, ay - 8);
    }
    let av = rounded_avatar(avatar_bytes, av_size, 6);
    paste_alpha(&mut img, &av, ax, ay);

    // アバターの下: 名前と @ID
    let disp_name = truncate_units(chain, &shown, 28, 320.0, true);
    draw_name_units(
        &mut img,
        ax as f32,
        (ay + av_size as i32 + 26) as f32,
        Anchor::La,
        &disp_name,
        chain,
        28,
        rgba(ink, 255),
        0,
    );
    if !user.is_empty() {
        draw_name_units(
            &mut img,
            ax as f32,
            (ay + av_size as i32 + 68) as f32,
            Anchor::La,
            &format!("@{user}"),
            chain,
            22,
            rgba(sub, 255),
            0,
        );
    }
    save_png(&img)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::image::TextFont;

    fn test_fonts() -> Option<StyleFonts> {
        let path = std::path::Path::new("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf");
        let font = TextFont::load(path)?;
        let chain = Arc::new(FontChain { fonts: vec![font] });
        Some(StyleFonts {
            main: chain.clone(),
            serif: chain.clone(),
            dela: chain.clone(),
            hand: chain,
        })
    }

    #[test]
    fn style_renderers_produce_png() {
        let Some(fonts) = test_fonts() else {
            return;
        };
        let cases: Vec<Vec<u8>> = vec![
            render_manga(None, "Manga style text", "Alice", "alice", &fonts),
            render_music(None, "Music style text", "Alice", "alice", &fonts),
            render_news(None, "News style text", "Alice", "alice", &fonts),
            render_xpost(None, "X post style text", "Alice", "alice", &fonts),
            render_rpg(None, "RPG style text", "Alice", "alice", &fonts),
            render_blueprint(
                None,
                "Blueprint text",
                "Alice",
                "alice",
                &fonts,
                "2026.12.04",
            ),
            render_pixel(None, "Pixel style text", "Alice", "alice", &fonts),
            render_luxury(None, "Luxury text here", "Alice", "alice", &fonts),
            render_tate(None, "Tate text here", "Alice", "alice", &fonts),
            render_novel(None, "Novel style text", "Alice", "alice", &fonts),
        ];
        for png in &cases {
            assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
            let img = image::load_from_memory(png).unwrap();
            assert_eq!((img.width(), img.height()), (1200, 675));
        }
    }
}
