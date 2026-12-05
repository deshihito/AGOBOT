//! MIQ のカード系レンダラ (トレカ/ネオン/ダーク/ポップ/パステル/
//! チケット/ノート/グラスカード)。
//!
//! 元: core/general/miq/miq_cards.py の render_miq_card_png /
//!     render_miq_neon_png / render_miq_dark_png / render_miq_pop_png /
//!     render_miq_pastel_png / render_miq_ticket_png /
//!     render_miq_note_png / render_miq_glass_png。
//! レアリティ抽選・配色抽選・★数・ATK/DEF・座席・No. の導出は
//! ロジック層 (logic::general::miq::deterministic) を使う。
//!
//! Python 版との主な差分 (render.rs / render_styles.rs の差分に加えて):
//! - レアリティ/配色の抽選列は Python の random と一致しない
//!   (重みと分布は同一)。
//! - note の写真の傾けは expand 付きで imageproc の回転を使う
//!   （補間は Bilinear で PIL の Bicubic とは厳密には一致しない）。

use image::{Rgba, RgbaImage};
use rand::Rng;

use crate::logic::general::miq::text::{self, display_text, Rgb};
use crate::logic::general::miq::{
    card_atk_def, card_frame_stops, card_star_count, pick_card_rarity, pick_ticket_palette,
    ticket_no, ticket_seat,
};

use super::render::*;
use super::render_styles::{brightness, heart, shown_name, shown_text, star4, star5, StyleFonts};

const NW: i32 = NEW_W;
const NH: i32 = NEW_H;

// ------------------------------------------------------------
// トレカ風 (render_miq_card_png)
// ------------------------------------------------------------

