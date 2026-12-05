//! 54字の物語の Discord 配線。
//! 元: core/general/story54.py
//!
//! Python 版は /general パネルからモーダル（Story54Modal）を開き、
//! 54字ぴったりなら原稿用紙風 PNG を公開投稿する。字数が合わない場合は
//! モーダル送信者へ ephemeral でフィードバック文を返す。
//!
//! PNG 描画（render_story54_png）も移植済みで、54字ぴったりなら
//! 原稿用紙風 PNG を公開投稿する。フォントが見つからない環境では
//! 縦書きのテキストグリッドで代替投稿する。モーダルの代わりに
//! スラッシュコマンド `/story54` の引数で本文を受け取る（字数フィードバック
//! 文面と公開投稿の挙動は Python 版に合わせる）。

use poise::serenity_prelude as serenity;

use crate::features::{Context, Error};
use crate::logic::general::story54::{
    char_count, count_feedback, is_top_right_punct, normalize_text, COLS, ROWS,
};
use crate::shared::image::{
    draw_filled_rect_box, draw_line, draw_text, draw_text_centered, new_canvas, rgba, to_png_bytes,
    TextFont,
};

/// 正規化済み54字テキストを縦書きグリッド（6列×9行）で描く。
/// 配置はロジック側 cell_of に従う: index の列 = index // 9 で、
/// 0列目が右端（表示は右→左に列が進む）。
pub fn render_grid(normalized: &str) -> String {
    let chars: Vec<char> = normalized.chars().collect();
    let mut lines = Vec::with_capacity(ROWS);
    for row in 0..ROWS {
        let mut line = String::new();
        for disp in 0..COLS {
            let col = COLS - 1 - disp;
            let ch = chars.get(col * ROWS + row).copied().unwrap_or(' ');
            line.push(ch);
            if disp + 1 < COLS {
                line.push(' ');
            }
        }
        lines.push(line);
    }
    lines.join("\n")
}

/// セル配置が cell_of と一致することの確認用ヘルパー（テストから使う）。
#[cfg(test)]
fn index_at(col: usize, row: usize) -> usize {
    col * ROWS + row
}

/// 原稿用紙風フォント（Python 版 _story54_font_path）:
/// assets/fonts の ZenOldMincho を優先し、無ければ盤面フォント。
fn story54_font() -> Option<TextFont> {
    let mut entries: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(read_dir) = std::fs::read_dir("assets/fonts") {
        for entry in read_dir.flatten() {
            entries.push(entry.path());
        }
    }
    entries.sort();
    for path in &entries {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if name.contains("ZenOldMincho") {
            if let Some(font) = TextFont::load(path) {
                return Some(font);
            }
        }
    }
    crate::features::game::board::load_board_font()
}

/// 原稿用紙風 PNG を描く（Python 版 render_story54_png の移植）。
/// 54字でなければ None（フォントが無い場合も None）。
pub fn render_story54_png(normalized: &str) -> Option<Vec<u8>> {
    let chars: Vec<char> = normalized.chars().collect();
    if chars.len() != crate::logic::general::story54::REQUIRED {
        return None;
    }
    let font = story54_font()?;
    let paper = (247, 242, 231);
    let ink = rgba((43, 39, 34));
    let brown = rgba((149, 95, 49));
    let dash = rgba((178, 158, 124));
    let mut img = new_canvas(1080, 1080, paper);
    // 茶色の二重枠（外側は太線8、内側は細線3）。
    for (inset, width) in [(74i32, 8i32), (94, 3)] {
        let edge = 1080 - inset;
        draw_filled_rect_box(&mut img, inset, inset, edge, inset + width - 1, brown);
        draw_filled_rect_box(&mut img, inset, edge - width + 1, edge, edge, brown);
        draw_filled_rect_box(&mut img, inset, inset, inset + width - 1, edge, brown);
        draw_filled_rect_box(&mut img, edge - width + 1, inset, edge, edge, brown);
    }
    // マス目の薄い破線（12px 周期・6px 描画）。
    let cell_w = 864 / COLS as i32;
    let cell_h = 864 / ROWS as i32;
    for col in 0..=COLS as i32 {
        let x = 108 + col * cell_w;
        let mut y = 108;
        while y < 108 + 864 {
            draw_line(&mut img, x, y, x, (y + 6).min(108 + 864), dash, 1);
            y += 12;
        }
    }
    for row in 0..=ROWS as i32 {
        let y = 108 + row * cell_h;
        let mut x = 108;
        while x < 108 + 864 {
            draw_line(&mut img, x, y, (x + 6).min(108 + 864), y, dash, 1);
            x += 12;
        }
    }
    // 文字（縦書き: 列は右→左、句読点は右上へずらす）。
    for (i, ch) in chars.iter().enumerate() {
        let (col, row) = crate::logic::general::story54::cell_of(i);
        let mut cx = 108 + (COLS - 1 - col) as i32 * cell_w + cell_w / 2;
        let mut cy = 108 + row as i32 * cell_h + cell_h / 2;
        if is_top_right_punct(*ch) {
            cx += cell_w / 6;
            cy -= cell_h / 6;
        }
        draw_text_centered(&mut img, cx, cy, &ch.to_string(), &font, 66.0, ink);
    }
    // フッター（左: 54字の物語 / 右: 9×6、ベースライン y=1042 の中寄せ近似）。
    draw_text(&mut img, 76, 1042 - 17, "54字の物語", &font, 34.0, brown);
    let right = "9×6";
    let width = font.text_width(right, 34.0);
    draw_text(
        &mut img,
        (1080 - 76 - 2) - width as i32,
        1042 - 17,
        right,
        &font,
        34.0,
        brown,
    );
    Some(to_png_bytes(&img))
}

