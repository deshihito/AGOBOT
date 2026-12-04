//! MIQ の会話系レンダラ (LINE風 / ペアハート / VS対決)。
//!
//! 元: core/general/miq/miq_line.py の render_miq_line_png /
//!     render_miq_pair_png / render_miq_versus_png。
//! 折り返し・原子化・メディア寸法・時刻文字列はロジック層
//! (logic::general::miq::line / text) を使う。
//!
//! Python 版との主な差分 (render.rs の差分に加えて):
//! - Unicode 絵文字はカラー描画できないため通常の単位として扱う
//!   (ロジック層の atoms では Text 単位になる)。
//! - ハート散布/スピード線の乱数列は Python と一致しない (分布は同一)。

use std::collections::HashMap;

use image::{Rgba, RgbaImage};
use rand::Rng;

use crate::logic::general::miq::line::{
    entry_atoms, fit_media, line_time_str, wrap_atoms, Atom, AtomMetrics, Segment, TimeInput,
};
use crate::logic::general::miq::text::{self, display_text, UnitMetrics};

use super::render::*;
use super::render_styles::{heart, StyleFonts};

const NW: i32 = NEW_W;
const NH: i32 = NEW_H;

/// 会話系レンダラへの1エントリ (配線層がメッセージから組み立てる)。
pub struct LineEntry {
    /// 表示名。
    pub name: String,
    /// @username (空なら表示しない)。
    pub username: String,
    /// 本文 (clean_content 済み)。
    pub text: String,
    /// 投稿時刻 (Unix 秒)。
    pub created_epoch: Option<i64>,
    /// アバター画像 (128px 取得・デコード済み)。None はプレースホルダ。
    pub avatar: Option<RgbaImage>,
    /// 左右判定用の著者キー。
    pub author_key: Option<u64>,
    /// テキスト/絵文字セグメント (リッチ表示用)。
    pub segments: Option<Vec<Segment>>,
    /// カスタム絵文字 ID → 画像。
    pub emoji_images: HashMap<u64, RgbaImage>,
    /// 添付画像 (デコード済み)。
    pub images: Vec<RgbaImage>,
    /// スタンプ画像 (デコード済み)。
    pub stickers: Vec<RgbaImage>,
}

impl LineEntry {
    fn avatar_or_placeholder(&self) -> RgbaImage {
        match &self.avatar {
            Some(img) => img.clone(),
            None => open_avatar(None),
        }
    }
}

/// wrap_atoms 用の原子メトリクス (カスタム絵文字はフォントサイズ幅)。
struct MediaMetrics<'a> {
    chain: &'a FontChain,
    size: i64,
}

impl AtomMetrics for MediaMetrics<'_> {
    fn atom_width(&self, atom: &Atom) -> f64 {
        match atom {
            Atom::Text(u) | Atom::UnicodeEmoji(u) => self.chain.metrics(self.size).unit_width(u),
            Atom::CustomEmoji(_) => self.size as f64,
            Atom::Newline => 0.0,
        }
    }
}

/// エントリの円形アバターを指定サイズで貼る。
fn paste_circle_avatar(img: &mut RgbaImage, entry: &LineEntry, x: i32, y: i32, size: u32) {
    let src = entry.avatar_or_placeholder();
    let av = fit_crop(&src, size, size);
    let mask = circle_mask(size);
    paste_masked(img, &av, x, y, &mask);
}

// ------------------------------------------------------------
// LINE風 (render_miq_line_png)
// ------------------------------------------------------------

enum BlockKind {
    BubbleRich(Vec<Vec<(Atom, f64)>>),
    BubblePlain(Vec<String>),
    Image(usize),
    Sticker(usize),
}

/// レイアウト結果: エントリごとの (ブロック列, エントリ高)。
type LaidOut = Vec<(Vec<Block>, i32)>;

struct Block {
    kind: BlockKind,
    w: i32,
    h: i32,
}

struct NormItem<'a> {
    entry: &'a LineEntry,
    name: String,
    right: bool,
    time: String,
}