pub fn render_card(
    avatar_bytes: Option<&[u8]>,
    text: &str,
    name: &str,
    username: &str,
    fonts: &StyleFonts,
    date: &str,
) -> Vec<u8> {
    let chain = &fonts.main;
    let serif = &fonts.serif;
    let shown = shown_name(name, username);
    let user = display_text(Some(username));
    let body = shown_text(text);
    let (_weight, (star_lo, star_hi), stat_mult, frame_key) =
        *pick_card_rarity(&mut rand::thread_rng());
    let stops = card_frame_stops(frame_key).unwrap_or(&[]);

    // 背景: 濃紫グラデーション + 星屑
    let mut img = vertical_gradient(NW as u32, NH as u32, (30, 12, 54), (16, 6, 30));
    {
        let mut rng = det_rng(&body, "card-bg");
        for _ in 0..26 {
            let sx = rng.gen_range(0..NW);
            let sy = rng.gen_range(0..NH);
            let r = [4.0, 6.0, 8.0][rng.gen_range(0..3)];
            let a = [90, 140, 190][rng.gen_range(0..3)];
            star4(
                &mut img,
                sx as f32,
                sy as f32,
                r,
                rgba((255, 255, 255), a),
                None,
            );
            fill_ellipse(
                &mut img,
                (sx - 1) as f32,
                (sy - 1) as f32,
                (sx + 1) as f32,
                (sy + 1) as f32,
                rgba((255, 255, 255), 160),
            );
        }
    }

    // カード枠: 虹色グラデーション (横)
    let (cx0, cy0, cw, ch) = (40, 30, 368, 615);
    let grad = horizontal_gradient(cw as u32, ch as u32, stops);
    let mask = rounded_mask(cw as u32, ch as u32, 20);
    paste_masked(&mut img, &grad, cx0, cy0, &mask);
    // 内側: クリーム地
    let (ix0, iy0, ix1, iy1) = (cx0 + 11, cy0 + 11, cx0 + cw - 11, cy0 + ch - 11);
    rounded_rect(
        &mut img,
        ix0,
        iy0,
        ix1,
        iy1,
        13,
        Some(rgba((247, 243, 233), 255)),
        None,
    );

    // 上部黒帯: 名前 + レアリティ ★
    let band = [ix0 + 12, iy0 + 12, ix1 - 12, iy0 + 64];
    rounded_rect(
        &mut img,
        band[0],
        band[1],
        band[2],
        band[3],
        8,
        Some(rgba((17, 17, 26), 255)),
        None,
    );
    let band_name = truncate_units(chain, &shown, 23, 190.0, true);
    draw_name_units(
        &mut img,
        (band[0] + 14) as f32,
        ((band[1] + band[3]) / 2) as f32,
        Anchor::Lm,
        &band_name,
        chain,
        23,
        rgba((255, 255, 255), 255),
        1,
    );
    let star_n = card_star_count(&body, star_lo, star_hi);
    for i in 0..star_n {
        star5(
            &mut img,
            (band[2] - 18) as f32 - (i as f32) * 27.0,
            ((band[1] + band[3]) / 2) as f32,
            11.0,
            rgba((245, 197, 66), 255),
        );
    }

    // アバターエリア
    let (ax0, ay0, ax1, ay1) = (ix0 + 12, band[3] + 12, ix1 - 12, band[3] + 334);
    let src = open_avatar(avatar_bytes);
    let av = fit_crop(&src, (ax1 - ax0) as u32, (ay1 - ay0) as u32);
    paste_opaque(&mut img, &av, ax0, ay0);
    outline_rect(&mut img, ax0, ay0, ax1, ay1, rgba((40, 40, 52), 255), 2);
    if !user.is_empty() {
        draw_name_units(
            &mut img,
            ax0 as f32,
            (ay1 + 14) as f32,
            Anchor::La,
            &format!("@{user}"),
            chain,
            20,
            rgba((96, 96, 108), 255),
            0,
        );
    }
    draw_plain(
        &mut img,
        ax0 as f32,
        (ay1 + 50) as f32,
        "la",
        date,
        chain.primary(),
        18,
        rgba((122, 120, 112), 255),
        0,
    );
    let (atk, dfn) = card_atk_def(&body, stat_mult);
    draw_plain(
        &mut img,
        ax0 as f32,
        (iy1 - 42) as f32,
        "la",
        &format!("ATK {atk}"),
        chain.primary(),
        24,
        rgba((26, 26, 36), 255),
        0,
    );
    draw_plain(
        &mut img,
        ax1 as f32,
        (iy1 - 42) as f32,
        "ra",
        &format!("DEF {dfn}"),
        chain.primary(),
        24,
        rgba((26, 26, 36), 255),
        0,
    );

    // 上位レアリティの追加演出
    if frame_key == "super" || frame_key == "ultra" {
        let mut fx = det_rng(&body, "card-rare-fx");
        for _ in 0..10 {
            let fx_x = fx.gen_range(cx0 + cw + 30..NW - 20);
            let fx_y = fx.gen_range(30..NH - 30);
            let r = [6.0, 9.0, 12.0][fx.gen_range(0..3)];
            star4(
                &mut img,
                fx_x as f32,
                fx_y as f32,
                r,
                rgba((245, 197, 66), 200),
                None,
            );
        }
    }
    if frame_key == "ultra" {
        // ホログラム光沢 (斜めの白帯をカード枠内に合成)
        let mut sheen = RgbaImage::new(cw as u32, ch as u32);
        let mut sx = -ch;
        while sx < cw + ch {
            let shift = (ch as f32 * 0.45) as i32;
            fill_polygon(
                &mut sheen,
                &[
                    (sx as f32, 0.0),
                    ((sx + 20) as f32, 0.0),
                    ((sx + 20 - shift) as f32, ch as f32),
                    ((sx - shift) as f32, ch as f32),
                ],
                rgba((255, 255, 255), 34),
            );
            sx += 54;
        }
        let mut region =
            image::imageops::crop_imm(&img, cx0 as u32, cy0 as u32, cw as u32, ch as u32)
                .to_image();
        paste_alpha(&mut region, &sheen, 0, 0);
        paste_masked(&mut img, &region, cx0, cy0, &mask);
    }

    // 右: 本文 (明朝優先) + 署名
    let tx = cx0 + cw + 46;
    let (lines, lh, size) = fit_units(serif, &body, (NW - tx - 50) as f64, 300.0, 56, 22, 1.34);
    let mut ty: i64 = 150;
    for line in &lines {
        if !line.is_empty() {
            draw_units_line(
                &mut img,
                tx as f32,
                ty as f32,
                line,
                serif,
                size,
                rgba((255, 255, 255), 255),
                0,
            );
        }
        ty += lh;
    }
    let sig = truncate_units(
        serif,
        &format!("― {shown}"),
        27,
        (NW - tx - 50) as f64,
        true,
    );
    draw_name_units(
        &mut img,
        tx as f32,
        528.0,
        Anchor::La,
        &sig,
        serif,
        27,
        rgba((235, 230, 250), 255),
        0,
    );
    star4(
        &mut img,
        (tx + 6) as f32,
        586.0,
        9.0,
        rgba((255, 255, 255), 255),
        None,
    );
    save_png(&img)
}

// ------------------------------------------------------------
// ネオン風 (render_miq_neon_png)
// ------------------------------------------------------------

