//! ノノグラムの Discord 配線。
//! 元: core/game/nonogram/cog.py
//!
//! Python 版は /game ハブから `start_recruit(interaction)` が呼ばれ、
//! サイズ選択（5x5 / 8x8）→盤面パネルでソロプレイする。ここでは
//! `/nonogram` スラッシュコマンドから同じ進行を行う。
//! 入力は X（横）セレクト→Y（縦）セレクト→操作ボタン（塗る／バツ／消す）。
//! クリアタイムは game_records にサイズ別で記録する。
//!
//! TODO(未移植への依存):
//! - 盤面画像は Python 版が PIL（board_image.render_nonogram）で描くのに対し、
//!   ここでは shared/image 基盤でマスとヒント数字を描画する
//!   （マス・ヒントの意味は同一）。
//! - パネルは Components V2 の代替として Embed＋セレクト/ボタンで送る。

use std::time::{Duration, Instant};

use image::RgbaImage;
use imageproc::drawing::{draw_filled_rect_mut, draw_hollow_rect_mut};
use imageproc::rect::Rect;
use poise::futures_util::{Stream, StreamExt};
use poise::serenity_prelude as serenity;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed, CreateMessage,
    CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption, Message,
};

use crate::features::{Context, Error};
use crate::logic::game::hub::records::format_timed_line;
use crate::logic::game::nonogram::{NonogramBoard, NonogramPuzzle, SIZES};
use crate::shared::image::{draw_text_centered, rgba, to_png_bytes, TextFont};

use super::board::{board_attachment, defer_update, edit_board_panel, load_board_font};
use super::lobby::respond_ephemeral;

pub const GAME_ID: &str = "nonogram";
const SIZE_SECONDS: u64 = 120;
const PANEL_SECONDS: u64 = 1800;
const BOARD_FILE: &str = "nonogram_board.png";
const CELL_LABEL: [&str; 3] = ["未定", "塗り", "バツ"];

// ---------------------------------------------------------------------------
// 盤面描画（元: board_image.render_nonogram。描画で代替）
// ---------------------------------------------------------------------------

/// 盤面 PNG。左に 行ヒント、上に列ヒント、マスは 塗り=濃色 / バツ=× / 未定=空白。
pub fn render_board(
    board: &NonogramBoard,
    selected: Option<(usize, usize)>,
    font: Option<&TextFont>,
) -> Vec<u8> {
    let n = board.n;
    let cell: u32 = 44;
    let row_head = board
        .puzzle
        .row_clues
        .iter()
        .map(|c| c.len())
        .max()
        .unwrap_or(0) as u32;
    let col_head = board
        .puzzle
        .col_clues
        .iter()
        .map(|c| c.len())
        .max()
        .unwrap_or(0) as u32;
    let width = (row_head + n as u32) * cell + 8;
    let height = (col_head + n as u32) * cell + 8;
    let mut img = RgbaImage::from_pixel(width, height, rgba((24, 26, 32)));
    let grid_line = rgba((90, 96, 110));
    let clue_color = rgba((200, 206, 220));
    if let Some(font) = font {
        let size = 24.0;
        for (r, clues) in board.puzzle.row_clues.iter().enumerate() {
            for (i, value) in clues.iter().enumerate() {
                let x = ((row_head as usize - clues.len() + i) as u32 * cell + cell / 2) as i32;
                let y = ((col_head as usize + r) as u32 * cell + cell / 2) as i32;
                draw_text_centered(&mut img, x, y, &value.to_string(), font, size, clue_color);
            }
        }
        for (c, clues) in board.puzzle.col_clues.iter().enumerate() {
            for (i, value) in clues.iter().enumerate() {
                let x = ((row_head as usize + c) as u32 * cell + cell / 2) as i32;
                let y = ((col_head as usize - clues.len() + i) as u32 * cell + cell / 2) as i32;
                draw_text_centered(&mut img, x, y, &value.to_string(), font, size, clue_color);
            }
        }
    }
    for (r, row) in board.grid.iter().enumerate() {
        for (c, &value) in row.iter().enumerate() {
            let x = (row_head as usize + c) as u32 * cell;
            let y = (col_head as usize + r) as u32 * cell;
            let rect = Rect::at(x as i32, y as i32).of_size(cell, cell);
            match value {
                1 => {
                    draw_filled_rect_mut(&mut img, rect, rgba((232, 234, 240)));
                }
                2 => {
                    draw_filled_rect_mut(&mut img, rect, rgba((40, 43, 52)));
                    if let Some(font) = font {
                        draw_text_centered(
                            &mut img,
                            (x + cell / 2) as i32,
                            (y + cell / 2) as i32,
                            "×",
                            font,
                            26.0,
                            rgba((220, 90, 90)),
                        );
                    }
                }
                _ => {
                    draw_filled_rect_mut(&mut img, rect, rgba((40, 43, 52)));
                }
            }
            draw_hollow_rect_mut(&mut img, rect, grid_line);
            if selected == Some((r, c)) {
                let inner = Rect::at(x as i32 + 2, y as i32 + 2).of_size(cell - 4, cell - 4);
                draw_hollow_rect_mut(&mut img, inner, rgba((224, 69, 46)));
            }
        }
    }
    to_png_bytes(&img)
}