pub fn render_line(entries: &[LineEntry], fonts: &StyleFonts) -> Vec<u8> {
    let chain = &fonts.main;
    let mut img = vertical_gradient(NW as u32, NH as u32, (215, 227, 242), (238, 243, 247));
    if entries.is_empty() {
        return save_png(&img);
    }

    let last = entries.last().unwrap();
    let last_key = last.author_key;
    let last_name = display_text(Some(&last.name));
    let items: Vec<NormItem> = entries
        .iter()
        .map(|entry| {
            let name = {
                let n = display_text(Some(&entry.name));
                if n.is_empty() {
                    "unknown".to_string()
                } else {
                    n
                }
            };
            let right = if entry.author_key.is_some() || last_key.is_some() {
                entry.author_key == last_key
            } else {
                display_text(Some(&entry.name)) == last_name
            };
            NormItem {
                entry,
                name,
                right,
                time: line_time_str(entry.created_epoch.map(TimeInput::Aware)),
            }
        })
        .collect();

    let green = rgba((131, 226, 79), 255);
    let ink = rgba((30, 35, 40), 255);
    let sub = rgba((95, 105, 118), 255);
    let max_text_w = 560.0 - 44.0;
    let block_gap = 10;

    // レイアウト: (item index, blocks, entry_h) の列と総高
    let layout = |font_size: i64, img_scale: f64| -> (LaidOut, i32) {
        let lh = (font_size as f64 * 1.34) as i64;
        let metrics = chain.metrics(font_size);
        let media_metrics = MediaMetrics {
            chain,
            size: font_size,
        };
        let primary_metrics = FontChain {
            fonts: chain.primary().cloned().into_iter().collect(),
        }
        .metrics(font_size);
        let mut total_h = 28;
        let mut laid = Vec::new();
        for item in &items {
            let entry = item.entry;
            let atoms = entry_atoms(entry.segments.as_deref(), &entry.text, &metrics);
            let has_text = atoms.iter().any(|a| *a != Atom::Newline);
            let rich = atoms
                .iter()
                .any(|a| matches!(a, Atom::CustomEmoji(_) | Atom::UnicodeEmoji(_)));
            let mut blocks: Vec<Block> = Vec::new();
            if has_text {
                if rich {
                    let wrapped = wrap_atoms(&atoms, max_text_w, &media_metrics);
                    let text_w = wrapped
                        .iter()
                        .map(|line| line.iter().map(|(_, w)| *w).sum::<f64>())
                        .fold(0.0f64, f64::max);
                    let bubble_w = ((text_w as i32) + 44).min((max_text_w + 44.0) as i32);
                    blocks.push(Block {
                        h: wrapped.len() as i32 * lh as i32 + 30,
                        w: bubble_w,
                        kind: BlockKind::BubbleRich(wrapped),
                    });
                } else {
                    let mut wrapped = text::wrap(&entry.text, max_text_w, &|s: &str| {
                        primary_metrics.text_width(s)
                    });
                    if wrapped.is_empty() {
                        wrapped.push(String::new());
                    }
                    let text_w = wrapped
                        .iter()
                        .map(|line| text::units_width(line, &primary_metrics))
                        .fold(0.0f64, f64::max);
                    blocks.push(Block {
                        h: wrapped.len() as i32 * lh as i32 + 30,
                        w: text_w as i32 + 44,
                        kind: BlockKind::BubblePlain(wrapped),
                    });
                }
            }
            for (i, media) in entry.images.iter().enumerate() {
                let (w, h) = fit_media(
                    media.width() as i64,
                    media.height() as i64,
                    420,
                    420,
                    img_scale,
                );
                blocks.push(Block {
                    kind: BlockKind::Image(i),
                    w: w as i32,
                    h: h as i32,
                });
            }
            for (i, media) in entry.stickers.iter().enumerate() {
                let (w, h) = fit_media(
                    media.width() as i64,
                    media.height() as i64,
                    280,
                    280,
                    img_scale,
                );
                blocks.push(Block {
                    kind: BlockKind::Sticker(i),
                    w: w as i32,
                    h: h as i32,
                });
            }
            if blocks.is_empty() {
                blocks.push(Block {
                    kind: BlockKind::BubblePlain(vec![String::new()]),
                    w: 44,
                    h: lh as i32 + 30,
                });
            }
            let entry_h = 26
                + blocks.iter().map(|b| b.h).sum::<i32>()
                + block_gap * (blocks.len() as i32 - 1);
            total_h += entry_h + 16;
            laid.push((blocks, entry_h));
        }
        (laid, total_h)
    };

    let mut chosen: Option<(LaidOut, i64)> = None;
    for fs in [36, 32, 28, 24, 20, 17] {
        for scale in [1.0, 0.75, 0.55, 0.4] {
            let (cand, total_h) = layout(fs, scale);
            if total_h <= NH - 12 {
                chosen = Some((cand, fs));
                break;
            }
        }
        if chosen.is_some() {
            break;
        }
    }
    let (laid, font_size) = match chosen {
        Some(c) => c,
        None => {
            let (laid, _) = layout(17, 0.4);
            (laid, 17)
        }
    };
    let lh = (font_size as f64 * 1.34) as i64;

    let avatar_size = 72;
    let mut y = 24;
    for (idx, item) in items.iter().enumerate() {
        let (blocks, entry_h) = &laid[idx];
        let entry = item.entry;
        let content_top = y + 26;
        let (av_x, content_right, content_left) = if item.right {
            let av_x = NW - 36 - avatar_size;
            (av_x, av_x - 16, 0)
        } else {
            (36, 0, 36 + avatar_size + 16)
        };
        if item.right {
            draw_name_units(
                &mut img,
                content_right as f32,
                y as f32,
                Anchor::Ra,
                &item.name,
                chain,
                22,
                sub,
                0,
            );
        } else {
            draw_name_units(
                &mut img,
                content_left as f32,
                y as f32,
                Anchor::La,
                &item.name,
                chain,
                22,
                sub,
                0,
            );
        }
        paste_circle_avatar(&mut img, entry, av_x, content_top, avatar_size as u32);

        let mut by = content_top;
        let mut last_geo: Option<(i32, i32, i32, i32)> = None;
        for block in blocks {
            let (bw, bh) = (block.w, block.h);
            let bx = if item.right {
                content_right - bw
            } else {
                content_left
            };
            match &block.kind {
                BlockKind::BubbleRich(lines) => {
                    rounded_rect(
                        &mut img,
                        bx,
                        by,
                        bx + bw,
                        by + bh,
                        18,
                        Some(if item.right {
                            green
                        } else {
                            rgba((255, 255, 255), 255)
                        }),
                        None,
                    );
                    let mut ty = by + 15;
                    for line_atoms in lines {
                        if !line_atoms.is_empty() {
                            draw_atoms_line(
                                &mut img,
                                entry,
                                (bx + 22) as f32,
                                ty as f32,
                                line_atoms,
                                font_size,
                                chain,
                                ink,
                            );
                        }
                        ty += lh as i32;
                    }
                }
                BlockKind::BubblePlain(lines) => {
                    rounded_rect(
                        &mut img,
                        bx,
                        by,
                        bx + bw,
                        by + bh,
                        18,
                        Some(if item.right {
                            green
                        } else {
                            rgba((255, 255, 255), 255)
                        }),
                        None,
                    );
                    let mut ty = by + 15;
                    for line in lines {
                        if !line.is_empty() {
                            draw_plain(
                                &mut img,
                                (bx + 22) as f32,
                                ty as f32,
                                "la",
                                line,
                                chain.primary(),
                                font_size,
                                ink,
                                0,
                            );
                        }
                        ty += lh as i32;
                    }
                }
                BlockKind::Image(i) => {
                    let media = &entry.images[*i];
                    let resized = image::imageops::resize(
                        media,
                        bw as u32,
                        bh as u32,
                        image::imageops::FilterType::Lanczos3,
                    );
                    let mask = rounded_mask(bw as u32, bh as u32, 16);
                    paste_masked(&mut img, &resized, bx, by, &mask);
                }
                BlockKind::Sticker(i) => {
                    let media = &entry.stickers[*i];
                    let resized = image::imageops::resize(
                        media,
                        bw as u32,
                        bh as u32,
                        image::imageops::FilterType::Lanczos3,
                    );
                    paste_alpha(&mut img, &resized, bx, by);
                }
            }
            last_geo = Some((bx, by, bw, bh));
            by += bh + block_gap;
        }
        if let Some((bx, byy, bw, bh)) = last_geo {
            if item.right {
                let meta_y = byy + bh - 40;
                draw_plain(
                    &mut img,
                    (bx - 10) as f32,
                    meta_y as f32,
                    "ra",
                    "既読",
                    chain.primary(),
                    17,
                    sub,
                    0,
                );
                draw_plain(
                    &mut img,
                    (bx - 10) as f32,
                    (meta_y + 20) as f32,
                    "ra",
                    &item.time,
                    chain.primary(),
                    17,
                    sub,
                    0,
                );
            } else {
                draw_plain(
                    &mut img,
                    (bx + bw + 10) as f32,
                    (byy + bh - 22) as f32,
                    "la",
                    &item.time,
                    chain.primary(),
                    17,
                    sub,
                    0,
                );
            }
        }
        y += entry_h + 16;
    }
    save_png(&img)
}

