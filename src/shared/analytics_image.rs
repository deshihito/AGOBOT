//! サーバー分析・人物分析の画像レンダラ（白基調）。
//! 元: core/support/server_analytics/render.py と
//! core/support/person_analysis/render.py。
//!
//! Python 版との差分:
//! - 絵文字キーは Noto Color Emoji のカラー字形で貼る代わりに通常
//!   フォントのテキストで描く（ab_glyph はカラー絵文字を扱えない）。
//! - キャッシュキーは sha1(repr) ではなく DefaultHasher の16進表現
//!   （プロセス内キャッシュなので値の一致は不要）。

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Mutex;

use image::RgbaImage;

use super::image::{
    board_white as theme, darken, draw_filled_ellipse_box, draw_filled_polygon, draw_line,
    draw_rounded_rect, draw_text, fit_text, fmt_int, new_canvas, paste, rgba, tint, to_png_bytes,
    BoardCache, TextFont,
};
use super::leaderboard::{board_safe_name, card_rect, circle_avatar};
use crate::logic::support::server_analytics::{Date, Overview};

const ACCENT: (u8, u8, u8) = theme::DEFAULT_ACCENT;
const MARGIN: i32 = 28;
const BOARD_W: i32 = theme::BOARD_W as i32;
const WEEKDAY_LABELS: [&str; 7] = ["月", "火", "水", "木", "金", "土", "日"];

fn analytics_cache() -> &'static Mutex<BoardCache> {
    static CACHE: std::sync::OnceLock<Mutex<BoardCache>> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(BoardCache::new()))
}