// ---------------------------------------------------------------------------
// パネル状態
// ---------------------------------------------------------------------------

struct Panel {
    board: NonogramBoard,
    row: Option<usize>,
    col: Option<usize>,
    started_at: Instant,
    finished: bool,
    status: String,
}

impl Panel {
    fn selected(&self) -> Option<(usize, usize)> {
        match (self.row, self.col) {
            (Some(r), Some(c)) => Some((r, c)),
            _ => None,
        }
    }

    fn body(&self, owner: u64) -> String {
        let mut body = format!(
            "<@{owner}> の盤面です。X（横）→Y（縦）を選んでから、塗る／バツ／消すを押します。"
        );
        if let Some((r, c)) = self.selected() {
            body += &format!(
                "\n選択中: **X={}, Y={}**（現在: {}）",
                c + 1,
                r + 1,
                CELL_LABEL[self.board.grid[r][c] as usize]
            );
        }
        if !self.status.is_empty() {
            body += &format!("\n{}", self.status);
        }
        body
    }
}

fn panel_embed(owner: u64, panel: &Panel) -> CreateEmbed {
    CreateEmbed::new()
        .title(format!("🧩 ノノグラム（{}）", panel.board.puzzle.size_key))
        .description(panel.body(owner))
        .image(format!("attachment://{BOARD_FILE}"))
}

fn panel_components(panel: &Panel) -> Vec<CreateActionRow> {
    if panel.finished {
        return vec![];
    }
    let n = panel.board.n;
    let col_options: Vec<CreateSelectMenuOption> = (0..n)
        .map(|i| {
            let mut opt = CreateSelectMenuOption::new(format!("X={}", i + 1), i.to_string());
            if panel.col == Some(i) {
                opt = opt.default_selection(true);
            }
            opt
        })
        .collect();
    let row_options: Vec<CreateSelectMenuOption> = (0..n)
        .map(|i| {
            let mut opt = CreateSelectMenuOption::new(format!("Y={}", i + 1), i.to_string());
            if panel.row == Some(i) {
                opt = opt.default_selection(true);
            }
            opt
        })
        .collect();
    vec![
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                "nonogram:col",
                CreateSelectMenuKind::String {
                    options: col_options,
                },
            )
            .placeholder("X（横）: 列"),
        ),
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                "nonogram:row",
                CreateSelectMenuKind::String {
                    options: row_options,
                },
            )
            .placeholder("Y（縦）: 行"),
        ),
        CreateActionRow::Buttons(vec![
            CreateButton::new("nonogram:fill")
                .label("■ 塗る")
                .style(ButtonStyle::Primary),
            CreateButton::new("nonogram:cross")
                .label("× バツ")
                .style(ButtonStyle::Primary),
            CreateButton::new("nonogram:erase")
                .label("消す")
                .style(ButtonStyle::Primary),
        ]),
        CreateActionRow::Buttons(vec![
            CreateButton::new("nonogram:check")
                .label("完成判定")
                .style(ButtonStyle::Success),
            CreateButton::new("nonogram:giveup")
                .label("あきらめる")
                .style(ButtonStyle::Danger),
        ]),
    ]
}

