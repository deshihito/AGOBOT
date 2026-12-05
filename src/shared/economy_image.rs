//! 経済系パネル共通の画像レンダラ（白基調テーマ）。
//! 元: core/economy_image.py（render_panel_png /
//! render_market_chart_png）。
//!
//! Python 版との対応:
//! - 描画は render_cached 相当の LRU（プロセス全体で最大32件）で
//!   抑える。キーは入力のハッシュ。
//! - テキスト計測は ab_glyph ベースのため、PIL と数ピクセルずれる
//!   ことがある（shared/image の既知の差分のとおり）。

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Mutex;

use super::image::{
    board_white as theme, darken, draw_filled_rect_box, draw_line, draw_text, draw_text_right,
    fit_text, fmt_int, new_canvas, paste, rgba, tint, to_png_bytes, BoardCache, TextFont,
};
use super::leaderboard::{card_rect, circle_avatar, draw_bar};

/// ステータス/カタログの1行（economy_image.PanelRow）。
#[derive(Debug, Clone, PartialEq)]
pub struct PanelRow {
    pub label: String,
    pub value: String,
    pub sub: String,
    pub bar: Option<f64>,
}

impl PanelRow {
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        PanelRow {
            label: label.into(),
            value: value.into(),
            sub: String::new(),
            bar: None,
        }
    }

    pub fn with_sub(mut self, sub: impl Into<String>) -> Self {
        self.sub = sub.into();
        self
    }

    pub fn with_bar(mut self, bar: f64) -> Self {
        self.bar = Some(bar);
        self
    }
}

/// カード上部の大きな数値ブロック（economy_image.PanelHero）。
#[derive(Debug, Clone, PartialEq)]
pub struct PanelHero {
    pub label: String,
    pub value: String,
    pub sub: String,
    pub user_id: Option<u64>,
    pub name: String,
}

impl PanelHero {
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        PanelHero {
            label: label.into(),
            value: value.into(),
            sub: String::new(),
            user_id: None,
            name: String::new(),
        }
    }

    pub fn with_sub(mut self, sub: impl Into<String>) -> Self {
        self.sub = sub.into();
        self
    }

    pub fn with_user(mut self, user_id: u64, name: impl Into<String>) -> Self {
        self.user_id = Some(user_id);
        self.name = name.into();
        self
    }
}

/// パネル1セクション（見出し・行・列数）。
pub struct PanelSection {
    pub title: Option<String>,
    pub rows: Vec<PanelRow>,
    pub columns: usize,
}

impl PanelSection {
    pub fn new(title: Option<String>, rows: Vec<PanelRow>) -> Self {
        PanelSection {
            title,
            rows,
            columns: 1,
        }
    }

    pub fn with_columns(title: Option<String>, rows: Vec<PanelRow>, columns: usize) -> Self {
        PanelSection {
            title,
            rows,
            columns: columns.max(1),
        }
    }
}

const PANEL_W: i32 = 1000;
const HEADER_H: i32 = 68;
const SECTION_H: i32 = 52;
const HERO_H: i32 = 132;
const BANNER_H: i32 = 56;

const UP_COLOR: (u8, u8, u8) = (22, 163, 74);
const DOWN_COLOR: (u8, u8, u8) = (220, 38, 38);
const MA_COLOR: (u8, u8, u8) = (245, 158, 11);
const GRID: (u8, u8, u8) = (226, 230, 238);

/// 幅に収まるよう文字単位で折り返す（economy_image._wrap）。
pub fn wrap_text(
    font: &TextFont,
    text: &str,
    size: f32,
    max_w: f32,
    max_lines: usize,
) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut lines: Vec<String> = Vec::new();
    let mut start = 0usize;
    while start < chars.len() && lines.len() < max_lines {
        let rest: String = chars[start..].iter().collect();
        if font.text_width(&rest, size) <= max_w {
            lines.push(rest);
            start = chars.len();
            break;
        }
        let (mut lo, mut hi) = (0usize, chars.len() - start);
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            let candidate: String = chars[start..start + mid].iter().collect();
            if font.text_width(&candidate, size) <= max_w {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        if lo == 0 {
            lo = 1;
        }
        lines.push(chars[start..start + lo].iter().collect());
        start += lo;
    }
    if start < chars.len() && !lines.is_empty() {
        let last = lines.len() - 1;
        let merged = format!("{}…", lines[last]);
        lines[last] = fit_text(font, &merged, size, max_w);
    }
    lines
}