pub fn render_neon(
    avatar_bytes: Option<&[u8]>,
    text: &str,
    name: &str,
    username: &str,
    fonts: &StyleFonts,
) -> Vec<u8> {
    let chain = &fonts.main;
    let shown = shown_name(name, username);
    let user = display_text(Some(username));
    let body = shown_text(text);

    let mut img = vertical_gradient(NW as u32, NH as u32, (10, 5, 20), (30, 7, 42));

    // 右: アバターのグロー付き二重リング
    let (ccx, ccy, r) = (884, 330, 186);
    {
        let mut glow = RgbaImage::new(NW as u32, NH as u32);
        fill_ellipse(
            &mut glow,
            (ccx - r - 16) as f32,
            (ccy - r - 16) as f32,
            (ccx + r + 16) as f32,
            (ccy + r + 16) as f32,
            rgba((255, 43, 214), 255),
        );
        let glow = blur(&glow, 36.0);
        paste_alpha(&mut img, &glow, 0, 0);
        paste_alpha(&mut img, &glow, 0, 0);
    }
    let av = circle_avatar(avatar_bytes, (r * 2) as u32);
    paste_alpha(&mut img, &av, ccx - r, ccy - r);
    outline_ellipse(
        &mut img,
        (ccx - r - 9) as f32,
        (ccy - r - 9) as f32,
        (ccx + r + 9) as f32,
        (ccy + r + 9) as f32,
        rgba((255, 43, 214), 255),
        6,
    );
    outline_ellipse(
        &mut img,
        (ccx - r + 4) as f32,
        (ccy - r + 4) as f32,
        (ccx + r - 4) as f32,
        (ccy + r - 4) as f32,
        rgba((255, 140, 245), 255),
        3,
    );

    // 左: 本文 (シアンのネオングロー)
    let (lines, lh, size) = fit_units(chain, &body, 540.0, 360.0, 58, 22, 1.34);
    let ty = (90).max((470 - lines.len() as i64 * lh) / 2 + 40);
    super::render_styles::glow_lines_units(
        &mut img,
        &lines,
        64.0,
        ty as f32,
        lh,
        chain,
        size,
        (196, 255, 255),
        (0, 224, 255),
        9.0,
    );

    // 左下: 表示名 (ピンクのグロー) + @username
    let name = truncate_units(chain, &shown, 30, 540.0, true);
    let metrics = chain.metrics(30);
    let name_lines = text::wrap_units(&name, 540.0, &metrics);
    super::render_styles::glow_lines_units(
        &mut img,
        &name_lines,
        64.0,
        548.0,
        40,
        chain,
        30,
        (255, 190, 248),
        (255, 43, 214),
        7.0,
    );
    if !user.is_empty() {
        draw_name_units(
            &mut img,
            64.0,
            596.0,
            Anchor::La,
            &format!("@{user}"),
            chain,
            22,
            rgba((168, 168, 186), 255),
            0,
        );
    }
    save_png(&img)
}

// ------------------------------------------------------------
// ダーク風 (render_miq_dark_png)
// ------------------------------------------------------------

pub fn render_dark(
    avatar_bytes: Option<&[u8]>,
    text: &str,
    name: &str,
    username: &str,
    fonts: &StyleFonts,
) -> Vec<u8> {
    let chain = &fonts.main;
    let shown = shown_name(name, username);
    let user = display_text(Some(username));
    let body = shown_text(text);

    let src = open_avatar(avatar_bytes);
    let mut img = fit_crop(&src, NW as u32, NH as u32);
    img = to_grayscale(&img);
    img = brightness(&img, 0.85);
    // コントラスト 1.06 (グレースケール平均を軸に)
    {
        let mean = {
            let sum: u64 = img.pixels().map(|p| p.0[0] as u64).sum();
            sum as f64 / (img.width() as f64 * img.height() as f64)
        };
        for px in img.pixels_mut() {
            for ch in px.0.iter_mut().take(3) {
                let v = *ch as f64;
                *ch = (mean + (v - mean) * 1.06).clamp(0.0, 255.0) as u8;
            }
        }
    }
    // 下部グラデーション (黒)
    for yy in 260..NH {
        let alpha = (238.0 * (yy - 260) as f64 / (NH - 260) as f64) as u8;
        for x in 0..NW {
            blend_px(&mut img, x, yy, rgba((0, 0, 0), alpha));
        }
    }

    // 本文 (左下、白・太字)
    let (lines, lh, size) = fit_units(chain, &body, 830.0, 290.0, 64, 24, 1.34);
    let mut ty: i64 = 472 - lines.len() as i64 * lh;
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
                2,
            );
        }
        ty += lh;
    }
    draw_line(
        &mut img,
        56.0,
        496.0,
        172.0,
        496.0,
        rgba((255, 255, 255), 255),
        3,
    );
    let disp_name = truncate_units(chain, &shown, 29, 700.0, true);
    draw_name_units(
        &mut img,
        56.0,
        512.0,
        Anchor::La,
        &disp_name,
        chain,
        29,
        rgba((255, 255, 255), 255),
        1,
    );
    if !user.is_empty() {
        draw_name_units(
            &mut img,
            56.0,
            552.0,
            Anchor::La,
            &format!("@{user}"),
            chain,
            21,
            rgba((203, 203, 203), 255),
            0,
        );
    }
    save_png(&img)
}

// ------------------------------------------------------------
// ポップ風 (render_miq_pop_png)
// ------------------------------------------------------------

