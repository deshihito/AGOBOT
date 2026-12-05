//! リーダーボード共通の画像レンダラ（白基調テーマ）。
//! 元: core/leaderboard_image.py（render_leaderboard_png /
//! placeholder_avatar / circle_avatar / draw_bar / board_safe_name /
//! fetch_avatar_bytes）。
//!
//! Python 版との対応:
//! - 描画は render_cached 相当の LRU（プロセス全体で最大32件、
//!   image::BoardCache）で抑える。キーは入力のハッシュ。
//! - board_safe_name の _has_ink は「フォントに字形があるか」で近似
//!   する（PIL は実際に描いてインクを検査する）。
//! - テキスト計測は ab_glyph ベースのため、PIL と数ピクセルずれる
//!   ことがある（shared/image の既知の差分のとおり）。

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Mutex;

use ab_glyph::Font as _;
use image::{Rgba, RgbaImage};
use poise::serenity_prelude as serenity;
use serenity::UserId;
use unicode_normalization::UnicodeNormalization;

use super::http::{HttpRequest, HttpTransport, ReqwestTransport};
use super::image::{
    board_white as theme, darken, draw_filled_ellipse_box, draw_line, draw_rounded_rect, draw_text,
    fit_text, new_canvas, paste, resize_cover, rgba, to_png_bytes, BoardCache, TextFont,
};

/// ランキング1行分（leaderboard_image.BoardRow）。
#[derive(Debug, Clone, PartialEq)]
pub struct BoardRow {
    pub name: String,
    pub value: String,
    pub user_id: Option<u64>,
    pub sub: String,
    pub bar: Option<f64>,
}