/// 行の高さ（economy_image._row_height）。
fn row_height(sub_lines: usize) -> i32 {
    78 + 30 * sub_lines as i32
}

fn panel_cache() -> &'static Mutex<BoardCache> {
    static CACHE: std::sync::OnceLock<Mutex<BoardCache>> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(BoardCache::new()))
}

fn hash_of(value: &impl Hash) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// 白基調のステータスカード/カタログ画像を描く
/// （economy_image.render_panel_png）。
#[allow(clippy::too_many_arguments)]
pub fn render_panel_png(
    font: &TextFont,
    title: &str,
    sections: &[PanelSection],
    accent: (u8, u8, u8),
    subtitle: &str,
    banner: &str,
    hero: Option<&PanelHero>,
    avatars: &HashMap<u64, Option<Vec<u8>>>,
    empty_text: &str,
    cache_namespace: &str,
) -> Vec<u8> {
    let mut hash_input = format!("{title}|{subtitle}|{banner}|{accent:?}");
    if let Some(hero) = hero {
        hash_input.push_str(&format!(
            "|H{}|{}|{}|{:?}|{}",
            hero.label, hero.value, hero.sub, hero.user_id, hero.name
        ));
        if let Some(Some(data)) = hero.user_id.map(|id| avatars.get(&id)) {
            hash_input.push_str(&format!("|{:016x}", hash_of(&data)));
        }
    }
    for section in sections {
        hash_input.push_str(&format!("|[{:?}|{}]", section.title, section.columns));
        for row in &section.rows {
            hash_input.push_str(&format!(
                "|{}|{}|{}|{:?}",
                row.label,
                row.value,
                row.sub,
                row.bar.map(f64::to_bits)
            ));
        }
    }
    let key = format!("{cache_namespace}|{:016x}", hash_of(&hash_input));
    panel_cache().lock().unwrap().get_or_insert_with(key, || {
        draw_panel(
            font, title, sections, accent, subtitle, banner, hero, avatars, empty_text,
        )
    })
}

/// 行ごとの (sub の折り返し行, 高さ) と総高さ。
fn layout_rows(
    font: &TextFont,
    rows: &[PanelRow],
    columns: usize,
    width: i32,
) -> (Vec<(Vec<String>, i32)>, i32) {
    let laid: Vec<(Vec<String>, i32)> = rows
        .iter()
        .map(|row| {
            let sub_lines = if row.sub.is_empty() {
                Vec::new()
            } else {
                wrap_text(font, &row.sub, 24.0, (width - 40) as f32, 3)
            };
            let height = row_height(sub_lines.len());
            (sub_lines, height)
        })
        .collect();
    let total = if columns <= 1 {
        laid.iter().map(|(_, h)| *h).sum()
    } else {
        laid.chunks(columns)
            .map(|chunk| chunk.iter().map(|(_, h)| *h).max().unwrap_or(0))
            .sum()
    };
    (laid, total)
}