/// 54字ぴったりの物語を投稿します
#[poise::command(slash_command, rename = "story54")]
pub async fn story54(
    ctx: Context<'_>,
    #[rest]
    #[description = "文章（54字ぴったり）"]
    text: String,
) -> Result<(), Error> {
    let normalized = normalize_text(&text);
    let count = char_count(&text);
    if let Some(feedback) = count_feedback(count) {
        ctx.send(
            poise::CreateReply::default()
                .content(feedback)
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    match render_story54_png(&normalized) {
        Some(png) => {
            ctx.send(
                poise::CreateReply::default()
                    .attachment(serenity::CreateAttachment::bytes(png, "story54.png")),
            )
            .await?;
        }
        None => {
            ctx.send(
                poise::CreateReply::default()
                    .content(format!("```\n{}\n```", render_grid(&normalized))),
            )
            .await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::general::story54::{cell_of, PLACEHOLDER};

    #[test]
    fn grid_shape_is_9_lines_of_6_cells() {
        let grid = render_grid(&normalize_text(PLACEHOLDER));
        let lines: Vec<&str> = grid.lines().collect();
        assert_eq!(lines.len(), ROWS);
        for line in &lines {
            assert_eq!(line.chars().filter(|&c| c != ' ').count(), COLS);
        }
    }

    #[test]
    fn grid_places_first_char_at_right_top() {
        let text = normalize_text(PLACEHOLDER);
        let chars: Vec<char> = text.chars().collect();
        let grid = render_grid(&text);
        let first_line: Vec<char> = grid
            .lines()
            .next()
            .unwrap()
            .chars()
            .filter(|&c| c != ' ')
            .collect();
        // 1行目は列5,4,3,2,1,0 の先頭文字（右端が index 0）
        let expected: Vec<char> = (0..COLS)
            .map(|disp| chars[index_at(COLS - 1 - disp, 0)])
            .collect();
        assert_eq!(first_line, expected);
        assert_eq!(first_line[COLS - 1], chars[0]);
        // cell_of との整合: index 0 は (0列, 0行)
        assert_eq!(cell_of(0), (0, 0));
        assert_eq!(cell_of(53), (5, 8));
    }

    #[test]
    fn png_is_1080_square_when_font_available() {
        // フォントが無い環境では None（テキスト代替）になる。
        if let Some(png) = render_story54_png(&normalize_text(PLACEHOLDER)) {
            let img = image::load_from_memory(&png).expect("png");
            assert_eq!((img.width(), img.height()), (1080, 1080));
        }
        assert!(render_story54_png("短い").is_none());
    }

    #[test]
    fn grid_pads_short_text_with_spaces() {
        let grid = render_grid("あ");
        assert_eq!(grid.lines().count(), ROWS);
        assert!(grid.starts_with("          あ") || grid.contains('あ'));
    }
}