fn hash_of(value: &impl Hash) -> String {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// Overview 1枚分の表示データ（名前は解決済みプレーンテキスト）。
#[derive(Debug, Clone)]
pub struct OverviewImage {
    pub server_name: String,
    pub member_count: Option<i64>,
    pub started_at: String,
    pub overview: Overview,
    pub top_user_names: HashMap<String, String>,
    pub top_reacted_names: HashMap<String, String>,
    pub top_mentioned_names: HashMap<String, String>,
}

/// Heatmap 1枚分の表示データ。
#[derive(Debug, Clone)]
pub struct HeatmapImage {
    pub server_name: String,
    pub started_at: String,
    pub period_start: String,
    pub period_end: String,
    pub matrix: Vec<Vec<i64>>,
}

fn period_text(start: Date, end: Date) -> String {
    format!(
        "{}/{} – {}/{}（直近14日）",
        start.month, start.day, end.month, end.day
    )
}

fn started_text(started_at: &str) -> String {
    if started_at.is_empty() {
        String::new()
    } else {
        let head: String = started_at.chars().take(10).collect();
        format!("収集開始 {head}")
    }
}

fn draw_header(
    img: &mut RgbaImage,
    font: &TextFont,
    title: &str,
    server_name: &str,
    subtexts: &[String],
) -> i32 {
    draw_text(
        img,
        MARGIN,
        22,
        title,
        font,
        34.0,
        rgba(darken(ACCENT, 0.8)),
    );
    let shown = fit_text(
        font,
        &board_safe_name(font, server_name, "サーバー"),
        40.0,
        (BOARD_W - MARGIN * 2) as f32,
    );
    draw_text(img, MARGIN, 64, &shown, font, 40.0, rgba(theme::INK));
    let sub = subtexts
        .iter()
        .filter(|text| !text.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(" · ");
    if !sub.is_empty() {
        draw_text(img, MARGIN, 116, &sub, font, 24.0, rgba(theme::MUTE));
    }
    draw_line(img, MARGIN, 148, BOARD_W - MARGIN, 148, rgba(ACCENT), 3);
    162
}

/// Overview 画像（render_overview_png）。
pub fn render_overview_png(font: &TextFont, data: &OverviewImage) -> Vec<u8> {
    let ov = &data.overview;
    let key = format!(
        "server_analytics_overview:{}",
        hash_of(&format!(
            "{:?}|{:?}|{:?}|{}|{}|{}|{}|{}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}",
            data.server_name,
            data.member_count,
            data.started_at,
            ov.total_messages,
            ov.active_users,
            ov.voice_seconds,
            ov.new_members,
            ov.recorded_days,
            ov.daily,
            ov.top_users,
            ov.top_emojis,
            ov.top_reacted,
            ov.top_mentioned,
            data.top_user_names,
            data.top_reacted_names,
            data.top_mentioned_names,
        ))
    );
    analytics_cache()
        .lock()
        .unwrap()
        .get_or_insert_with(key, || draw_overview(font, data))
}

fn draw_overview(font: &TextFont, data: &OverviewImage) -> Vec<u8> {
    let ov = &data.overview;
    let height = 162 + 108 + 24 + 46 + 190 + 24 + 600 + 46 + 30;
    let mut img = new_canvas(theme::BOARD_W, height as u32, theme::BG);
    let mut subtexts = vec![period_text(ov.start, ov.end)];
    if let Some(count) = data.member_count {
        subtexts.push(format!("メンバー {}人", fmt_int(count)));
    }
    subtexts.push(started_text(&data.started_at));
    let y = draw_header(&mut img, font, "サーバー分析", &data.server_name, &subtexts);
    if ov.recorded_days == 0 {
        draw_text(
            &mut img,
            MARGIN,
            y + 30,
            "まだデータがありません。収集 ON 以降の活動から記録されます。",
            font,
            28.0,
            rgba(theme::MUTE),
        );
        return to_png_bytes(&img);
    }
    let y = draw_snapshot(&mut img, font, ov, y);
    let y = draw_trend(&mut img, font, ov, y + 24);
    let y = draw_lists(&mut img, font, data, y + 24);
    if ov.recorded_days < 14 {
        draw_text(
            &mut img,
            MARGIN,
            y + 6,
            &format!("収集開始からの {} 日分を表示しています。", ov.recorded_days),
            font,
            22.0,
            rgba(theme::MUTE),
        );
    }
    to_png_bytes(&img)
}

fn draw_snapshot(img: &mut RgbaImage, font: &TextFont, ov: &Overview, y: i32) -> i32 {
    let band_h = 108;
    card_rect(
        img,
        MARGIN,
        y,
        BOARD_W - MARGIN,
        y + band_h,
        theme::CARD,
        16,
        Some(theme::CARD_BORDER),
    );
    let stats = [
        ("発言数", fmt_int(ov.total_messages)),
        ("アクティブユーザー", fmt_int(ov.active_users as i64)),
        (
            "VC 時間",
            format!("{:.1} h", ov.voice_seconds as f64 / 3600.0),
        ),
        ("新規参加", fmt_int(ov.new_members)),
    ];
    let col_w = (BOARD_W - MARGIN * 2) / 4;
    for (index, (label, value)) in stats.iter().enumerate() {
        let x0 = MARGIN + index as i32 * col_w;
        if index > 0 {
            draw_line(
                img,
                x0,
                y + 18,
                x0,
                y + band_h - 18,
                rgba(theme::CARD_BORDER),
                2,
            );
        }
        draw_text(img, x0 + 22, y + 14, label, font, 23.0, rgba(theme::MUTE));
        draw_text(img, x0 + 22, y + 48, value, font, 42.0, rgba(theme::INK));
    }
    y + band_h
}

fn draw_trend(img: &mut RgbaImage, font: &TextFont, ov: &Overview, y: i32) -> i32 {
    draw_text(
        img,
        MARGIN,
        y + 6,
        "日ごとの発言数",
        font,
        28.0,
        rgba(darken(ACCENT, 0.8)),
    );
    let y = y + 46;
    let chart_h = 190;
    let chart_x0 = MARGIN + 4;
    let chart_w = BOARD_W - MARGIN * 2 - 8;
    let baseline = y + chart_h - 28;
    let top = y + 6;
    let values: Vec<i64> = if ov.daily.is_empty() {
        vec![0]
    } else {
        ov.daily.iter().map(|(_, count)| *count).collect()
    };
    let peak = values.iter().copied().max().unwrap_or(0).max(1);
    draw_line(
        img,
        chart_x0,
        baseline,
        chart_x0 + chart_w,
        baseline,
        rgba(theme::CARD_BORDER),
        2,
    );
    let n = values.len();
    let mut points: Vec<(i32, i32)> = Vec::new();
    for (index, value) in values.iter().enumerate() {
        let x = if n > 1 {
            chart_x0 + (chart_w as f64 * index as f64 / (n - 1) as f64) as i32
        } else {
            chart_x0 + chart_w / 2
        };
        let yy = baseline - ((baseline - top) as f64 * *value as f64 / peak as f64) as i32;
        points.push((x, yy));
    }
    if points.len() > 1 {
        let mut polygon = points.clone();
        polygon.push((points[points.len() - 1].0, baseline));
        polygon.push((points[0].0, baseline));
        draw_filled_polygon(img, &polygon, rgba(tint(ACCENT, 0.22)));
        for pair in points.windows(2) {
            draw_line(
                img,
                pair[0].0,
                pair[0].1,
                pair[1].0,
                pair[1].1,
                rgba(darken(ACCENT, 0.85)),
                3,
            );
        }
    }
    for (x, yy) in &points {
        draw_filled_ellipse_box(
            img,
            x - 4,
            yy - 4,
            x + 4,
            yy + 4,
            rgba(darken(ACCENT, 0.85)),
        );
    }
    if let (Some((first_date, _)), Some((last_date, _))) = (ov.daily.first(), ov.daily.last()) {
        let first = format!("{}/{}", first_date.month, first_date.day);
        let last = format!("{}/{}", last_date.month, last_date.day);
        let peak_text = format!("最大 {}", fmt_int(peak));
        draw_text(
            img,
            chart_x0,
            baseline + 6,
            &first,
            font,
            20.0,
            rgba(theme::MUTE),
        );
        let last_w = font.text_width(&last, 20.0) as i32;
        draw_text(
            img,
            chart_x0 + chart_w - last_w,
            baseline + 6,
            &last,
            font,
            20.0,
            rgba(theme::MUTE),
        );
        let peak_w = font.text_width(&peak_text, 20.0) as i32;
        draw_text(
            img,
            chart_x0 + chart_w - peak_w,
            top - 24,
            &peak_text,
            font,
            20.0,
            rgba(theme::MUTE),
        );
    }
    y + chart_h
}

#[allow(clippy::too_many_arguments)]
fn draw_rank_list(
    img: &mut RgbaImage,
    font: &TextFont,
    x0: i32,
    y: i32,
    width: i32,
    title: &str,
    rows: &[(String, String)],
    emoji: bool,
) {
    draw_text(img, x0, y + 2, title, font, 26.0, rgba(darken(ACCENT, 0.8)));
    let y = y + 42;
    if rows.is_empty() {
        draw_text(
            img,
            x0 + 4,
            y + 8,
            "まだデータがありません",
            font,
            24.0,
            rgba(theme::MUTE),
        );
        return;
    }
    let row_h = 50;
    card_rect(
        img,
        x0,
        y,
        x0 + width,
        y + row_h * rows.len() as i32,
        theme::CARD,
        14,
        Some(theme::CARD_BORDER),
    );
    for (index, (name, count_text)) in rows.iter().enumerate() {
        let cy = y + index as i32 * row_h;
        if index > 0 {
            draw_line(
                img,
                x0 + 14,
                cy,
                x0 + width - 14,
                cy,
                rgba(theme::CARD_BORDER),
                1,
            );
        }
        let rank_text = format!("{}.", index + 1);
        draw_text(
            img,
            x0 + 16,
            cy + 12,
            &rank_text,
            font,
            24.0,
            rgba(theme::MUTE),
        );
        if emoji {
            // カラー絵文字フォントは使えないためテキストで描く。
            draw_text(img, x0 + 58, cy + 12, name, font, 26.0, rgba(theme::INK));
        } else {
            let shown = fit_text(font, name, 26.0, (width - 170) as f32);
            draw_text(img, x0 + 58, cy + 10, &shown, font, 26.0, rgba(theme::INK));
        }
        let count_w = font.text_width(count_text, 26.0) as i32;
        draw_text(
            img,
            x0 + width - 18 - count_w,
            cy + 10,
            count_text,
            font,
            26.0,
            rgba(theme::INK),
        );
    }
}

fn named_rows(
    font: &TextFont,
    pairs: &[(String, i64)],
    names: &HashMap<String, String>,
) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(uid, count)| {
            let fallback = fallback_name(uid);
            let name = names.get(uid).unwrap_or(&fallback);
            (board_safe_name(font, name, "不明"), fmt_int(*count))
        })
        .collect()
}