pub fn render_pop(
    avatar_bytes: Option<&[u8]>,
    text: &str,
    name: &str,
    username: &str,
    fonts: &StyleFonts,
) -> Vec<u8> {
    let chain = &fonts.main;
    let dela = &fonts.dela;
    let shown = shown_name(name, username);
    let user = display_text(Some(username));
    let body = shown_text(text);

    let mut img = rgb_img(NW as u32, NH as u32, (255, 208, 40));
    for gx in (14..NW).step_by(27) {
        for gy in (14..NH).step_by(27) {
            fill_ellipse(
                &mut img,
                (gx - 2) as f32,
                (gy - 2) as f32,
                (gx + 2) as f32,
                (gy + 2) as f32,
                rgba((243, 183, 16), 255),
            );
        }
    }

    // 白カード (黒太枠 + 右下オフセットの黒シャドウ)
    let card = [36, 64, 800, 610];
    rounded_rect(
        &mut img,
        card[0] + 13,
        card[1] + 13,
        card[2] + 13,
        card[3] + 13,
        16,
        Some(rgba((0, 0, 0), 255)),
        None,
    );
    rounded_rect(
        &mut img,
        card[0],
        card[1],
        card[2],
        card[3],
        16,
        Some(rgba((255, 255, 255), 255)),
        Some((rgba((0, 0, 0), 255), 5)),
    );
    star4(
        &mut img,
        798.0,
        56.0,
        30.0,
        rgba((255, 255, 255), 255),
        Some((rgba((0, 0, 0), 255), 3)),
    );

    // 本文 (極太ゴシック優先)
    let (lines, lh, size) = fit_units(dela, &body, 684.0, 420.0, 54, 22, 1.34);
    let mut ty: i64 = ((card[1] + card[3]) / 2) as i64 - (lines.len() as i64 * lh) / 2;
    for line in &lines {
        if !line.is_empty() {
            draw_units_line(
                &mut img,
                74.0,
                ty as f32,
                line,
                dela,
                size,
                rgba((10, 10, 10), 255),
                0,
            );
        }
        ty += lh;
    }

    // 右: アバター (角丸四角、黒枠+シャドウ)
    let av_box = [848, 88, 1140, 380];
    rounded_rect(
        &mut img,
        av_box[0] + 10,
        av_box[1] + 10,
        av_box[2] + 10,
        av_box[3] + 10,
        18,
        Some(rgba((0, 0, 0), 255)),
        None,
    );
    let av = rounded_avatar(avatar_bytes, (av_box[2] - av_box[0]) as u32, 18);
    paste_alpha(&mut img, &av, av_box[0], av_box[1]);
    rounded_rect(
        &mut img,
        av_box[0],
        av_box[1],
        av_box[2],
        av_box[3],
        18,
        None,
        Some((rgba((0, 0, 0), 255), 5)),
    );

    // ピンクのピル型バッジ (表示名)
    let pill = [848, 420, 1140, 484];
    rounded_rect(
        &mut img,
        pill[0] + 6,
        pill[1] + 6,
        pill[2] + 6,
        pill[3] + 6,
        32,
        Some(rgba((0, 0, 0), 255)),
        None,
    );
    rounded_rect(
        &mut img,
        pill[0],
        pill[1],
        pill[2],
        pill[3],
        32,
        Some(rgba((255, 110, 190), 255)),
        None,
    );
    let pill_name = truncate_units(chain, &shown, 25, 252.0, true);
    draw_name_units(
        &mut img,
        ((pill[0] + pill[2]) / 2) as f32,
        ((pill[1] + pill[3]) / 2) as f32,
        Anchor::Mm,
        &pill_name,
        chain,
        25,
        rgba((10, 10, 10), 255),
        0,
    );
    if !user.is_empty() {
        let user_text = truncate_units(chain, &format!("@{user}"), 23, 280.0, true);
        draw_name_units(
            &mut img,
            ((pill[0] + pill[2]) / 2) as f32,
            522.0,
            Anchor::Ma,
            &user_text,
            chain,
            23,
            rgba((10, 10, 10), 255),
            1,
        );
    }
    save_png(&img)
}

// ------------------------------------------------------------
// パステル風 (render_miq_pastel_png)
// ------------------------------------------------------------