/// リッチ行 (原子列) を左揃えで描く (_miq_line_draw_atoms)。
#[allow(clippy::too_many_arguments)]
fn draw_atoms_line(
    img: &mut RgbaImage,
    entry: &LineEntry,
    x: f32,
    y: f32,
    line_atoms: &[(Atom, f64)],
    size: i64,
    chain: &FontChain,
    fill: Rgba<u8>,
) {
    let mut cx = x;
    for (atom, w) in line_atoms {
        if *w <= 0.0 {
            continue;
        }
        match atom {
            Atom::CustomEmoji(id) => {
                if let Some(em) = entry.emoji_images.get(id) {
                    let sq = image::imageops::resize(
                        em,
                        size as u32,
                        size as u32,
                        image::imageops::FilterType::Lanczos3,
                    );
                    paste_alpha(img, &sq, cx.round() as i32, y.round() as i32);
                }
                cx += *w as f32;
            }
            Atom::Text(u) | Atom::UnicodeEmoji(u) => {
                draw_unit(img, cx, y, u, *w, chain, size as f32, fill, 0);
                cx += *w as f32;
            }
            Atom::Newline => {}
        }
    }
}

// ------------------------------------------------------------
// ペアハート風 (render_miq_pair_png)
// ------------------------------------------------------------