/// user_names.fallback_name 相当（末尾4桁ゼロ詰め）。
pub fn fallback_name(uid: &str) -> String {
    let tail: String = uid
        .chars()
        .rev()
        .take(4)
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    let padded = format!("{:0>4}", tail);
    format!("ユーザー(…{padded})")
}

fn draw_lists(img: &mut RgbaImage, font: &TextFont, data: &OverviewImage, y: i32) -> i32 {
    let ov = &data.overview;
    let col_w = (BOARD_W - MARGIN * 2 - 24) / 2;
    let left_x = MARGIN;
    let right_x = MARGIN + col_w + 24;
    draw_rank_list(
        img,
        font,
        left_x,
        y,
        col_w,
        "発言 Top",
        &named_rows(font, &ov.top_users, &data.top_user_names),
        false,
    );
    let emoji_rows: Vec<(String, String)> = ov
        .top_emojis
        .iter()
        .map(|(key, count)| (key.clone(), fmt_int(*count)))
        .collect();
    draw_rank_list(
        img,
        font,
        right_x,
        y,
        col_w,
        "よく使われた絵文字",
        &emoji_rows,
        true,
    );
    let y = y + 300;
    draw_rank_list(
        img,
        font,
        left_x,
        y,
        col_w,
        "リアクションを受けた",
        &named_rows(font, &ov.top_reacted, &data.top_reacted_names),
        false,
    );
    draw_rank_list(
        img,
        font,
        right_x,
        y,
        col_w,
        "メンションされた",
        &named_rows(font, &ov.top_mentioned, &data.top_mentioned_names),
        false,
    );
    y + 300
}