impl BoardRow {
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        BoardRow {
            name: name.into(),
            value: value.into(),
            user_id: None,
            sub: String::new(),
            bar: None,
        }
    }

    pub fn with_user(mut self, user_id: u64) -> Self {
        self.user_id = Some(user_id);
        self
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

/// プレースホルダアバターの色（leaderboard_image._PLACEHOLDER_COLORS）。
const PLACEHOLDER_COLORS: [(u8, u8, u8); 8] = [
    (88, 101, 242),
    (235, 69, 158),
    (87, 178, 115),
    (250, 166, 26),
    (32, 167, 201),
    (155, 89, 182),
    (231, 76, 60),
    (52, 152, 219),
];

/// フォントに字形がある文字が1つでもあるか（_has_ink の近似）。
fn has_ink(font: &TextFont, text: &str) -> bool {
    text.chars()
        .any(|c| font.font().glyph_id(c) != ab_glyph::GlyphId(0))
}

/// 表示名を盤面で読める形にする（leaderboard_image.board_safe_name）。
/// 装飾英数字は NFKC で通常文字へ戻し、描けない名前は fallback へ替える。
pub fn board_safe_name(font: &TextFont, name: &str, fallback: &str) -> String {
    let folded: String = name.nfkc().collect::<String>().trim().to_string();
    if !folded.is_empty() && has_ink(font, &folded) {
        return folded;
    }
    fallback.to_string()
}

/// 頭文字プレースホルダアバター（leaderboard_image.placeholder_avatar）。
pub fn placeholder_avatar(
    font: &TextFont,
    user_id: Option<u64>,
    name: &str,
    size: u32,
) -> RgbaImage {
    let seed: i64 = match user_id {
        Some(id) => id as i64,
        None => name
            .chars()
            .enumerate()
            .map(|(i, c)| (i as i64 + 1) * c as i64)
            .sum(),
    };
    let color = PLACEHOLDER_COLORS[(seed.rem_euclid(8)) as usize];
    let mut img = new_canvas(size, size, color);
    let initial: String = name.trim().chars().take(1).collect();
    let initial = if initial.is_empty() {
        "?".to_string()
    } else {
        initial
    };
    let font_size = size as f32 * 0.52;
    let width = font.text_width(&initial, font_size);
    let height = font.line_height(font_size);
    draw_text(
        &mut img,
        ((size as f32 - width) / 2.0).round() as i32,
        ((size as f32 - height) / 2.0).round() as i32,
        &initial,
        font,
        font_size,
        Rgba([255, 255, 255, 255]),
    );
    img
}

/// 円形アバター（leaderboard_image.circle_avatar）。画像が読めない
/// 場合はプレースホルダに倒れる。
pub fn circle_avatar(
    font: &TextFont,
    user_id: Option<u64>,
    name: &str,
    avatar_bytes: Option<&[u8]>,
    size: u32,
) -> RgbaImage {
    let mut img = avatar_bytes
        .and_then(super::image::decode_image)
        .map(|decoded| resize_cover(&decoded, size, size))
        .unwrap_or_else(|| placeholder_avatar(font, user_id, name, size));
    // 円形マスク（PIL の ellipse (0, 0, size, size) 貼り付け相当）。
    let center = (size as f64 - 1.0) / 2.0;
    let radius = size as f64 / 2.0;
    for y in 0..size {
        for x in 0..size {
            let dx = (x as f64 - center) / radius;
            let dy = (y as f64 - center) / radius;
            if dx * dx + dy * dy > 1.0 {
                img.put_pixel(x, y, Rgba([0, 0, 0, 0]));
            }
        }
    }
    img
}

/// 進捗バー（leaderboard_image.draw_bar）。(x, y) から w×h（PIL の
/// [x, x+w] × [y, y+h] 両端含む）。
pub fn draw_bar(
    img: &mut RgbaImage,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    frac: f64,
    color: (u8, u8, u8),
) {
    let radius = (h / 2).max(0) as u32;
    draw_rounded_rect(
        img,
        x,
        y,
        (w + 1).max(0) as u32,
        (h + 1).max(0) as u32,
        radius,
        Some(rgba(theme::TRACK)),
        None,
    );
    let fw = (w as f64 * frac.clamp(0.0, 1.0)) as i32;
    if fw > 0 {
        draw_rounded_rect(
            img,
            x,
            y,
            (fw.max(h) + 1).max(0) as u32,
            (h + 1).max(0) as u32,
            radius,
            Some(rgba(color)),
            None,
        );
    }
}

/// カード矩形（影＋本体＋枠。leaderboard_image._card_rect）。
/// box は PIL 形式の (x0, y0, x1, y1)（両端含む）。
#[allow(clippy::too_many_arguments)]
pub fn card_rect(
    img: &mut RgbaImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    fill: (u8, u8, u8),
    radius: u32,
    border: Option<(u8, u8, u8)>,
) {
    let w = (x1 - x0 + 1).max(0) as u32;
    let h = (y1 - y0 + 1).max(0) as u32;
    draw_rounded_rect(
        img,
        x0,
        y0 + 3,
        w,
        h,
        radius,
        Some(rgba(theme::SHADOW)),
        None,
    );
    draw_rounded_rect(
        img,
        x0,
        y0,
        w,
        h,
        radius,
        Some(rgba(fill)),
        border.map(rgba),
    );
}

/// メダル（leaderboard_image._medal）。
fn draw_medal(img: &mut RgbaImage, font: &TextFont, cx: i32, cy: i32, r: i32, rank: usize) {
    let Some(color) = theme::MEDAL_FILLS.get(rank.wrapping_sub(1)).copied() else {
        return;
    };
    draw_filled_ellipse_box(img, cx - r, cy - r, cx + r, cy + r, rgba(color));
    let text = rank.to_string();
    let size = (r as f32 * 1.1) as i32;
    let width = font.text_width(&text, size as f32);
    let height = font.line_height(size as f32);
    draw_text(
        img,
        (cx as f32 - width / 2.0).round() as i32,
        (cy as f32 - height / 2.0).round() as i32,
        &text,
        font,
        size as f32,
        rgba(theme::MEDAL_INK),
    );
}

fn version_of(
    sections: &[(Option<String>, Vec<BoardRow>)],
    avatars: &HashMap<u64, Option<Vec<u8>>>,
) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for (title, rows) in sections {
        title.hash(&mut hasher);
        for row in rows {
            row.user_id.hash(&mut hasher);
            row.name.hash(&mut hasher);
            row.value.hash(&mut hasher);
            row.sub.hash(&mut hasher);
            row.bar.map(f64::to_bits).hash(&mut hasher);
            if let Some(Some(data)) = row.user_id.map(|id| avatars.get(&id)) {
                data.hash(&mut hasher);
            }
        }
    }
    hasher.finish()
}

fn leaderboard_cache() -> &'static Mutex<BoardCache> {
    static CACHE: std::sync::OnceLock<Mutex<BoardCache>> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(BoardCache::new()))
}