pub fn render_pastel(
    avatar_bytes: Option<&[u8]>,
    text: &str,
    name: &str,
    username: &str,
    fonts: &StyleFonts,
) -> Vec<u8> {
    let chain = &fonts.main;
    let shown = shown_name(name, username);
    let user = display_text(Some(username));
    let body = shown_text(text);

    // 横グラデーション (ピンク → ラベンダー → 水色) + 白ドット
    let mut img = horizontal_gradient(
        NW as u32,
        NH as u32,
        &[(253, 216, 233), (216, 206, 245), (188, 226, 250)],
    );
    for gx in (15..NW).step_by(30) {
        for gy in (15..NH).step_by(30) {
            fill_ellipse(
                &mut img,
                (gx - 2) as f32,
                (gy - 2) as f32,
                (gx + 2) as f32,
                (gy + 2) as f32,
                rgba((255, 255, 255), 110),
            );
        }
    }

    // 装飾 (ハートと星)
    heart(&mut img, 676.0, 108.0, 46.0, rgba((248, 130, 175), 255));
    heart(&mut img, 796.0, 74.0, 26.0, rgba((250, 205, 80), 255));
    star4(
        &mut img,
        876.0,
        156.0,
        17.0,
        rgba((255, 255, 255), 255),
        None,
    );
    star4(
        &mut img,
        1078.0,
        108.0,
        21.0,
        rgba((250, 205, 80), 255),
        None,
    );
    star4(
        &mut img,
        726.0,
        470.0,
        19.0,
        rgba((110, 220, 190), 255),
        None,
    );
    star4(
        &mut img,
        1128.0,
        500.0,
        25.0,
        rgba((248, 130, 175), 255),
        None,
    );

    // 右: アバター (白い太リング + 内側ピンク)
    let (ccx, ccy) = (922, 302);
    fill_ellipse(
        &mut img,
        (ccx - 180) as f32,
        (ccy - 180) as f32,
        (ccx + 180) as f32,
        (ccy + 180) as f32,
        rgba((255, 255, 255), 255),
    );
    fill_ellipse(
        &mut img,
        (ccx - 169) as f32,
        (ccy - 169) as f32,
        (ccx + 169) as f32,
        (ccy + 169) as f32,
        rgba((251, 131, 175), 255),
    );
    let av = circle_avatar(avatar_bytes, 318);
    paste_alpha(&mut img, &av, ccx - 159, ccy - 159);

    // アバター下: 白ピル (表示名ピンク字) + @username
    let pill_name = truncate_units(chain, &shown, 24, 300.0, true);
    let tw = units_width(chain, &pill_name, 24);
    let pill = [
        (ccx as f64 - tw / 2.0 - 26.0) as i32,
        506,
        (ccx as f64 + tw / 2.0 + 26.0) as i32,
        552,
    ];
    rounded_rect(
        &mut img,
        pill[0],
        pill[1],
        pill[2],
        pill[3],
        23,
        Some(rgba((255, 255, 255), 255)),
        None,
    );
    draw_name_units(
        &mut img,
        ccx as f32,
        529.0,
        Anchor::Mm,
        &pill_name,
        chain,
        24,
        rgba((238, 108, 160), 255),
        0,
    );
    if !user.is_empty() {
        draw_name_units(
            &mut img,
            ccx as f32,
            574.0,
            Anchor::Ma,
            &format!("@{user}"),
            chain,
            20,
            rgba((122, 126, 152), 255),
            0,
        );
    }

    // 左: 本文
    let (lines, lh, size) = fit_units(chain, &body, 576.0, 380.0, 47, 20, 1.34);
    let mut ty: i64 = (NH as i64 - lines.len() as i64 * lh) / 2;
    for line in &lines {
        if !line.is_empty() {
            draw_units_line(
                &mut img,
                60.0,
                ty as f32,
                line,
                chain,
                size,
                rgba((76, 74, 98), 255),
                0,
            );
        }
        ty += lh;
    }
    save_png(&img)
}

// ------------------------------------------------------------
// チケット風 (render_miq_ticket_png)
// ------------------------------------------------------------