/// 0.0–1.0 を白→アクセントの5段階に落とす（_heat_color）。
fn heat_color(ratio: f64) -> (u8, u8, u8) {
    if ratio <= 0.0 {
        return (255, 255, 255);
    }
    let steps = [0.85, 0.62, 0.4, 0.18, 0.0];
    let index = ((ratio * 5.0) as i32).min(4);
    if index < 4 {
        tint(ACCENT, steps[index as usize])
    } else {
        ACCENT
    }
}

/// Heatmap 画像（render_heatmap_png）。
pub fn render_heatmap_png(font: &TextFont, data: &HeatmapImage) -> Vec<u8> {
    let key = format!(
        "server_analytics_heatmap:{}",
        hash_of(&(
            &data.server_name,
            &data.started_at,
            &data.period_start,
            &data.period_end,
            &data.matrix,
        ))
    );
    analytics_cache()
        .lock()
        .unwrap()
        .get_or_insert_with(key, || draw_heatmap(font, data))
}

fn draw_heatmap(font: &TextFont, data: &HeatmapImage) -> Vec<u8> {
    let grid_top = 196;
    let label_w = 44;
    let cell_w = (BOARD_W - MARGIN * 2 - label_w) / 24;
    let cell_h = 40;
    let grid_h = cell_h * 7;
    let height = grid_top + grid_h + 84 + MARGIN;
    let mut img = new_canvas(theme::BOARD_W, height as u32, theme::BG);
    let subtexts = vec![
        format!(
            "{} – {}（直近14日・JST）",
            data.period_start, data.period_end
        ),
        started_text(&data.started_at),
    ];
    draw_header(
        &mut img,
        font,
        "サーバー分析 ヒートマップ",
        &data.server_name,
        &subtexts,
    );
    let empty_row = vec![0i64; 24];
    let matrix: Vec<&Vec<i64>> = (0..7)
        .map(|i| data.matrix.get(i).unwrap_or(&empty_row))
        .collect();
    let peak = matrix
        .iter()
        .flat_map(|row| row.iter().copied())
        .max()
        .unwrap_or(0);
    let grid_x0 = MARGIN + label_w;
    for hour in (0..24).step_by(3) {
        let label = hour.to_string();
        let label_w_px = font.text_width(&label, 20.0);
        let x = grid_x0 + hour * cell_w + cell_w / 2;
        draw_text(
            &mut img,
            (x as f32 - label_w_px / 2.0).round() as i32,
            grid_top - 28,
            &label,
            font,
            20.0,
            rgba(theme::MUTE),
        );
    }
    for weekday in 0..7 {
        let cy = grid_top + weekday as i32 * cell_h;
        draw_text(
            &mut img,
            MARGIN + 6,
            cy + cell_h / 2 - 13,
            WEEKDAY_LABELS[weekday],
            font,
            24.0,
            rgba(theme::INK),
        );
        let row = matrix[weekday];
        for hour in 0..24 {
            let value = row.get(hour).copied().unwrap_or(0);
            let ratio = if peak > 0 {
                value as f64 / peak as f64
            } else {
                0.0
            };
            let x0 = grid_x0 + hour as i32 * cell_w;
            draw_rounded_rect(
                &mut img,
                x0 + 2,
                cy + 3,
                (cell_w - 3).max(0) as u32,
                (cell_h - 5).max(0) as u32,
                6,
                Some(rgba(heat_color(ratio))),
                Some(rgba(theme::CARD_BORDER)),
            );
        }
    }
    let legend_y = grid_top + grid_h + 30;
    draw_text(
        &mut img,
        grid_x0,
        legend_y,
        "Less",
        font,
        22.0,
        rgba(theme::MUTE),
    );
    let mut x = grid_x0 + font.text_width("Less", 22.0) as i32 + 12;
    for ratio in [0.0, 0.2, 0.45, 0.7, 1.0] {
        draw_rounded_rect(
            &mut img,
            x,
            legend_y + 1,
            27,
            23,
            5,
            Some(rgba(heat_color(ratio))),
            Some(rgba(theme::CARD_BORDER)),
        );
        x += 32;
    }
    draw_text(
        &mut img,
        x + 4,
        legend_y,
        "More",
        font,
        22.0,
        rgba(theme::MUTE),
    );
    if peak == 0 {
        draw_text(
            &mut img,
            grid_x0,
            legend_y + 40,
            "まだデータがありません。収集 ON 以降の活動から記録されます。",
            font,
            22.0,
            rgba(theme::MUTE),
        );
    }
    to_png_bytes(&img)
}