fn pair_person(
    img: &mut RgbaImage,
    cx: i32,
    cy: i32,
    size: i32,
    entry: &LineEntry,
    chain: &FontChain,
) {
    let pink = rgba((219, 39, 119), 255);
    let sub = rgba((156, 110, 130), 255);
    fill_ellipse(
        img,
        (cx - size / 2 - 8) as f32,
        (cy - size / 2 - 8) as f32,
        (cx + size / 2 + 8) as f32,
        (cy + size / 2 + 8) as f32,
        rgba((255, 255, 255), 255),
    );
    paste_circle_avatar(img, entry, cx - size / 2, cy - size / 2, size as u32);
    let shown = {
        let n = display_text(Some(&entry.name));
        let n = if n.is_empty() {
            "unknown".to_string()
        } else {
            n
        };
        truncate_units(chain, &n, 30, 330.0, true)
    };
    draw_name_units(
        img,
        cx as f32,
        (cy + size / 2 + 18) as f32,
        Anchor::Ma,
        &shown,
        chain,
        30,
        pink,
        1,
    );
    let user = display_text(Some(&entry.username));
    if !user.is_empty() {
        draw_name_units(
            img,
            cx as f32,
            (cy + size / 2 + 58) as f32,
            Anchor::Ma,
            &format!("@{user}"),
            chain,
            21,
            sub,
            0,
        );
    }
}