// ---------------------------------------------------------------------------
// 進行
// ---------------------------------------------------------------------------

/// ノノグラムを進行します（元: Nonogram.start_recruit）
#[poise::command(slash_command, rename = "nonogram")]
pub async fn nonogram(ctx: Context<'_>) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let owner = ctx.author().id.get();
    let font = load_board_font();

    // サイズ選択（元: SizeView）
    let size_buttons: Vec<CreateButton> = SIZES
        .iter()
        .map(|key| {
            CreateButton::new(format!("nonogram:size:{key}"))
                .label(*key)
                .style(ButtonStyle::Primary)
        })
        .collect();
    let mut size_msg = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(
                    CreateEmbed::new()
                        .title("🧩 ノノグラム")
                        .description("サイズを選んでください。お題の絵はランダムです。"),
                )
                .components(vec![CreateActionRow::Buttons(size_buttons)]),
        )
        .await?;
    let size_key = {
        let mut stream = Box::pin(
            size_msg
                .await_component_interactions(&shard)
                .timeout(Duration::from_secs(SIZE_SECONDS))
                .stream(),
        );
        let mut picked = None;
        while let Some(interaction) = stream.next().await {
            if interaction.user.id.get() != owner {
                let _ = respond_ephemeral(http, &interaction, "これは他の人の盤面です。").await;
                continue;
            }
            if let Some(key) = interaction.data.custom_id.strip_prefix("nonogram:size:") {
                let _ = defer_update(http, &interaction).await;
                picked = Some(key.to_string());
                break;
            }
        }
        picked
    };
    let Some(size_key) = size_key else {
        return Ok(());
    };
    let mut rng = rand::rngs::StdRng::from_entropy();
    let Some(puzzle) = NonogramPuzzle::pick(&size_key, &mut rng) else {
        return Ok(());
    };
    let mut panel = Panel {
        board: NonogramBoard::new(puzzle),
        row: None,
        col: None,
        started_at: Instant::now(),
        finished: false,
        status: String::new(),
    };
    edit_board_panel(
        http,
        &mut size_msg,
        panel_embed(owner, &panel),
        panel_components(&panel),
        Some(board_attachment(
            render_board(&panel.board, None, font.as_ref()),
            BOARD_FILE,
        )),
    )
    .await?;
    let mut stream = Box::pin(size_msg.await_component_interactions(&shard).stream());
    run_panel(ctx, &mut size_msg, &mut stream, &mut panel, &font).await
}

async fn refresh_panel(
    http: &serenity::Context,
    message: &mut Message,
    owner: u64,
    panel: &Panel,
    font: &Option<TextFont>,
) -> Result<(), Error> {
    edit_board_panel(
        http,
        message,
        panel_embed(owner, panel),
        panel_components(panel),
        Some(board_attachment(
            render_board(&panel.board, panel.selected(), font.as_ref()),
            BOARD_FILE,
        )),
    )
    .await
}

/// 終了処理（元: NonogramView._finish）。
async fn finish(
    ctx: Context<'_>,
    message: &mut Message,
    panel: &mut Panel,
    font: &Option<TextFont>,
    cleared: bool,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let owner = ctx.author().id.get();
    panel.finished = true;
    let seconds = panel.started_at.elapsed().as_secs_f64();
    if cleared {
        panel.status = format!(
            "🎉 クリア！絵は「{}」でした。タイム: **{seconds:.1}秒**",
            panel.board.puzzle.name
        );
    } else {
        for r in 0..panel.board.n {
            for c in 0..panel.board.n {
                panel.board.grid[r][c] = panel.board.puzzle.solution[r][c];
            }
        }
        panel.status = format!(
            "🏳️ あきらめました。絵は「{}」でした。",
            panel.board.puzzle.name
        );
    }
    let recorded = ctx.data().game_records.lock().unwrap().record_nonogram(
        owner as i64,
        &panel.board.puzzle.size_key.clone(),
        cleared,
        if cleared { Some(seconds) } else { None },
    );
    if cleared {
        panel.status += &format!(
            "\n{}",
            format_timed_line(
                &recorded.entry,
                recorded.best_updated,
                &panel.board.puzzle.size_key.clone()
            )
        );
    }
    refresh_panel(http, message, owner, panel, font).await
}