// ---------------------------------------------------------------------
// 人物分析カード（core/support/person_analysis/render.py）
// ---------------------------------------------------------------------

const SENT_COLOR: (u8, u8, u8) = (227, 119, 36);
const RECEIVED_COLOR: (u8, u8, u8) = (41, 128, 185);
const HEADER_H: i32 = 132;
const TILE_H: i32 = 116;
const TILE_GAP: i32 = 16;
const SECTION_TITLE_H: i32 = 46;
const HISTOGRAM_H: i32 = 168;
const PARTNER_ROW_H: i32 = 76;

/// よく絡む相手1行分。
#[derive(Debug, Clone)]
pub struct PartnerRow {
    pub name: String,
    pub user_id: Option<u64>,
    pub sent: i64,
    pub received: i64,
}

/// 人物カード1枚分の表示データ。
#[derive(Debug, Clone)]
pub struct PersonCard {
    pub name: String,
    pub username: String,
    pub user_id: Option<u64>,
    pub cluster_label: Option<String>,
    pub cluster_size: i64,
    pub received: i64,
    pub sent: i64,
    pub pagerank: f64,
    pub betweenness: Option<f64>,
    pub hours: Vec<i64>,
    pub peaks: Vec<i64>,
    pub partners: Vec<PartnerRow>,
    pub avatars: HashMap<u64, Option<Vec<u8>>>,
}

/// 人物カード画像（render_person_card_png）。
pub fn render_person_card_png(font: &TextFont, card: &PersonCard) -> Vec<u8> {
    let key = format!(
        "person_analysis:{}",
        hash_of(&(
            &card.name,
            &card.username,
            card.user_id,
            &card.cluster_label,
            card.cluster_size,
            card.received,
            card.sent,
            card.pagerank.to_bits(),
            card.betweenness.map(f64::to_bits),
            &card.hours,
            &card.peaks,
            card.partners
                .iter()
                .map(|p| (p.user_id, p.sent, p.received, p.name.clone()))
                .collect::<Vec<_>>(),
        ))
    );
    analytics_cache()
        .lock()
        .unwrap()
        .get_or_insert_with(key, || draw_person_card(font, card))
}