fn pair_big_heart(img: &mut RgbaImage, cx: i32, cy: i32, size: i32) {
    // 白いグロー (大きめの白ハートをぼかして2回重ねる)
    let mut layer = RgbaImage::new(NW as u32, NH as u32);
    heart(
        &mut layer,
        cx as f32,
        cy as f32,
        size as f32 * 1.22,
        rgba((255, 255, 255), 235),
    );
    let glow = blur(&layer, 13.0);
    paste_alpha(img, &glow, 0, 0);
    paste_alpha(img, &glow, 0, 0);
    heart(
        img,
        cx as f32,
        cy as f32,
        size as f32,
        rgba((236, 64, 122), 255),
    );
    heart(
        img,
        cx as f32 - size as f32 * 0.16,
        cy as f32 - size as f32 * 0.14,
        size as f32 * 0.38,
        rgba((255, 255, 255), 255),
    );
}

fn pair_bubble(img: &mut RgbaImage, bx: [i32; 4], entry: &LineEntry, chain: &FontChain) {
    if entry.text.trim().is_empty() {
        return;
    }
    let ink = rgba((74, 34, 54), 255);
    rounded_rect(
        img,
        bx[0],
        bx[1],
        bx[2],
        bx[3],
        44,
        Some(rgba((255, 255, 255), 255)),
        None,
    );
    let (lines, lh, size) = fit_units(
        chain,
        &entry.text,
        (bx[2] - bx[0] - 76) as f64,
        (bx[3] - bx[1] - 30) as f64,
        34,
        16,
        1.34,
    );
    let cx = ((bx[0] + bx[2]) / 2) as f32;
    let mut ty = (bx[1] + bx[3]) / 2 - (lines.len() as i32 * lh as i32) / 2;
    for line in &lines {
        if !line.is_empty() {
            let joined: String = line.iter().map(|(u, _)| u.as_str()).collect();
            draw_centered(img, cx, ty as f32, &joined, chain, size, ink, 0);
        }
        ty += lh as i32;
    }
}

pub fn render_pair(entries: &[LineEntry], fonts: &StyleFonts) -> Vec<u8> {
    let chain = &fonts.main;
    let items: Vec<&LineEntry> = entries
        .iter()
        .rev()
        .take(2)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let mut img = vertical_gradient(NW as u32, NH as u32, (253, 221, 234), (247, 178, 205));

    // 小さなハートを散らす (本文から決定的に)
    {
        let seed_text: String = items.iter().map(|e| e.text.as_str()).collect();
        let mut rng = det_rng(&seed_text, "pair-hearts");
        let colors = [
            (244, 114, 182, 110),
            (249, 168, 212, 130),
            (236, 72, 153, 80),
            (255, 255, 255, 120),
        ];
        for _ in 0..30 {
            let hx = rng.gen_range(20..NW - 20);
            let hy = rng.gen_range(16..NH - 16);
            let hs = [13.0, 18.0, 24.0, 30.0][rng.gen_range(0..4)];
            let hc = colors[rng.gen_range(0..4)];
            heart(
                &mut img,
                hx as f32,
                hy as f32,
                hs,
                Rgba([hc.0, hc.1, hc.2, hc.3]),
            );
        }
    }

    if items.len() >= 2 {
        pair_person(&mut img, 300, 196, 190, items[0], chain);
        pair_person(&mut img, 900, 196, 190, items[1], chain);
        pair_big_heart(&mut img, 600, 208, 235);
        pair_bubble(&mut img, [56, 452, 566, 586], items[0], chain);
        pair_bubble(&mut img, [634, 452, 1144, 586], items[1], chain);
    } else if let Some(entry) = items.first() {
        pair_person(&mut img, 600, 190, 200, entry, chain);
        pair_big_heart(&mut img, 806, 118, 118);
        pair_bubble(&mut img, [250, 452, 950, 586], entry, chain);
    }
    save_png(&img)
}

// ------------------------------------------------------------
// VS対決風 (render_miq_versus_png)
// ------------------------------------------------------------