async fn run_panel(
    ctx: Context<'_>,
    message: &mut Message,
    stream: &mut (impl Stream<Item = ComponentInteraction> + Unpin),
    panel: &mut Panel,
    font: &Option<TextFont>,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let owner = ctx.author().id.get();
    let deadline = Instant::now() + Duration::from_secs(PANEL_SECONDS);
    while !panel.finished {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        let next = tokio::time::timeout(remaining, stream.next()).await;
        let Ok(Some(interaction)) = next else {
            break;
        };
        if interaction.user.id.get() != owner {
            let _ = respond_ephemeral(http, &interaction, "これは他の人の盤面です。").await;
            continue;
        }
        match interaction.data.custom_id.as_str() {
            "nonogram:col" => {
                if let Some(value) = super::board::select_value(&interaction) {
                    panel.col = value.parse::<usize>().ok();
                }
                defer_update(http, &interaction).await?;
                refresh_panel(http, message, owner, panel, font).await?;
            }
            "nonogram:row" => {
                if let Some(value) = super::board::select_value(&interaction) {
                    panel.row = value.parse::<usize>().ok();
                }
                defer_update(http, &interaction).await?;
                refresh_panel(http, message, owner, panel, font).await?;
            }
            "nonogram:fill" | "nonogram:cross" | "nonogram:erase" => {
                let value = match interaction.data.custom_id.as_str() {
                    "nonogram:fill" => 1,
                    "nonogram:cross" => 2,
                    _ => 0,
                };
                let Some((r, c)) = panel.selected() else {
                    respond_ephemeral(http, &interaction, "先にXとYを選んでください。").await?;
                    continue;
                };
                defer_update(http, &interaction).await?;
                panel.board.set_cell(r, c, value);
                if panel.board.cleared() {
                    finish(ctx, message, panel, font, true).await?;
                } else {
                    refresh_panel(http, message, owner, panel, font).await?;
                }
            }
            "nonogram:check" => {
                let wrong = panel.board.wrong_filled();
                let filled: i64 = panel
                    .board
                    .grid
                    .iter()
                    .flat_map(|row| row.iter())
                    .filter(|&&v| v == 1)
                    .count() as i64;
                let answer: i64 = panel
                    .board
                    .puzzle
                    .solution
                    .iter()
                    .flat_map(|row| row.iter())
                    .sum();
                panel.status = format!(
                    "判定: 塗ったマス {filled}/{answer}、間違って塗ったマスは {wrong} 個です。"
                );
                defer_update(http, &interaction).await?;
                refresh_panel(http, message, owner, panel, font).await?;
            }
            "nonogram:giveup" => {
                defer_update(http, &interaction).await?;
                finish(ctx, message, panel, font, false).await?;
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_board_png_size() {
        let puzzle = NonogramPuzzle::new(
            "5x5",
            "テスト",
            &["10101", "01010", "10101", "01010", "10101"],
        );
        let board = NonogramBoard::new(puzzle);
        let bytes = render_board(&board, Some((0, 0)), None);
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let img = image::load_from_memory(&bytes).unwrap();
        // 行ヒント最大3（10101→[1,1,1]）+ 5列、列ヒント最大3 + 5行、セル44px + 余白8
        assert_eq!((img.width(), img.height()), (8 * 44 + 8, 8 * 44 + 8));
    }

    #[test]
    fn panel_body_shows_selection() {
        let puzzle = NonogramPuzzle::new(
            "5x5",
            "テスト",
            &["10000", "00000", "00000", "00000", "00000"],
        );
        let mut panel = Panel {
            board: NonogramBoard::new(puzzle),
            row: None,
            col: None,
            started_at: Instant::now(),
            finished: false,
            status: String::new(),
        };
        panel.row = Some(1);
        panel.col = Some(2);
        let body = panel.body(42);
        assert!(body.contains("選択中: **X=3, Y=2**（現在: 未定）"));
    }
}