fn avatar_of(card: &PersonCard, user_id: Option<u64>) -> Option<&[u8]> {
    user_id
        .and_then(|id| card.avatars.get(&id))
        .and_then(|entry| entry.as_deref())
}

fn draw_person_card(font: &TextFont, card: &PersonCard) -> Vec<u8> {
    let partner_area = if card.partners.is_empty() {
        PARTNER_ROW_H
    } else {
        PARTNER_ROW_H * card.partners.len() as i32
    };
    let height = HEADER_H
        + TILE_H * 2
        + TILE_GAP
        + 24
        + SECTION_TITLE_H
        + 40
        + HISTOGRAM_H
        + SECTION_TITLE_H
        + partner_area
        + MARGIN;
    let mut img = new_canvas(theme::BOARD_W, height as u32, theme::BG);
    // ヘッダー
    let avatar = circle_avatar(
        font,
        card.user_id,
        &card.name,
        avatar_of(card, card.user_id),
        104,
    );
    paste(&mut img, &avatar, MARGIN, 16);
    let shown_name = fit_text(font, &card.name, 40.0, 560.0);
    draw_text(
        &mut img,
        MARGIN + 124,
        30,
        &shown_name,
        font,
        40.0,
        rgba(theme::INK),
    );
    let shown_username = fit_text(font, &format!("@{}", card.username), 26.0, 560.0);
    draw_text(
        &mut img,
        MARGIN + 124,
        82,
        &shown_username,
        font,
        26.0,
        rgba(theme::MUTE),
    );
    if let Some(label) = &card.cluster_label {
        let text = format!("{label}・{}人", card.cluster_size);
        let chip_w = font.text_width(&text, 26.0) as i32 + 36;
        let x1 = BOARD_W - MARGIN;
        let x0 = x1 - chip_w;
        draw_rounded_rect(
            &mut img,
            x0,
            44,
            chip_w.max(0) as u32,
            49,
            24,
            Some(rgba(tint(ACCENT, 0.14))),
            None,
        );
        draw_text(
            &mut img,
            x0 + 18,
            55,
            &text,
            font,
            26.0,
            rgba(darken(ACCENT, 0.75)),
        );
    }
    draw_line(
        &mut img,
        MARGIN,
        HEADER_H - 4,
        BOARD_W - MARGIN,
        HEADER_H - 4,
        rgba(ACCENT),
        3,
    );
    // 指標タイル 2×2
    let mut y = HEADER_H + 8;
    let tiles: [(String, String); 4] = [
        ("受け取った（全期間）".to_string(), fmt_int(card.received)),
        ("送った（全期間）".to_string(), fmt_int(card.sent)),
        (
            "PageRank（全期間）".to_string(),
            format!("{:.3}", card.pagerank),
        ),
        (
            "媒介中心性（全期間）".to_string(),
            match card.betweenness {
                Some(value) => format!("{value:.2}"),
                None => "—".to_string(),
            },
        ),
    ];
    let tile_w = (BOARD_W - MARGIN * 2 - TILE_GAP) / 2;
    for (index, (label, value)) in tiles.iter().enumerate() {
        let tx = MARGIN + (index % 2) as i32 * (tile_w + TILE_GAP);
        let ty = y + (index / 2) as i32 * (TILE_H + TILE_GAP);
        card_rect(
            &mut img,
            tx,
            ty,
            tx + tile_w,
            ty + TILE_H,
            theme::CARD,
            16,
            Some(theme::CARD_BORDER),
        );
        draw_text(
            &mut img,
            tx + 22,
            ty + 14,
            label,
            font,
            24.0,
            rgba(theme::MUTE),
        );
        draw_text(
            &mut img,
            tx + 22,
            ty + 50,
            value,
            font,
            46.0,
            rgba(theme::INK),
        );
    }
    y += TILE_H * 2 + TILE_GAP;
    // 活発な時間
    y = draw_hours(&mut img, font, card, y);
    // よく絡む相手
    draw_text(
        &mut img,
        MARGIN,
        y + 6,
        "よく絡む相手",
        font,
        28.0,
        rgba(darken(ACCENT, 0.8)),
    );
    y += SECTION_TITLE_H;
    if card.partners.is_empty() {
        draw_text(
            &mut img,
            MARGIN + 4,
            y + 16,
            "まだデータがありません",
            font,
            26.0,
            rgba(theme::MUTE),
        );
    } else {
        for partner in &card.partners {
            card_rect(
                &mut img,
                MARGIN,
                y + 4,
                BOARD_W - MARGIN,
                y + PARTNER_ROW_H - 8,
                theme::CARD,
                14,
                Some(theme::CARD_BORDER),
            );
            let avatar = circle_avatar(
                font,
                partner.user_id,
                &partner.name,
                avatar_of(card, partner.user_id),
                52,
            );
            paste(&mut img, &avatar, MARGIN + 14, y + (PARTNER_ROW_H - 52) / 2);
            let shown = fit_text(font, &partner.name, 30.0, 380.0);
            draw_text(
                &mut img,
                MARGIN + 80,
                y + PARTNER_ROW_H / 2 - 19,
                &shown,
                font,
                30.0,
                rgba(theme::INK),
            );
            let sent_text = format!("→ {} 送った", fmt_int(partner.sent));
            let received_text = format!("← {} 受けた", fmt_int(partner.received));
            let received_w = font.text_width(&received_text, 27.0) as i32;
            let sent_w = font.text_width(&sent_text, 27.0) as i32;
            let text_y = y + PARTNER_ROW_H / 2 - 17;
            let mut x = BOARD_W - MARGIN - 20 - received_w;
            draw_text(
                &mut img,
                x,
                text_y,
                &received_text,
                font,
                27.0,
                rgba(RECEIVED_COLOR),
            );
            x -= 18 + sent_w;
            draw_text(
                &mut img,
                x,
                text_y,
                &sent_text,
                font,
                27.0,
                rgba(SENT_COLOR),
            );
            y += PARTNER_ROW_H;
        }
    }
    to_png_bytes(&img)
}