pub fn render_ticket(
    avatar_bytes: Option<&[u8]>,
    text: &str,
    name: &str,
    username: &str,
    fonts: &StyleFonts,
    date: &str,
) -> Vec<u8> {
    let chain = &fonts.main;
    let shown = shown_name(name, username);
    let user = display_text(Some(username));
    let body = shown_text(text);
    let (_weight, bg_color, band_color, paper_color, accent_color) =
        *pick_ticket_palette(&mut rand::thread_rng());
    let ink: Rgb = (22, 22, 20);

    let mut img = rgb_img(NW as u32, NH as u32, bg_color);

    // チケット本体 + 左端の帯 (角丸マスクで帯の角も揃える)
    let (tx0, ty0, tx1, ty1) = (52, 150, 1148, 525);
    rounded_rect(
        &mut img,
        tx0,
        ty0,
        tx1,
        ty1,
        16,
        Some(rgba(paper_color, 255)),
        None,
    );
    {
        let mut band = RgbaImage::new((tx1 - tx0) as u32, (ty1 - ty0) as u32);
        fill_rect(&mut band, 0, 0, 18, ty1 - ty0, rgba(band_color, 255));
        let mask = rounded_mask((tx1 - tx0) as u32, (ty1 - ty0) as u32, 16);
        paste_masked(&mut img, &band, tx0, ty0, &mask);
    }

    // ミシン目 (縦の破線) + 上下の半円ノッチ
    let perf_x = 928;
    let mut yy = ty0 + 18;
    while yy < ty1 - 16 {
        draw_line(
            &mut img,
            perf_x as f32,
            yy as f32,
            perf_x as f32,
            (yy + 10) as f32,
            rgba((142, 142, 132), 255),
            2,
        );
        yy += 18;
    }
    fill_ellipse(
        &mut img,
        (perf_x - 15) as f32,
        (ty0 - 15) as f32,
        (perf_x + 15) as f32,
        (ty0 + 15) as f32,
        rgba(bg_color, 255),
    );
    fill_ellipse(
        &mut img,
        (perf_x - 15) as f32,
        (ty1 - 15) as f32,
        (perf_x + 15) as f32,
        (ty1 + 15) as f32,
        rgba(bg_color, 255),
    );

    // ヘッダ: ADMIT ONE / No.
    draw_plain(
        &mut img,
        94.0,
        178.0,
        "la",
        "ADMIT ONE",
        chain.primary(),
        20,
        rgba(accent_color, 255),
        1,
    );
    draw_plain(
        &mut img,
        896.0,
        178.0,
        "ra",
        &ticket_no(&body),
        chain.primary(),
        20,
        rgba((110, 104, 90), 255),
        0,
    );

    // 本文 (黒・太字・左揃え)
    let (lines, lh, size) = fit_units(chain, &body, 786.0, 176.0, 50, 21, 1.34);
    let mut ty: i64 = 226;
    for line in &lines {
        if !line.is_empty() {
            draw_units_line(
                &mut img,
                94.0,
                ty as f32,
                line,
                chain,
                size,
                rgba(ink, 255),
                1,
            );
        }
        ty += lh;
    }
    draw_line(
        &mut img,
        94.0,
        448.0,
        896.0,
        448.0,
        rgba((202, 198, 182), 255),
        2,
    );

    // 下段カラム: GUEST / DATE / SEAT
    let guest = truncate_units(chain, &shown, 22, 240.0, true);
    let cols: [(i32, &str, String); 3] = [
        (94, "GUEST", guest),
        (380, "DATE", date.to_string()),
        (640, "SEAT", ticket_seat(&body)),
    ];
    for (col_x, label, value) in &cols {
        draw_plain(
            &mut img,
            *col_x as f32,
            462.0,
            "la",
            label,
            chain.primary(),
            15,
            rgba((122, 118, 106), 255),
            0,
        );
        draw_name_units(
            &mut img,
            *col_x as f32,
            482.0,
            Anchor::La,
            value,
            chain,
            22,
            rgba(ink, 255),
            0,
        );
    }

    // スタブ: 丸アバター (黒リング) + @username + バーコード
    let (scx, scy) = (1038, 250);
    fill_ellipse(
        &mut img,
        (scx - 69) as f32,
        (scy - 69) as f32,
        (scx + 69) as f32,
        (scy + 69) as f32,
        rgba((15, 15, 15), 255),
    );
    let av = circle_avatar(avatar_bytes, 124);
    paste_alpha(&mut img, &av, scx - 62, scy - 62);
    if !user.is_empty() {
        let user_text = truncate_units(chain, &format!("@{user}"), 20, 190.0, true);
        draw_name_units(
            &mut img,
            scx as f32,
            338.0,
            Anchor::Ma,
            &user_text,
            chain,
            20,
            rgba(ink, 255),
            0,
        );
    }
    {
        let mut brng = det_rng(&body, "ticket-barcode");
        let mut bx = 964;
        while bx < 1106 {
            let bw = [2, 3, 4, 6][brng.gen_range(0..4)];
            if brng.gen_bool(0.78) {
                fill_rect(&mut img, bx, 418, bx + bw, 496, rgba((15, 15, 15), 255));
            }
            bx += bw + [2, 3, 4][brng.gen_range(0..3)];
        }
    }
    save_png(&img)
}

// ------------------------------------------------------------
// ノート風 (render_miq_note_png)
// ------------------------------------------------------------