fn versus_avatar_square(img: &mut RgbaImage, x: i32, y: i32, size: i32, entry: Option<&LineEntry>) {
    match entry {
        None => {
            fill_rect(img, x, y, x + size, y + size, rgba((34, 38, 56), 255));
            let s = size as f32;
            fill_ellipse(
                img,
                x as f32 + s * 0.36,
                y as f32 + s * 0.18,
                x as f32 + s * 0.64,
                y as f32 + s * 0.46,
                rgba((86, 93, 120), 255),
            );
            fill_ellipse(
                img,
                x as f32 + s * 0.20,
                y as f32 + s * 0.58,
                x as f32 + s * 0.80,
                y as f32 + s * 1.02,
                rgba((86, 93, 120), 255),
            );
        }
        Some(entry) => {
            let src = entry.avatar_or_placeholder();
            let av = fit_crop(&src, size as u32, size as u32);
            paste_opaque(img, &av, x, y);
        }
    }
    outline_rect(img, x, y, x + size, y + size, rgba((10, 10, 12), 255), 7);
}

fn versus_name(
    img: &mut RgbaImage,
    x: i32,
    y: i32,
    entry: Option<&LineEntry>,
    right_align: bool,
    chain: &FontChain,
) {
    let anchor = if right_align { Anchor::Ra } else { Anchor::La };
    let sub = rgba((232, 236, 248), 255);
    let white = rgba((255, 255, 255), 255);
    match entry {
        None => {
            draw_name_units(img, x as f32, y as f32, anchor, "???", chain, 36, white, 1);
        }
        Some(entry) => {
            let shown = {
                let n = display_text(Some(&entry.name));
                let n = if n.is_empty() {
                    "unknown".to_string()
                } else {
                    n
                };
                truncate_units(chain, &n, 36, 330.0, true)
            };
            draw_name_units(img, x as f32, y as f32, anchor, &shown, chain, 36, white, 1);
            let user = display_text(Some(&entry.username));
            if !user.is_empty() {
                draw_name_units(
                    img,
                    x as f32,
                    (y + 48) as f32,
                    anchor,
                    &format!("@{user}"),
                    chain,
                    22,
                    sub,
                    0,
                );
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn versus_bubble(
    img: &mut RgbaImage,
    x0: i32,
    x1: i32,
    top: i32,
    max_bottom: i32,
    tail_x: i32,
    entry: Option<&LineEntry>,
    chain: &FontChain,
) {
    let Some(entry) = entry else {
        return;
    };
    if entry.text.trim().is_empty() {
        return;
    }
    let ink = rgba((30, 30, 34), 255);
    let max_w = (x1 - x0 - 56) as f64;
    let max_h = (max_bottom - top - 44) as f64;
    let (lines, lh, size) = fit_units(chain, &entry.text, max_w, max_h, 32, 15, 1.34);
    let bh = (max_bottom - top).min(lines.len() as i32 * lh as i32 + 44);
    fill_polygon(
        img,
        &[
            ((tail_x - 17) as f32, (top + 4) as f32),
            ((tail_x + 17) as f32, (top + 4) as f32),
            (tail_x as f32, (top - 26) as f32),
        ],
        rgba((255, 255, 255), 255),
    );
    rounded_rect(
        img,
        x0,
        top,
        x1,
        top + bh,
        26,
        Some(rgba((255, 255, 255), 255)),
        None,
    );
    let mut ty = top + (bh - lines.len() as i32 * lh as i32) / 2;
    for line in &lines {
        if !line.is_empty() {
            let joined: String = line.iter().map(|(u, _)| u.as_str()).collect();
            draw_plain(
                img,
                (x0 + 28) as f32,
                ty as f32,
                "la",
                &joined,
                chain.primary(),
                size,
                ink,
                0,
            );
        }
        ty += lh as i32;
    }
}

pub fn render_versus(entries: &[LineEntry], fonts: &StyleFonts) -> Vec<u8> {
    let chain = &fonts.main;
    let items: Vec<&LineEntry> = entries
        .iter()
        .rev()
        .take(2)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let mut img = rgb_img(NW as u32, NH as u32, (24, 78, 207));
    fill_rect(&mut img, 0, 0, NW / 2, NH, rgba((206, 34, 44), 255));

    // 中心から放射状のスピード線
    {
        let seed_text: String = items.iter().map(|e| e.text.as_str()).collect();
        let mut rng = det_rng(&seed_text, "versus-lines");
        let (cx, cy) = (NW / 2, NH / 2);
        for deg in (0..360).step_by(9) {
            let jitter = rng.gen_range(-3.5..3.5);
            let rad = (deg as f64 + jitter).to_radians();
            let r0 = rng.gen_range(120.0..210.0);
            let alpha = [22, 30, 40][rng.gen_range(0..3)];
            let width = [2, 3][rng.gen_range(0..2)];
            draw_line(
                &mut img,
                (cx as f64 + r0 * rad.cos()) as f32,
                (cy as f64 + r0 * rad.sin()) as f32,
                (cx as f64 + 900.0 * rad.cos()) as f32,
                (cy as f64 + 900.0 * rad.sin()) as f32,
                rgba((255, 255, 255), alpha),
                width,
            );
        }
    }

    // 中央の稲妻
    {
        let cx = NW / 2;
        let step = 84;
        let mut pts: Vec<(i32, i32)> = Vec::new();
        let mut i = 0;
        let mut yy = -20;
        while yy < NH + step {
            pts.push((cx + if i % 2 == 0 { -26 } else { 30 }, yy));
            i += 1;
            yy += step;
        }
        let mut bolt: Vec<(f32, f32)> = pts
            .iter()
            .map(|(x, y)| ((*x - 21) as f32, *y as f32))
            .collect();
        bolt.extend(pts.iter().rev().map(|(x, y)| ((*x + 21) as f32, *y as f32)));
        let mut glow_layer = RgbaImage::new(NW as u32, NH as u32);
        fill_polygon(&mut glow_layer, &bolt, rgba((255, 214, 0), 190));
        let glow = blur(&glow_layer, 16.0);
        paste_alpha(&mut img, &glow, 0, 0);
        fill_polygon(&mut img, &bolt, rgba((255, 208, 0), 255));
        outline_polygon(&mut img, &bolt, rgba((184, 134, 0), 255), 1);
    }

    let left = items.first().copied();
    let right = if items.len() >= 2 {
        items.get(1).copied()
    } else {
        None
    };

    if left.is_some() {
        versus_avatar_square(&mut img, 48, 48, 150, left);
        versus_name(&mut img, 224, 66, left, false, chain);
    }
    versus_avatar_square(&mut img, 1002, 48, 150, right);
    versus_name(&mut img, 976, 66, right, true, chain);

    versus_bubble(&mut img, 30, 545, 292, 618, 123, left, chain);
    versus_bubble(&mut img, 660, 1170, 392, 636, 1077, right, chain);

    // 「VS」 (暗い縁取り → 黄色本体)
    if let Some(font) = chain.primary() {
        draw_plain(
            &mut img,
            (NW / 2) as f32,
            (NH / 2 - 8) as f32,
            "mm",
            "VS",
            Some(font),
            148,
            rgba((12, 12, 14), 255),
            11,
        );
        draw_plain(
            &mut img,
            (NW / 2) as f32,
            (NH / 2 - 8) as f32,
            "mm",
            "VS",
            Some(font),
            148,
            rgba((255, 213, 0), 255),
            0,
        );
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

    fn entry(name: &str, text: &str, key: u64) -> LineEntry {
        LineEntry {
            name: name.to_string(),
            username: name.to_lowercase(),
            text: text.to_string(),
            created_epoch: Some(1_765_000_000),
            avatar: None,
            author_key: Some(key),
            segments: None,
            emoji_images: HashMap::new(),
            images: vec![],
            stickers: vec![],
        }
    }

    #[test]
    fn conversation_renderers_produce_png() {
        let Some(fonts) = test_fonts() else {
            return;
        };
        let entries = vec![
            entry("Alice", "Hello there", 1),
            entry("Bob", "Hi, this is a reply", 2),
        ];
        for png in [
            render_line(&entries, &fonts),
            render_pair(&entries, &fonts),
            render_versus(&entries, &fonts),
            render_line(&entries[..1], &fonts),
            render_pair(&entries[..1], &fonts),
            render_versus(&entries[..1], &fonts),
            render_line(&[], &fonts),
        ] {
            assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
            let img = image::load_from_memory(&png).unwrap();
            assert_eq!((img.width(), img.height()), (1200, 675));
        }
    }
}