#[allow(clippy::too_many_arguments)]
#[allow(clippy::type_complexity)]
fn draw_panel(
    font: &TextFont,
    title: &str,
    sections: &[PanelSection],
    accent: (u8, u8, u8),
    subtitle: &str,
    banner: &str,
    hero: Option<&PanelHero>,
    avatars: &HashMap<u64, Option<Vec<u8>>>,
    empty_text: &str,
) -> Vec<u8> {
    // 先にレイアウトを確定して高さを決める。
    let mut height = HEADER_H + 16;
    if !banner.is_empty() {
        height += BANNER_H;
    }
    if hero.is_some() {
        height += HERO_H;
    }
    let mut laid_sections: Vec<(&PanelSection, Vec<(Vec<String>, i32)>, i32)> = Vec::new();
    let mut total_rows = 0usize;
    for section in sections {
        let col_w = (PANEL_W - 32 - (section.columns as i32 - 1) * 16) / section.columns as i32;
        let (laid, rows_h) = layout_rows(font, &section.rows, section.columns, col_w);
        let mut sec_h = if section.title.is_some() {
            SECTION_H
        } else {
            0
        };
        if !section.rows.is_empty() {
            sec_h += rows_h;
        } else if section.title.is_some() {
            sec_h += row_height(0);
        }
        height += sec_h;
        total_rows += section.rows.len();
        laid_sections.push((section, laid, col_w));
    }
    if sections.is_empty() {
        height += row_height(0);
    }

    let mut img = new_canvas(PANEL_W as u32, height.max(0) as u32, theme::BG);
    draw_text(&mut img, 28, 16, title, font, 36.0, rgba(theme::INK));
    if !subtitle.is_empty() {
        draw_text_right(
            &mut img,
            PANEL_W - 28,
            24,
            subtitle,
            font,
            24.0,
            rgba(theme::MUTE),
        );
    }
    draw_line(
        &mut img,
        28,
        HEADER_H - 6,
        PANEL_W - 28,
        HEADER_H - 6,
        rgba(accent),
        3,
    );

    let mut y = HEADER_H;
    if !banner.is_empty() {
        card_rect(
            &mut img,
            16,
            y + 6,
            PANEL_W - 16,
            y + BANNER_H - 4,
            tint(accent, 0.12),
            12,
            Some(accent),
        );
        let shown = fit_text(font, banner, 27.0, (PANEL_W - 90) as f32);
        draw_text(
            &mut img,
            36,
            y + 14,
            &shown,
            font,
            27.0,
            rgba(darken(accent, 0.72)),
        );
        y += BANNER_H;
    }
    if let Some(hero) = hero {
        draw_hero(&mut img, font, hero, y, avatars, accent);
        y += HERO_H;
    }
    if total_rows == 0 && hero.is_none() && sections.is_empty() {
        draw_text(
            &mut img,
            28,
            y + 22,
            empty_text,
            font,
            28.0,
            rgba(theme::MUTE),
        );
    }
    for (section, laid, col_w) in &laid_sections {
        if let Some(sec_title) = &section.title {
            draw_text(
                &mut img,
                28,
                y + 12,
                sec_title,
                font,
                28.0,
                rgba(darken(accent, 0.8)),
            );
            y += SECTION_H;
        }
        if laid.is_empty() {
            if section.title.is_some() {
                draw_text(
                    &mut img,
                    28,
                    y + 18,
                    "（なし）",
                    font,
                    26.0,
                    rgba(theme::MUTE),
                );
                y += row_height(0);
            }
            continue;
        }
        if section.columns <= 1 {
            for (row, (sub_lines, row_h)) in section.rows.iter().zip(laid.iter()) {
                draw_row(&mut img, font, row, sub_lines, 16, y, *col_w, accent, false);
                y += row_h;
            }
        } else {
            let mut index = 0usize;
            while index < laid.len() {
                let chunk_end = (index + section.columns).min(laid.len());
                let chunk_h = laid[index..chunk_end]
                    .iter()
                    .map(|(_, h)| *h)
                    .max()
                    .unwrap_or(0);
                for (j, (row, (sub_lines, _h))) in section.rows[index..chunk_end]
                    .iter()
                    .zip(laid[index..chunk_end].iter())
                    .enumerate()
                {
                    draw_row(
                        &mut img,
                        font,
                        row,
                        sub_lines,
                        16 + j as i32 * (col_w + 16),
                        y,
                        *col_w,
                        accent,
                        true,
                    );
                }
                y += chunk_h;
                index = chunk_end;
            }
        }
    }
    to_png_bytes(&img)
}