/// 白基調のリーダーボード画像を描く（leaderboard_image.
/// render_leaderboard_png）。sections は (見出し, 行) の列で、見出し
/// None は無題セクション。先頭セクションの先頭3行は podium=true の
/// とき表彰台として大きく描く。
#[allow(clippy::too_many_arguments)]
pub fn render_leaderboard_png(
    font: &TextFont,
    title: &str,
    sections: &[(Option<String>, Vec<BoardRow>)],
    accent: (u8, u8, u8),
    subtitle: &str,
    podium: bool,
    highlight_user_id: Option<u64>,
    avatars: &HashMap<u64, Option<Vec<u8>>>,
    empty_text: &str,
    cache_namespace: &str,
) -> Vec<u8> {
    let key = format!(
        "{}|{}|{}|{:?}|{}|{:?}|{:016x}",
        cache_namespace,
        title,
        subtitle,
        accent,
        podium,
        highlight_user_id,
        version_of(sections, avatars)
    );
    leaderboard_cache()
        .lock()
        .unwrap()
        .get_or_insert_with(key, || {
            draw_leaderboard(
                font,
                title,
                sections,
                accent,
                subtitle,
                podium,
                highlight_user_id,
                avatars,
                empty_text,
            )
        })
}

#[allow(clippy::too_many_arguments)]
fn draw_leaderboard(
    font: &TextFont,
    title: &str,
    sections: &[(Option<String>, Vec<BoardRow>)],
    accent: (u8, u8, u8),
    subtitle: &str,
    podium: bool,
    highlight_user_id: Option<u64>,
    avatars: &HashMap<u64, Option<Vec<u8>>>,
    empty_text: &str,
) -> Vec<u8> {
    let board_w = theme::BOARD_W as i32;
    let header_h = theme::HEADER_H as i32;
    let podium_h = theme::PODIUM_H as i32;
    let row_h = theme::ROW_H as i32;
    let section_h = theme::SECTION_H as i32;

    let total_rows: usize = sections.iter().map(|(_, rows)| rows.len()).sum();
    // (見出し, 表彰台行, 本体行) のレイアウトと高さ（Python 版の計算式）。
    let mut height = header_h + 16;
    let mut layout: Vec<(Option<String>, Vec<BoardRow>, Vec<BoardRow>)> = Vec::new();
    for (index, (sec_title, rows)) in sections.iter().enumerate() {
        let use_podium = podium && index == 0 && !rows.is_empty();
        let (podium_rows, body_rows) = if use_podium {
            let split = rows.len().min(3);
            (rows[..split].to_vec(), rows[split..].to_vec())
        } else {
            (Vec::new(), rows.clone())
        };
        if sec_title.is_some() {
            height += section_h;
        }
        if use_podium {
            height += podium_h;
        }
        if total_rows > 0 {
            height += (body_rows.len().max(1) as i32) * row_h;
        }
        layout.push((sec_title.clone(), podium_rows, body_rows));
    }
    if total_rows == 0 {
        height = header_h + row_h + 16;
    }

    let mut img = new_canvas(theme::BOARD_W, height.max(0) as u32, theme::BG);
    // ヘッダー。
    draw_text(&mut img, 28, 16, title, font, 36.0, rgba(theme::INK));
    if !subtitle.is_empty() {
        let width = font.text_width(subtitle, 24.0);
        draw_text(
            &mut img,
            board_w - 28 - width.round() as i32,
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
        header_h - 6,
        board_w - 28,
        header_h - 6,
        rgba(accent),
        3,
    );

    let mut y = header_h;
    if total_rows == 0 {
        draw_text(
            &mut img,
            28,
            y + 26,
            empty_text,
            font,
            30.0,
            rgba(theme::MUTE),
        );
    }
    for (sec_title, podium_rows, body_rows) in &layout {
        if let Some(sec_title) = sec_title {
            draw_text(
                &mut img,
                28,
                y + 12,
                sec_title,
                font,
                28.0,
                rgba(darken(accent, 0.8)),
            );
            y += section_h;
        }
        if !podium_rows.is_empty() {
            draw_podium(
                &mut img,
                font,
                podium_rows,
                y,
                highlight_user_id,
                avatars,
                accent,
            );
            y += podium_h;
        }
        let rank_offset = podium_rows.len();
        for (i, row) in body_rows.iter().enumerate() {
            draw_row(
                &mut img,
                font,
                row,
                rank_offset + i + 1,
                y,
                highlight_user_id,
                avatars,
                accent,
            );
            y += row_h;
        }
    }
    to_png_bytes(&img)
}

#[allow(clippy::too_many_arguments)]
fn draw_podium(
    img: &mut RgbaImage,
    font: &TextFont,
    top_rows: &[BoardRow],
    y: i32,
    highlight_user_id: Option<u64>,
    avatars: &HashMap<u64, Option<Vec<u8>>>,
    accent: (u8, u8, u8),
) {
    let board_w = theme::BOARD_W as i32;
    let podium_h = theme::PODIUM_H as i32;
    // 1位を中央に大きく、2位を左、3位を右に置く。
    let slots = [
        (0usize, board_w / 2, 148i32),
        (1, 190, 116),
        (2, board_w - 190, 116),
    ];
    for (index, cx, size) in slots {
        let Some(row) = top_rows.get(index) else {
            continue;
        };
        let rank = index + 1;
        let x0 = cx - 150;
        let highlighted = highlight_user_id.is_some() && row.user_id == highlight_user_id;
        let fill = if highlighted {
            super::image::tint(accent, 0.12)
        } else {
            theme::CARD
        };
        let border = if highlighted {
            accent
        } else {
            theme::CARD_BORDER
        };
        card_rect(
            img,
            x0,
            y + 10,
            x0 + 300,
            y + podium_h - 12,
            fill,
            18,
            Some(border),
        );
        if let Some(medal_color) = theme::MEDAL_FILLS.get(rank - 1) {
            draw_rounded_rect(img, x0, y + 10, 301, 13, 6, Some(rgba(*medal_color)), None);
        }
        let avatar = circle_avatar(
            font,
            row.user_id,
            &row.name,
            row.user_id
                .and_then(|id| avatars.get(&id))
                .and_then(|data| data.as_deref()),
            size as u32,
        );
        paste(img, &avatar, cx - size / 2, y + 20);
        draw_medal(img, font, cx + size / 2 - 6, y + 24, 24, rank);
        let shown = fit_text(font, &row.name, 30.0, 270.0);
        let width = font.text_width(&shown, 30.0);
        draw_text(
            img,
            (cx as f32 - width / 2.0).round() as i32,
            y + 176,
            &shown,
            font,
            30.0,
            rgba(theme::INK),
        );
        let value = fit_text(font, &row.value, 25.0, 280.0);
        let width = font.text_width(&value, 25.0);
        draw_text(
            img,
            (cx as f32 - width / 2.0).round() as i32,
            y + 212,
            &value,
            font,
            25.0,
            rgba(darken(accent, 0.78)),
        );
        if !row.sub.is_empty() {
            let sub = fit_text(font, &row.sub, 21.0, 280.0);
            let width = font.text_width(&sub, 21.0);
            draw_text(
                img,
                (cx as f32 - width / 2.0).round() as i32,
                y + 242,
                &sub,
                font,
                21.0,
                rgba(theme::MUTE),
            );
        }
        if let Some(bar) = row.bar {
            draw_bar(img, cx - 110, y + podium_h - 24, 220, 10, bar, accent);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_row(
    img: &mut RgbaImage,
    font: &TextFont,
    row: &BoardRow,
    rank: usize,
    y: i32,
    highlight_user_id: Option<u64>,
    avatars: &HashMap<u64, Option<Vec<u8>>>,
    accent: (u8, u8, u8),
) {
    let board_w = theme::BOARD_W as i32;
    let row_h = theme::ROW_H as i32;
    let highlighted = highlight_user_id.is_some() && row.user_id == highlight_user_id;
    let fill = if highlighted {
        super::image::tint(accent, 0.12)
    } else {
        theme::CARD
    };
    let border = if highlighted {
        accent
    } else {
        theme::CARD_BORDER
    };
    card_rect(
        img,
        16,
        y + 6,
        board_w - 16,
        y + row_h - 6,
        fill,
        14,
        Some(border),
    );
    let rank_color = theme::RANK_INKS
        .get(rank.wrapping_sub(1))
        .copied()
        .unwrap_or(theme::MUTE);
    draw_text(
        img,
        30,
        y + row_h / 2 - 20,
        &format!("#{rank}"),
        font,
        34.0,
        rgba(rank_color),
    );
    let avatar = circle_avatar(
        font,
        row.user_id,
        &row.name,
        row.user_id
            .and_then(|id| avatars.get(&id))
            .and_then(|data| data.as_deref()),
        64,
    );
    paste(img, &avatar, 118, y + (row_h - 64) / 2);
    let shown = fit_text(font, &row.name, 32.0, 400.0);
    draw_text(img, 200, y + 14, &shown, font, 32.0, rgba(theme::INK));
    if let Some(bar) = row.bar {
        draw_bar(img, 200, y + row_h - 30, 400, 12, bar, accent);
    }
    let value = fit_text(font, &row.value, 32.0, 330.0);
    let value_y = if !row.sub.is_empty() || row.bar.is_some() {
        y + 12
    } else {
        y + (row_h - 40) / 2
    };
    super::image::draw_text_right(
        img,
        board_w - 30,
        value_y,
        &value,
        font,
        32.0,
        rgba(theme::INK),
    );
    if !row.sub.is_empty() {
        let sub = fit_text(font, &row.sub, 26.0, 330.0);
        super::image::draw_text_right(
            img,
            board_w - 30,
            y + 52,
            &sub,
            font,
            26.0,
            rgba(theme::MUTE),
        );
    }
}

/// アバター画像を取得する（leaderboard_image.fetch_avatar_bytes）。
/// キャッシュ→ユーザー取得の順で display_avatar（size=128）を読み、
/// 失敗は None（=プレースホルダ表示）。取得は先頭25件まで。
pub async fn fetch_avatar_bytes(
    http: &serenity::Context,
    user_ids: &[u64],
) -> HashMap<u64, Option<Vec<u8>>> {
    let mut result = HashMap::new();
    let transport = ReqwestTransport;
    for &user_id in user_ids.iter().take(25) {
        let id = UserId::new(user_id);
        // キャッシュからは face の URL 文字列だけを取り出す
        // （CacheRef ガードを await 跨ぎで保持すると future が
        // non-Send になるため、ガードはこの式の中で落とす）。
        let cached_url = http.cache.user(id).map(|user| user.face());
        let url = match cached_url {
            Some(url) => Some(url),
            None => id.to_user(http).await.ok().map(|user| user.face()),
        };
        let mut data = None;
        if let Some(url) = url {
            let request = HttpRequest::get(url).timeout(std::time::Duration::from_secs(10));
            if let Ok(response) = transport.request(request).await {
                if response.status == 200 && !response.body.is_empty() {
                    data = Some(response.body);
                }
            }
        }
        result.insert(user_id, data);
    }
    result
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
    fn placeholder_avatar_uses_seed_color() {
        let Some(font) = test_font() else { return };
        let img = placeholder_avatar(&font, Some(8), "abc", 64);
        // seed 8 → 色表の先頭 (88, 101, 242) が隅に残る。
        assert_eq!(*img.get_pixel(2, 2), rgba(PLACEHOLDER_COLORS[0]));
        assert_eq!((img.width(), img.height()), (64, 64));
    }

    #[test]
    fn circle_avatar_masks_corners() {
        let Some(font) = test_font() else { return };
        let img = circle_avatar(&font, Some(1), "x", None, 64);
        assert_eq!(img.get_pixel(0, 0).0[3], 0);
        assert_ne!(img.get_pixel(32, 32).0[3], 0);
    }

    #[test]
    fn leaderboard_renders_expected_height() {
        let Some(font) = test_font() else { return };
        let rows: Vec<BoardRow> = (1..=5)
            .map(|i| {
                BoardRow::new(format!("user{i}"), format!("Lv.{i}"))
                    .with_user(i)
                    .with_sub("1,000 EXP")
                    .with_bar(0.5)
            })
            .collect();
        let png = render_leaderboard_png(
            &font,
            "EXPランキング｜総合",
            &[(None, rows)],
            (169, 112, 220),
            "サーバー内　1/1 ページ",
            true,
            None,
            &HashMap::new(),
            "まだEXPデータがありません。",
            "test-board",
        );
        let img = image::load_from_memory(&png).unwrap();
        // HEADER_H + PODIUM_H + 2行 * ROW_H + 16。
        assert_eq!(img.height(), 68 + 304 + 2 * 92 + 16);
        assert_eq!(img.width(), 1000);
    }

    #[test]
    fn leaderboard_empty_height() {
        let Some(font) = test_font() else { return };
        let png = render_leaderboard_png(
            &font,
            "空",
            &[(None, Vec::new())],
            theme::DEFAULT_ACCENT,
            "",
            true,
            None,
            &HashMap::new(),
            "まだ記録がありません。",
            "test-empty",
        );
        let img = image::load_from_memory(&png).unwrap();
        assert_eq!(img.height(), 68 + 92 + 16);
    }

    #[test]
    fn board_safe_name_falls_back_when_no_ink() {
        let Some(font) = test_font() else { return };
        assert_eq!(board_safe_name(&font, "  ", "fallback"), "fallback");
        assert_eq!(board_safe_name(&font, "abc", "fallback"), "abc");
    }
}