fn draw_hours(img: &mut RgbaImage, font: &TextFont, card: &PersonCard, y: i32) -> i32 {
    draw_text(
        img,
        MARGIN,
        y + 6,
        "活発な時間（発言件数）",
        font,
        28.0,
        rgba(darken(ACCENT, 0.8)),
    );
    let y = y + SECTION_TITLE_H;
    if card.peaks.is_empty() {
        draw_text(
            img,
            MARGIN,
            y,
            "まだデータがありません",
            font,
            26.0,
            rgba(theme::MUTE),
        );
    } else {
        let text = card
            .peaks
            .iter()
            .map(|hour| format!("{hour}時"))
            .collect::<Vec<_>>()
            .join("・");
        draw_text(img, MARGIN, y, &text, font, 30.0, rgba(theme::INK));
    }
    let y = y + 40;
    let mut hist: Vec<i64> = card.hours.clone();
    hist.resize(24, 0);
    let peak_value = hist.iter().copied().max().unwrap_or(0);
    let chart_x0 = MARGIN + 4;
    let chart_w = BOARD_W - MARGIN * 2 - 8;
    let bar_area_h = HISTOGRAM_H - 34;
    let slot = chart_w as f64 / 24.0;
    let bar_w = ((slot * 0.58) as i32).max(6);
    let baseline = y + bar_area_h;
    draw_line(
        img,
        chart_x0,
        baseline,
        chart_x0 + chart_w,
        baseline,
        rgba(theme::CARD_BORDER),
        2,
    );
    if peak_value > 0 {
        for (hour, count) in hist.iter().enumerate() {
            if *count <= 0 {
                continue;
            }
            let bar_h = ((bar_area_h as f64 * *count as f64 / peak_value as f64) as i32).max(4);
            let x0 = (chart_x0 as f64 + hour as f64 * slot + (slot - bar_w as f64) / 2.0) as i32;
            let color = if card.peaks.contains(&(hour as i64)) {
                darken(ACCENT, 0.8)
            } else {
                ACCENT
            };
            let radius = (bar_w / 2).clamp(0, 5) as u32;
            draw_rounded_rect(
                img,
                x0,
                baseline - bar_h,
                bar_w.max(0) as u32,
                (bar_h + 1).max(0) as u32,
                radius,
                Some(rgba(color)),
                None,
            );
        }
    }
    for hour in [0i64, 6, 12, 18, 23] {
        let label = format!("{hour}時");
        let label_w = font.text_width(&label, 20.0);
        let center = chart_x0 as f64 + hour as f64 * slot + slot / 2.0;
        draw_text(
            img,
            (center - label_w as f64 / 2.0).round() as i32,
            baseline + 8,
            &label,
            font,
            20.0,
            rgba(theme::MUTE),
        );
    }
    baseline + 34
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::support::server_analytics::Date as ADate;

    fn test_font() -> Option<TextFont> {
        crate::features::game::board::load_board_font()
    }

    fn sample_overview() -> Overview {
        Overview {
            start: ADate {
                year: 2026,
                month: 11,
                day: 27,
            },
            end: ADate {
                year: 2026,
                month: 12,
                day: 10,
            },
            total_messages: 1234,
            active_users: 42,
            voice_seconds: 7200,
            new_members: 5,
            daily: vec![
                (
                    ADate {
                        year: 2026,
                        month: 12,
                        day: 9,
                    },
                    100,
                ),
                (
                    ADate {
                        year: 2026,
                        month: 12,
                        day: 10,
                    },
                    250,
                ),
            ],
            top_users: vec![("123456789".to_string(), 300)],
            top_emojis: vec![("🔥".to_string(), 88), (":party:".to_string(), 12)],
            top_reacted: vec![],
            top_mentioned: vec![("987654321".to_string(), 40)],
            recorded_days: 14,
        }
    }

    #[test]
    fn overview_and_heatmap_render_png() {
        let Some(font) = test_font() else {
            return; // フォントの無い環境では描画を検証できない
        };
        let data = OverviewImage {
            server_name: "テストサーバー".to_string(),
            member_count: Some(120),
            started_at: "2026-11-01T00:00:00+09:00".to_string(),
            overview: sample_overview(),
            top_user_names: HashMap::new(),
            top_reacted_names: HashMap::new(),
            top_mentioned_names: HashMap::new(),
        };
        let png = render_overview_png(&font, &data);
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let decoded = image::load_from_memory(&png).unwrap();
        assert_eq!(decoded.width(), 1000);
        assert_eq!(decoded.height(), 1230);
        let heat = HeatmapImage {
            server_name: "テストサーバー".to_string(),
            started_at: String::new(),
            period_start: "11/27".to_string(),
            period_end: "12/10".to_string(),
            matrix: vec![vec![3; 24]; 7],
        };
        let png = render_heatmap_png(&font, &heat);
        let decoded = image::load_from_memory(&png).unwrap();
        assert_eq!(decoded.height(), 196 + 280 + 84 + 28);
    }

    #[test]
    fn person_card_renders_png() {
        let Some(font) = test_font() else {
            return;
        };
        let card = PersonCard {
            name: "テスト太郎".to_string(),
            username: "taro".to_string(),
            user_id: Some(42),
            cluster_label: Some("常連組".to_string()),
            cluster_size: 7,
            received: 120,
            sent: 98,
            pagerank: 0.1234,
            betweenness: Some(0.05),
            hours: (0..24).map(|h| (h * 3) % 17).collect(),
            peaks: vec![20, 21],
            partners: vec![PartnerRow {
                name: "相手".to_string(),
                user_id: Some(7),
                sent: 12,
                received: 9,
            }],
            avatars: HashMap::new(),
        };
        let png = render_person_card_png(&font, &card);
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    }

    #[test]
    fn fallback_name_pads_tail() {
        assert_eq!(fallback_name("123456789"), "ユーザー(…6789)");
        assert_eq!(fallback_name("42"), "ユーザー(…0042)");
        assert_eq!(heat_color(0.0), (255, 255, 255));
        assert_eq!(heat_color(1.0), ACCENT);
    }
}