fn draw_hero(
    img: &mut image::RgbaImage,
    font: &TextFont,
    hero: &PanelHero,
    y: i32,
    avatars: &HashMap<u64, Option<Vec<u8>>>,
    accent: (u8, u8, u8),
) {
    card_rect(
        img,
        16,
        y + 6,
        PANEL_W - 16,
        y + HERO_H - 6,
        theme::CARD,
        16,
        Some(theme::CARD_BORDER),
    );
    let mut x = 36;
    if hero.user_id.is_some() || !hero.name.is_empty() {
        let avatar = circle_avatar(
            font,
            hero.user_id,
            if hero.name.is_empty() {
                "?"
            } else {
                &hero.name
            },
            hero.user_id
                .and_then(|id| avatars.get(&id))
                .and_then(|data| data.as_deref()),
            88,
        );
        paste(img, &avatar, 36, y + (HERO_H - 88) / 2);
        x = 144;
        if !hero.name.is_empty() {
            let shown = fit_text(font, &hero.name, 28.0, 380.0);
            draw_text(img, x, y + 22, &shown, font, 28.0, rgba(theme::MUTE));
        }
    }
    draw_text(img, x, y + 56, &hero.label, font, 26.0, rgba(theme::MUTE));
    let value = fit_text(font, &hero.value, 52.0, (PANEL_W - x - 36) as f32);
    draw_text_right(
        img,
        PANEL_W - 36,
        y + 26,
        &value,
        font,
        52.0,
        rgba(theme::INK),
    );
    if !hero.sub.is_empty() {
        let sub = fit_text(font, &hero.sub, 24.0, (PANEL_W - x - 36) as f32);
        draw_text_right(
            img,
            PANEL_W - 36,
            y + 88,
            &sub,
            font,
            24.0,
            rgba(darken(accent, 0.78)),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_row(
    img: &mut image::RgbaImage,
    font: &TextFont,
    row: &PanelRow,
    sub_lines: &[String],
    x: i32,
    y: i32,
    w: i32,
    accent: (u8, u8, u8),
    compact: bool,
) {
    let row_h = row_height(sub_lines.len());
    card_rect(
        img,
        x,
        y + 5,
        x + w,
        y + row_h - 5,
        theme::CARD,
        12,
        Some(theme::CARD_BORDER),
    );
    let font_size = if compact { 27.0 } else { 29.0 };
    let mut value = String::new();
    let mut value_w = 0.0f32;
    if !row.value.is_empty() {
        value = fit_text(
            font,
            &row.value,
            font_size,
            (((w - 40) as f32 * 0.62) as i32).max(160) as f32,
        );
        value_w = font.text_width(&value, font_size);
    }
    let label_w = w
        - 40
        - if value.is_empty() {
            0
        } else {
            value_w.round() as i32 + 16
        };
    let shown = fit_text(font, &row.label, font_size, label_w.max(60) as f32);
    draw_text(
        img,
        x + 20,
        y + 14,
        &shown,
        font,
        font_size,
        rgba(theme::INK),
    );
    if !value.is_empty() {
        let vx = x + w - 20 - value_w.round() as i32;
        let vy = if !sub_lines.is_empty() || row.bar.is_some() {
            y + 14
        } else {
            y + (row_h - 38) / 2
        };
        let color = if compact {
            darken(accent, 0.72)
        } else {
            theme::INK
        };
        draw_text(img, vx, vy, &value, font, font_size, rgba(color));
    }
    for (i, line) in sub_lines.iter().enumerate() {
        draw_text(
            img,
            x + 20,
            y + 52 + i as i32 * 30,
            line,
            font,
            24.0,
            rgba(theme::MUTE),
        );
    }
    if let Some(bar) = row.bar {
        draw_bar(
            img,
            x + 20,
            y + row_h - 22,
            (w - 40).min(360),
            10,
            bar,
            accent,
        );
    }
}

// ============================================================
// 価格チャート
// ============================================================

/// OHLC バケット1本（economy_image の buckets の要素）。
#[derive(Debug, Clone, PartialEq)]
pub struct ChartBucket {
    /// 時刻ラベル（"HH:MM"）。
    pub time_label: String,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
}

/// チャートヘッダのステータス（表示専用の値）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChartStats {
    pub rate: Option<f64>,
    pub change_1h: Option<f64>,
    pub change_day: Option<f64>,
    pub supply: Option<i64>,
    pub circulating: Option<i64>,
}

/// Python の f"{value:,.{digits}f}" 相当（カンマ区切り＋小数）。
fn fmt_float_commas(value: f64, digits: usize) -> String {
    let negative = value < 0.0;
    let text = format!("{:.*}", digits, value.abs());
    let (int_part, frac_part) = match text.split_once('.') {
        Some((i, f)) => (i.to_string(), Some(f.to_string())),
        None => (text, None),
    };
    let mut grouped = String::new();
    for (i, c) in int_part.chars().enumerate() {
        if i > 0 && (int_part.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(c);
    }
    let mut out = if negative {
        "-".to_string()
    } else {
        String::new()
    };
    out.push_str(&grouped);
    if let Some(frac) = frac_part {
        out.push('.');
        out.push_str(&frac);
    }
    out
}

/// OHLC バケットと移動平均から白基調の価格チャートを描く
/// （economy_image.render_market_chart_png）。バケットが無ければ None。
pub fn render_market_chart_png(
    font: &TextFont,
    buckets: &[ChartBucket],
    ma: &[Option<f64>],
    token_name: &str,
    stats: &ChartStats,
    cache_namespace: &str,
) -> Option<Vec<u8>> {
    if buckets.is_empty() {
        return None;
    }
    let mut hash_input = token_name.to_string();
    for bucket in buckets {
        hash_input.push_str(&format!(
            "|{}|{}|{}|{}|{}",
            bucket.time_label, bucket.open, bucket.high, bucket.low, bucket.close
        ));
    }
    for value in ma {
        hash_input.push_str(&format!("|{value:?}"));
    }
    hash_input.push_str(&format!("|{stats:?}"));
    let key = format!("{cache_namespace}|{:016x}", hash_of(&hash_input));
    Some(
        panel_cache()
            .lock()
            .unwrap()
            .get_or_insert_with(key, || draw_chart(font, buckets, ma, token_name, stats)),
    )
}

fn draw_chart(
    font: &TextFont,
    buckets: &[ChartBucket],
    ma: &[Option<f64>],
    token_name: &str,
    stats: &ChartStats,
) -> Vec<u8> {
    let (width, height) = (1000i32, 640i32);
    let mut img = new_canvas(width as u32, height as u32, theme::BG);
    draw_text(
        &mut img,
        28,
        16,
        &format!("{token_name}市場"),
        font,
        34.0,
        rgba(theme::INK),
    );
    draw_line(&mut img, 28, 62, width - 28, 62, rgba((46, 204, 113)), 3);

    let y = 76;
    if let Some(rate) = stats.rate {
        let rate_text = format!("{} AGO", fmt_float_commas(rate, 2));
        draw_text(&mut img, 28, y, &rate_text, font, 44.0, rgba(theme::INK));
        let mut x = 28 + font.text_width(&rate_text, 44.0).round() as i32 + 28;
        for (label, change) in [("1時間", stats.change_1h), ("本日", stats.change_day)] {
            let Some(change) = change else { continue };
            let text = format!("{label} {:+.2}%", change * 100.0);
            let color = if change >= 0.0 { UP_COLOR } else { DOWN_COLOR };
            draw_text(&mut img, x, y + 12, &text, font, 28.0, rgba(color));
            x += font.text_width(&text, 28.0).round() as i32 + 24;
        }
    }
    let mut supply_parts = Vec::new();
    if let Some(supply) = stats.supply {
        supply_parts.push(format!("総供給量 {}", fmt_int(supply)));
    }
    if let Some(circulating) = stats.circulating {
        supply_parts.push(format!("流通量 {}", fmt_int(circulating)));
    }
    if !supply_parts.is_empty() {
        draw_text(
            &mut img,
            28,
            y + 58,
            &supply_parts.join("／"),
            font,
            24.0,
            rgba(theme::MUTE),
        );
    }

    let (plot_x0, plot_x1) = (28i32, width - 96);
    let (plot_y0, plot_y1) = (176i32, height - 56);
    card_rect(
        &mut img,
        16,
        plot_y0 - 12,
        width - 16,
        height - 40,
        theme::CARD,
        14,
        Some(theme::CARD_BORDER),
    );
    let mut hi = f64::MIN;
    let mut lo = f64::MAX;
    for bucket in buckets {
        hi = hi.max(bucket.high);
        lo = lo.min(bucket.low);
    }
    let mut pad = (hi - lo) * 0.08;
    if pad == 0.0 {
        pad = hi * 0.02;
    }
    if pad == 0.0 {
        pad = 1.0;
    }
    hi += pad;
    lo -= pad;
    let to_y = |v: f64| -> i32 {
        (plot_y1 as f64 - (v - lo) / (hi - lo) * (plot_y1 - plot_y0) as f64).round() as i32
    };

    for i in 0..5 {
        let v = lo + (hi - lo) * i as f64 / 4.0;
        let gy = to_y(v);
        draw_line(&mut img, plot_x0, gy, plot_x1, gy, rgba(GRID), 1);
        draw_text(
            &mut img,
            plot_x1 + 10,
            gy - 11,
            &fmt_float_commas(v, 1),
            font,
            21.0,
            rgba(theme::MUTE),
        );
    }

    let n = buckets.len();
    let step = (plot_x1 - plot_x0) as f64 / n.max(1) as f64;
    let body_w = ((step * 0.6) as i32).max(2);
    for (i, bucket) in buckets.iter().enumerate() {
        let cx = plot_x0 + (step * (i as f64 + 0.5)) as i32;
        let up = bucket.close >= bucket.open;
        let color = if up { UP_COLOR } else { DOWN_COLOR };
        draw_line(
            &mut img,
            cx,
            to_y(bucket.high),
            cx,
            to_y(bucket.low),
            rgba(color),
            2,
        );
        let y_top = to_y(bucket.open.max(bucket.close));
        let y_bot = to_y(bucket.open.min(bucket.close));
        draw_filled_rect_box(
            &mut img,
            cx - body_w / 2,
            y_top,
            cx + body_w / 2,
            y_bot.max(y_top + 2),
            rgba(color),
        );
    }
    let ma_points: Vec<(i32, i32)> = ma
        .iter()
        .enumerate()
        .filter_map(|(i, value)| {
            value.map(|v| (plot_x0 + (step * (i as f64 + 0.5)) as i32, to_y(v)))
        })
        .collect();
    if ma_points.len() >= 2 {
        for pair in ma_points.windows(2) {
            draw_line(
                &mut img,
                pair[0].0,
                pair[0].1,
                pair[1].0,
                pair[1].1,
                rgba(MA_COLOR),
                3,
            );
        }
    }
    let label_step = (n / 6).max(1);
    let mut i = 0usize;
    while i < n {
        let bucket = &buckets[i];
        if !bucket.time_label.is_empty() {
            let cx = plot_x0 + (step * (i as f64 + 0.5)) as i32;
            let width = font.text_width(&bucket.time_label, 21.0);
            draw_text(
                &mut img,
                (cx as f32 - width / 2.0).round() as i32,
                height - 32,
                &bucket.time_label,
                font,
                21.0,
                rgba(theme::MUTE),
            );
        }
        i += label_step;
    }
    to_png_bytes(&img)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn test_font() -> Option<TextFont> {
        if let Ok(path) = std::env::var("AGOBOT_TEST_FONT") {
            if let Some(font) = TextFont::load(Path::new(&path)) {
                return Some(font);
            }
        }
        TextFont::load_first(&[
            Path::new("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
            Path::new("font.ttf"),
        ])
    }

    #[test]
    fn fmt_float_commas_groups_and_decimals() {
        assert_eq!(fmt_float_commas(1234.5, 1), "1,234.5");
        assert_eq!(fmt_float_commas(100.0, 2), "100.00");
        assert_eq!(fmt_float_commas(-98765.432, 1), "-98,765.4");
        assert_eq!(fmt_float_commas(0.5, 2), "0.50");
    }

    #[test]
    fn panel_height_follows_layout() {
        let Some(font) = test_font() else { return };
        let sections = vec![PanelSection::new(
            None,
            vec![
                PanelRow::new("残高", "100 AGO"),
                PanelRow::new("工房", "2 台").with_sub("受け取り待ち 1 サイクル分"),
            ],
        )];
        let png = render_panel_png(
            &font,
            "マネーパネル",
            &sections,
            (217, 164, 32),
            "",
            "",
            None,
            &HashMap::new(),
            "データがありません。",
            "test-panel",
        );
        let img = image::load_from_memory(&png).unwrap();
        // HEADER_H + 16 + 78 + (78 + 30) = 270。
        assert_eq!(img.height(), 68 + 16 + 78 + 108);
        assert_eq!(img.width(), 1000);
    }

    #[test]
    fn chart_needs_buckets() {
        let Some(font) = test_font() else { return };
        assert!(render_market_chart_png(
            &font,
            &[],
            &[],
            "AGO",
            &ChartStats::default(),
            "test-chart"
        )
        .is_none());
        let buckets = vec![
            ChartBucket {
                time_label: "10:00".into(),
                open: 100.0,
                high: 110.0,
                low: 95.0,
                close: 105.0,
            },
            ChartBucket {
                time_label: "10:05".into(),
                open: 105.0,
                high: 108.0,
                low: 100.0,
                close: 102.0,
            },
        ];
        let png = render_market_chart_png(
            &font,
            &buckets,
            &[None, Some(103.0)],
            "AGO",
            &ChartStats {
                rate: Some(102.0),
                ..Default::default()
            },
            "test-chart",
        )
        .unwrap();
        let img = image::load_from_memory(&png).unwrap();
        assert_eq!((img.width(), img.height()), (1000, 640));
    }

    #[test]
    fn wrap_text_breaks_long_lines() {
        let Some(font) = test_font() else { return };
        let lines = wrap_text(&font, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", 24.0, 100.0, 3);
        assert!(lines.len() > 1);
        assert!(lines
            .iter()
            .all(|line| font.text_width(line, 24.0) <= 100.0));
    }
}