pub fn render_note(
    avatar_bytes: Option<&[u8]>,
    text: &str,
    name: &str,
    username: &str,
    fonts: &StyleFonts,
) -> Vec<u8> {
    let chain = &fonts.main;
    let hand = &fonts.hand;
    let shown = shown_name(name, username);
    let user = display_text(Some(username));
    let body = shown_text(text);

    let mut img = rgb_img(NW as u32, NH as u32, (250, 247, 238));
    // 横罫線 + 左の赤マージン線 + パンチ穴
    for yy in (64..NH).step_by(44) {
        draw_line(
            &mut img,
            0.0,
            yy as f32,
            NW as f32,
            yy as f32,
            rgba((170, 198, 230), 255),
            1,
        );
    }
    draw_line(
        &mut img,
        104.0,
        0.0,
        104.0,
        NH as f32,
        rgba((243, 158, 158), 255),
        2,
    );
    for hy in [180, 480] {
        fill_ellipse(
            &mut img,
            26.0,
            (hy - 14) as f32,
            54.0,
            (hy + 14) as f32,
            rgba((233, 229, 221), 255),
        );
        outline_ellipse(
            &mut img,
            26.0,
            (hy - 14) as f32,
            54.0,
            (hy + 14) as f32,
            rgba((208, 203, 192), 255),
            2,
        );
    }

    // 本文 (手書き風フォントがあれば優先、紺色)
    let (lines, lh, size) = fit_units(hand, &body, 586.0, 340.0, 46, 20, 1.34);
    let mut ty: i64 = (NH as i64 - lines.len() as i64 * lh) / 2;
    for line in &lines {
        if !line.is_empty() {
            draw_units_line(
                &mut img,
                150.0,
                ty as f32,
                line,
                hand,
                size,
                rgba((40, 54, 112), 255),
                0,
            );
        }
        ty += lh;
    }

    // 右: 写真プリント風アバター (白枠、少し傾け、上部にマスキングテープ)
    {
        let mut photo = RgbaImage::new(332, 366);
        fill_rect(&mut photo, 0, 0, 332, 366, rgba((255, 255, 255), 255));
        let src = open_avatar(avatar_bytes);
        let face = fit_crop(&src, 300, 300);
        paste_opaque(&mut photo, &face, 16, 16);
        // 影 (回転後のシルエット) → 本体の順に貼る
        let rotated = rotate_photo(&photo, -4.0);
        let mut shadow = RgbaImage::new(rotated.width(), rotated.height());
        for (x, y, px) in shadow.enumerate_pixels_mut() {
            let a = rotated.get_pixel(x, y).0[3] as u32;
            *px = Rgba([60, 55, 40, (a * 28 / 100) as u8]);
        }
        paste_alpha(&mut img, &shadow, 796, 76);
        paste_alpha(&mut img, &rotated, 788, 66);
        // マスキングテープ
        let mut tape = RgbaImage::new(150, 40);
        fill_rect(&mut tape, 0, 0, 150, 40, rgba((250, 231, 150), 190));
        let tape = rotate_photo(&tape, 8.0);
        paste_alpha(&mut img, &tape, 872, 48);
    }

    // 写真の下: 星 + 表示名 (黄色マーカーハイライト) + @username
    star4(&mut img, 758.0, 452.0, 14.0, rgba((40, 54, 112), 255), None);
    let disp_name = truncate_units(hand, &shown, 26, 330.0, true);
    let tw = units_width(hand, &disp_name, 26);
    fill_rect(
        &mut img,
        800,
        470,
        (800.0 + tw) as i32 + 16,
        506,
        rgba((255, 236, 130), 150),
    );
    draw_name_units(
        &mut img,
        808.0,
        474.0,
        Anchor::La,
        &disp_name,
        hand,
        26,
        rgba((32, 36, 60), 255),
        0,
    );
    if !user.is_empty() {
        draw_name_units(
            &mut img,
            808.0,
            516.0,
            Anchor::La,
            &format!("@{user}"),
            chain,
            19,
            rgba((115, 115, 125), 255),
            0,
        );
    }
    save_png(&img)
}

/// 写真の傾け (PIL の rotate(expand=True) 相当)。
/// 拡張キャンバスに中心を合わせて回す。角度は PIL の規約
/// （反時計回りが正）で受け、時計回りが正の imageproc へは符号を
/// 反転して渡す（従来は符号が逆で傾き方向が Python 版と逆だった）。
fn rotate_photo(img: &RgbaImage, degrees: f32) -> RgbaImage {
    let (w, h) = (img.width() as f32, img.height() as f32);
    let rad = degrees.abs().to_radians();
    let nw = (w * rad.cos() + h * rad.sin()).ceil() as u32;
    let nh = (w * rad.sin() + h * rad.cos()).ceil() as u32;
    let mut canvas = RgbaImage::new(nw, nh);
    let ox = ((nw as f32 - w) / 2.0) as i32;
    let oy = ((nh as f32 - h) / 2.0) as i32;
    paste_alpha(&mut canvas, img, ox, oy);
    imageproc::geometric_transformations::rotate_about_center(
        &canvas,
        -degrees.to_radians(),
        imageproc::geometric_transformations::Interpolation::Bilinear,
        Rgba([0, 0, 0, 0]),
    )
}

// ------------------------------------------------------------
// グラスカード風 (render_miq_glass_png)
// ------------------------------------------------------------

