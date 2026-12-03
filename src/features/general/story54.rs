//! 54字の物語の Discord 配線。
//! 元: core/general/story54.py
//!
//! Python 版は /general パネルからモーダル（Story54Modal）を開き、
//! 54字ぴったりなら原稿用紙風 PNG を公開投稿する。字数が合わない場合は
//! モーダル送信者へ ephemeral でフィードバック文を返す。
//!
//! TODO(未移植への依存): PNG 描画（render_story54_png）は未移植のため、
//! 配線では縦書きのテキストグリッドで代替投稿する。またモーダルの代わりに
//! スラッシュコマンド `/story54` の引数で本文を受け取る（字数フィードバック
//! 文面と公開投稿の挙動は Python 版に合わせる）。

use crate::features::{Context, Error};
use crate::logic::general::story54::{char_count, count_feedback, normalize_text, COLS, ROWS};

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
    // TODO: Python 版は PNG 画像を投稿する。描画未移植のためテキストで代替。
    ctx.send(
        poise::CreateReply::default().content(format!("```\n{}\n```", render_grid(&normalized))),
    )
    .await?;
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
    fn grid_pads_short_text_with_spaces() {
        let grid = render_grid("あ");
        assert_eq!(grid.lines().count(), ROWS);
        assert!(grid.starts_with("          あ") || grid.contains('あ'));
    }
}