pub fn render_glass(
    avatar_bytes: Option<&[u8]>,
    text: &str,
    name: &str,
    username: &str,
    fonts: &StyleFonts,
) -> Vec<u8> {
    let chain = &fonts.main;
    let shown = shown_name(name, username);
    let user = display_text(Some(username));
    let body = shown_text(text);

    // 背景: 4隅の色を補間したメッシュグラデーション
    let mut mesh = RgbaImage::new(2, 2);
    mesh.put_pixel(0, 0, rgba((18, 186, 168), 255));
    mesh.put_pixel(1, 0, rgba((96, 58, 208), 255));
    mesh.put_pixel(0, 1, rgba((219, 66, 138), 255));
    mesh.put_pixel(1, 1, rgba((52, 84, 196), 255));
    let mut img = image::imageops::resize(
        &mesh,
        NW as u32,
        NH as u32,
        image::imageops::FilterType::CatmullRom,
    );

    // すりガラスカード
    let card = [64, 104, NW - 64, NH - 104];
    {
        let region_w = (card[2] - card[0]) as u32;
        let region_h = (card[3] - card[1]) as u32;
        let region =
            image::imageops::crop_imm(&img, card[0] as u32, card[1] as u32, region_w, region_h)
                .to_image();
        let mut region = blur(&region, 22.0);
        for px in region.pixels_mut() {
            // 白を薄く重ねる (α 58 の白でブレンド)
            for ch in px.0.iter_mut().take(3) {
                *ch = ((*ch as u32 * (255 - 58) + 255 * 58) / 255) as u8;
            }
        }
        let mask = rounded_mask(region_w, region_h, 38);
        paste_masked(&mut img, &region, card[0], card[1], &mask);
    }
    rounded_rect(
        &mut img,
        card[0],
        card[1],
        card[2],
        card[3],
        38,
        None,
        Some((rgba((255, 255, 255), 190), 2)),
    );

    // カード内左上: 丸アバター + 名前 + @ID
    let av_size = 92u32;
    let (ax, ay) = (card[0] + 52, card[1] + 46);
    let av = circle_avatar(avatar_bytes, av_size);
    paste_alpha(&mut img, &av, ax, ay);
    let disp_name = truncate_units(chain, &shown, 34, 760.0, true);
    draw_name_units(
        &mut img,
        (ax + av_size as i32 + 26) as f32,
        (ay + 4) as f32,
        Anchor::La,
        &disp_name,
        chain,
        34,
        rgba((255, 255, 255), 255),
        1,
    );
    if !user.is_empty() {
        draw_name_units(
            &mut img,
            (ax + av_size as i32 + 26) as f32,
            (ay + 52) as f32,
            Anchor::La,
            &format!("@{user}"),
            chain,
            23,
            rgba((235, 238, 250), 255),
            0,
        );
    }

    // 本文: 白・太字 (グラス風の折り返し)
    let body_x = card[0] + 52;
    let body_w = (card[2] - card[0] - 104) as f64;
    let body_top = card[1] + 196;
    let body_h = (card[3] - card[1] - 196 - 44) as f64;
    let mut size: i64 = 54;
    let lines = loop {
        let metrics = chain.metrics(size);
        let lines = text::glass_wrap(&body, body_w, &metrics);
        let lh = (size as f64 * 1.42) as i64;
        if lines.len() as i64 * lh <= body_h as i64 || size <= 24 {
            break lines;
        }
        size -= 2;
    };
    let lh = (size as f64 * 1.42) as i64;
    let max_lines = ((body_h as i64) / lh).max(1) as usize;
    let mut ty: i64 = body_top as i64;
    for line in lines.iter().take(max_lines) {
        draw_units_line(
            &mut img,
            body_x as f32,
            ty as f32,
            line,
            chain,
            size,
            rgba((255, 255, 255), 255),
            1,
        );
        ty += lh;
    }
    save_png(&img)
}

#[cfg(test)]
mod tests {
    use super::super::render_styles::StyleFonts;
    use super::*;
    use crate::shared::image::TextFont;
    use std::sync::Arc;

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
    fn card_renderers_produce_png() {
        let Some(fonts) = test_fonts() else {
            return;
        };
        let cases: Vec<Vec<u8>> = vec![
            render_card(
                None,
                "Card style text",
                "Alice",
                "alice",
                &fonts,
                "2026.12.04",
            ),
            render_neon(None, "Neon style text", "Alice", "alice", &fonts),
            render_dark(None, "Dark style text", "Alice", "alice", &fonts),
            render_pop(None, "Pop style text", "Alice", "alice", &fonts),
            render_pastel(None, "Pastel style text", "Alice", "alice", &fonts),
            render_ticket(
                None,
                "Ticket style text",
                "Alice",
                "alice",
                &fonts,
                "2026.12.04",
            ),
            render_note(None, "Note style text", "Alice", "alice", &fonts),
            render_glass(None, "Glass style text", "Alice", "alice", &fonts),
        ];
        for png in &cases {
            assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
            let img = image::load_from_memory(png).unwrap();
            assert_eq!((img.width(), img.height()), (1200, 675));
        }
    }
}
