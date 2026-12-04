//! 数独の Discord 配線。
//! 元: core/game/sudoku/cog.py
//!
//! Python 版は /game ハブから `start_recruit(interaction)` が呼ばれ、
//! モード選択パネル（120秒）→ 盤面パネル（1800秒）の流れ。ここでは
//! `/sudoku` スラッシュコマンドから同じ進行を行う。
//! 盤面は PIL 版（core/game/hub/board_image.render_sudoku）と同じ
//! 見出し付き PNG を shared/image 基盤で描き、操作は
//! X（横）セレクト→Y（縦）セレクト→数字セレクト→「入力する」ボタン。
//! デイリーは日本時間の日付をシードにした全員共通問題（ロジック側で
//! CPython 互換の乱数列を使うため Python 版と問題が一致する）。
//! クリアタイムは game_records にモードキー別で記録する。
//!
//! パネルは Components V2 の代替として Embed＋セレクト/ボタンで送る。

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use image::RgbaImage;
use imageproc::drawing::draw_line_segment_mut;
use poise::futures_util::{Stream, StreamExt};
use poise::serenity_prelude as serenity;
use rand::rngs::StdRng;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed, CreateMessage,
    CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption, Message,
};

use crate::features::{Context, Error};
use crate::logic::game::hub::records::format_timed_line;
use crate::logic::game::sudoku::{daily_puzzle, difficulty, generate, is_complete_and_valid, Grid};
use crate::shared::image::{draw_text_centered, rgba, to_png_bytes, TextFont};

use super::board::{
    board_attachment, defer_update, edit_board_panel, load_board_font, select_value,
};
use super::lobby::respond_ephemeral;

pub const GAME_ID: &str = "sudoku";
const BOARD_FILE: &str = "board.png";
const MODE_SECONDS: u64 = 120;
const PANEL_SECONDS: u64 = 1800;
const HEAD: u32 = 30;
const TILE: u32 = 52;
const PAD: u32 = 12;
const MODE_KEYS: [&str; 4] = ["easy", "normal", "hard", "daily"];

// ---------------------------------------------------------------------------
// 日付（デイリー用、JST）
// ---------------------------------------------------------------------------

/// days since epoch → (year, month, day)（Howard Hinnant の civil 変換）。
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// 日本時間の今日の日付キー（"YYYY-MM-DD"）。
pub fn jst_date_key(now: SystemTime) -> String {
    let secs = now
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = (secs + 9 * 3600).div_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

// ---------------------------------------------------------------------------
// 盤面描画（元: core/game/hub/board_image.render_sudoku）
// ---------------------------------------------------------------------------

fn fill_rect(img: &mut RgbaImage, x: u32, y: u32, w: u32, h: u32, color: (u8, u8, u8)) {
    for py in y..y + h {
        for px in x..x + w {
            img.put_pixel(px, py, rgba(color));
        }
    }
}

/// 盤面 PNG（見出しつき）。選択中マスの行・列・ブロックをハイライトする。
pub fn render_board(
    puzzle: &Grid,
    grid: &Grid,
    selected: Option<(usize, usize)>,
    font: Option<&TextFont>,
) -> Vec<u8> {
    let size = HEAD + 9 * TILE + PAD;
    let mut img = RgbaImage::from_pixel(size, size, rgba((24, 26, 32)));
    // ハイライト（選択行・列・ブロック → 選択マス）。
    if let Some((sr, sc)) = selected {
        for r in 0..9 {
            for c in 0..9 {
                if r == sr || c == sc || (r / 3 == sr / 3 && c / 3 == sc / 3) {
                    fill_rect(
                        &mut img,
                        HEAD + c as u32 * TILE,
                        HEAD + r as u32 * TILE,
                        TILE,
                        TILE,
                        (254, 243, 199),
                    );
                }
            }
        }
        fill_rect(
            &mut img,
            HEAD + sc as u32 * TILE,
            HEAD + sr as u32 * TILE,
            TILE,
            TILE,
            (253, 224, 71),
        );
    }
    // マス地色と数字。
    for r in 0..9 {
        for c in 0..9 {
            let x = HEAD + c as u32 * TILE;
            let y = HEAD + r as u32 * TILE;
            let highlighted = selected
                .map(|(sr, sc)| r == sr || c == sc || (r / 3 == sr / 3 && c / 3 == sc / 3))
                .unwrap_or(false);
            if !highlighted {
                let base = if puzzle[r][c] != 0 {
                    (250, 250, 247)
                } else {
                    (255, 255, 255)
                };
                fill_rect(&mut img, x, y, TILE, TILE, base);
            }
            let value = grid[r][c];
            if value != 0 {
                if let Some(font) = font {
                    let color = if puzzle[r][c] != 0 {
                        (31, 41, 55)
                    } else {
                        (37, 99, 235)
                    };
                    draw_text_centered(
                        &mut img,
                        (x + TILE / 2) as i32,
                        (y + TILE / 2) as i32,
                        &value.to_string(),
                        font,
                        30.0,
                        rgba(color),
                    );
                }
            }
        }
    }
    // 罫線（細線＋ブロック境界の太線）。
    for i in 0..=9u32 {
        let p = (HEAD + i * TILE) as f32;
        let (color, half) = if i % 3 == 0 {
            ((55, 65, 81), 1.5f32)
        } else {
            ((209, 213, 219), 0.5f32)
        };
        for off in [-half, 0.0, half] {
            if i % 3 != 0 && off != 0.0 {
                continue;
            }
            draw_line_segment_mut(
                &mut img,
                (p + off, HEAD as f32),
                (p + off, (HEAD + 9 * TILE) as f32),
                rgba(color),
            );
            draw_line_segment_mut(
                &mut img,
                (HEAD as f32, p + off),
                ((HEAD + 9 * TILE) as f32, p + off),
                rgba(color),
            );
        }
    }
    // 見出し。
    if let Some(font) = font {
        let color = rgba((170, 178, 195));
        for c in 0..9u32 {
            draw_text_centered(
                &mut img,
                (HEAD + c * TILE + TILE / 2) as i32,
                (HEAD / 2) as i32,
                &((b'A' + c as u8) as char).to_string(),
                font,
                15.0,
                color,
            );
        }
        for r in 0..9u32 {
            draw_text_centered(
                &mut img,
                (HEAD / 2) as i32,
                (HEAD + r * TILE + TILE / 2) as i32,
                &(r + 1).to_string(),
                font,
                15.0,
                color,
            );
        }
    }
    to_png_bytes(&img)
}

// ---------------------------------------------------------------------------
// パネル状態と文面
// ---------------------------------------------------------------------------

/// 盤面パネルの状態（Python 版 BoardPanel）。
pub struct Panel {
    pub puzzle: Grid,
    pub solution: Grid,
    pub grid: Grid,
    pub key: String,
    pub date_key: Option<String>,
    pub started_at: Instant,
    pub finished: bool,
    pub status: String,
    pub sel_row: Option<usize>,
    pub sel_col: Option<usize>,
    pub sel_num: Option<u8>,
}

impl Panel {
    fn selected(&self) -> Option<(usize, usize)> {
        match (self.sel_row, self.sel_col) {
            (Some(r), Some(c)) => Some((r, c)),
            _ => None,
        }
    }

    /// 表示用ラベル（デイリーは日付つき）。
    pub fn label(&self) -> String {
        match &self.date_key {
            Some(date) => format!("デイリー（{date}）"),
            None => difficulty(&self.key)
                .map(|d| d.name.to_string())
                .unwrap_or_default(),
        }
    }

    fn empty_count(&self) -> usize {
        self.grid.iter().flatten().filter(|&&v| v == 0).count()
    }
}

/// 答え合わせ（空きマス数, 間違いマス数）。初期マスは数えない。
pub fn check_grid(puzzle: &Grid, grid: &Grid, solution: &Grid) -> (usize, usize) {
    let mut empty = 0usize;
    let mut wrong = 0usize;
    for r in 0..9 {
        for c in 0..9 {
            if puzzle[r][c] == 0 {
                if grid[r][c] == 0 {
                    empty += 1;
                } else if grid[r][c] != solution[r][c] {
                    wrong += 1;
                }
            }
        }
    }
    (empty, wrong)
}

/// 座標の読み出し表記。
pub fn coord(col: usize, row: usize) -> String {
    format!("X={}, Y={}", (b'A' + col as u8) as char, row + 1)
}

/// パネル本文（Python 版 BoardPanel._body_text）。
pub fn body_text(owner: u64, panel: &Panel) -> String {
    let mut lines = vec![format!(
        "<@{owner}> の数独（{}）です。空きマス: **{}**",
        panel.label(),
        panel.empty_count()
    )];
    if let (Some((r, c)), Some(num)) = (panel.selected(), panel.sel_num) {
        let num_label = if num == 0 {
            "消す".to_string()
        } else {
            num.to_string()
        };
        lines.push(format!("選択中: **{} / 数字 {}**", coord(c, r), num_label));
    }
    if !panel.status.is_empty() {
        lines.push(panel.status.clone());
    }
    lines.join("\n")
}

fn panel_embed(owner: u64, panel: &Panel) -> CreateEmbed {
    CreateEmbed::new()
        .title(format!("🔢 数独（{}）", panel.label()))
        .description(body_text(owner, panel))
        .image(format!("attachment://{BOARD_FILE}"))
}

fn panel_components(panel: &Panel) -> Vec<CreateActionRow> {
    if panel.finished {
        return vec![];
    }
    let col_options = (0..9)
        .map(|i| {
            CreateSelectMenuOption::new(format!("X={}", (b'A' + i as u8) as char), i.to_string())
                .default_selection(panel.sel_col == Some(i))
        })
        .collect::<Vec<_>>();
    let row_options = (0..9)
        .map(|i| {
            CreateSelectMenuOption::new(format!("Y={}", i + 1), i.to_string())
                .default_selection(panel.sel_row == Some(i))
        })
        .collect::<Vec<_>>();
    let mut num_options =
        vec![CreateSelectMenuOption::new("消す", "0").default_selection(panel.sel_num == Some(0))];
    for n in 1..=9u8 {
        num_options.push(
            CreateSelectMenuOption::new(n.to_string(), n.to_string())
                .default_selection(panel.sel_num == Some(n)),
        );
    }
    vec![
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                "sudoku:x",
                CreateSelectMenuKind::String {
                    options: col_options,
                },
            )
            .placeholder("X（横）: 列（A〜I）"),
        ),
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                "sudoku:y",
                CreateSelectMenuKind::String {
                    options: row_options,
                },
            )
            .placeholder("Y（縦）: 行（1〜9）"),
        ),
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                "sudoku:num",
                CreateSelectMenuKind::String {
                    options: num_options,
                },
            )
            .placeholder("数字"),
        ),
        CreateActionRow::Buttons(vec![
            CreateButton::new("sudoku:input")
                .label("入力する")
                .style(ButtonStyle::Success),
            CreateButton::new("sudoku:check")
                .label("答え合わせ")
                .style(ButtonStyle::Primary),
            CreateButton::new("sudoku:giveup")
                .label("あきらめる")
                .style(ButtonStyle::Danger),
        ]),
    ]
}

fn mode_embed() -> CreateEmbed {
    CreateEmbed::new().title("🔢 数独").description(
        "モードを選んでください。盤面は画像で表示されます。デイリーは日替わり（日本時間）で全員共通の問題です。",
    )
}

fn mode_components() -> Vec<CreateActionRow> {
    let buttons = MODE_KEYS
        .iter()
        .map(|key| {
            let label = if *key == "daily" {
                "デイリー".to_string()
            } else {
                difficulty(key)
                    .map(|d| d.name.to_string())
                    .unwrap_or_default()
            };
            CreateButton::new(format!("sudoku:mode:{key}"))
                .label(label)
                .style(ButtonStyle::Primary)
        })
        .collect::<Vec<_>>();
    vec![CreateActionRow::Buttons(buttons)]
}

// ---------------------------------------------------------------------------
// 進行
// ---------------------------------------------------------------------------

/// 数独を進行します（元: Sudoku.start_recruit）
#[poise::command(slash_command, rename = "sudoku")]
pub async fn sudoku(ctx: Context<'_>) -> Result<(), Error> {
    start_from_hub(ctx).await
}

/// ハブからの開始（スラッシュコマンドと同じ進行）。
pub async fn start_from_hub(ctx: Context<'_>) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let owner = ctx.author().id.get();
    let font = load_board_font();
    let mut message = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(mode_embed())
                .components(mode_components()),
        )
        .await?;
    let mut stream = Box::pin(message.await_component_interactions(&shard).stream());

    // モード選択（120秒、本人だけ）。
    let chosen = tokio::time::timeout(Duration::from_secs(MODE_SECONDS), async {
        loop {
            let interaction = stream.next().await?;
            if interaction.user.id.get() != owner {
                continue;
            }
            let Some(key) = interaction.data.custom_id.strip_prefix("sudoku:mode:") else {
                let _ = defer_update(http, &interaction).await;
                continue;
            };
            if !MODE_KEYS.contains(&key) {
                let _ = defer_update(http, &interaction).await;
                continue;
            }
            let _ = defer_update(http, &interaction).await;
            return Some(key.to_string());
        }
    })
    .await;
    let Ok(Some(mode_key)) = chosen else {
        return Ok(());
    };

    let (puzzle, solution, record_key, date_key) = if mode_key == "daily" {
        let date = jst_date_key(SystemTime::now());
        let (puzzle, solution) = daily_puzzle(&date);
        (puzzle, solution, "daily".to_string(), Some(date))
    } else {
        let mut rng = StdRng::from_entropy();
        let (puzzle, solution) = generate(&mut rng, &mode_key);
        (puzzle, solution, mode_key.clone(), None)
    };
    let mut panel = Panel {
        grid: puzzle,
        puzzle,
        solution,
        key: record_key,
        date_key,
        started_at: Instant::now(),
        finished: false,
        status: String::new(),
        sel_row: None,
        sel_col: None,
        sel_num: None,
    };
    refresh_panel(http, &mut message, owner, &panel, &font).await?;
    run_panel(ctx, &mut message, &mut stream, &mut panel, &font).await
}

async fn refresh_panel(
    http: &serenity::Context,
    message: &mut Message,
    owner: u64,
    panel: &Panel,
    font: &Option<TextFont>,
) -> Result<(), Error> {
    let selected = if panel.finished {
        None
    } else {
        panel.selected()
    };
    let png = render_board(&panel.puzzle, &panel.grid, selected, font.as_ref());
    edit_board_panel(
        http,
        message,
        panel_embed(owner, panel),
        panel_components(panel),
        Some(board_attachment(png, BOARD_FILE)),
    )
    .await
}

/// 終了処理（元: BoardPanel._finish）。記録行はクリア時のみ付く。
async fn finish(
    ctx: Context<'_>,
    message: &mut Message,
    panel: &mut Panel,
    font: &Option<TextFont>,
    cleared: bool,
    status: String,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let owner = ctx.author().id.get();
    panel.finished = true;
    panel.status = status;
    if cleared {
        let seconds = panel.started_at.elapsed().as_secs_f64();
        let recorded = ctx.data().game_records.lock().unwrap().record_sudoku(
            owner as i64,
            &panel.key,
            true,
            Some(seconds),
        );
        panel.status += &format!(
            "\n{}",
            format_timed_line(&recorded.entry, recorded.best_updated, &panel.label())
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
            "sudoku:x" => {
                panel.sel_col = select_value(&interaction).and_then(|v| v.parse().ok());
                let _ = defer_update(http, &interaction).await;
                refresh_panel(http, message, owner, panel, font).await?;
            }
            "sudoku:y" => {
                panel.sel_row = select_value(&interaction).and_then(|v| v.parse().ok());
                let _ = defer_update(http, &interaction).await;
                refresh_panel(http, message, owner, panel, font).await?;
            }
            "sudoku:num" => {
                panel.sel_num = select_value(&interaction).and_then(|v| v.parse().ok());
                let _ = defer_update(http, &interaction).await;
                refresh_panel(http, message, owner, panel, font).await?;
            }
            "sudoku:input" => {
                let (Some((r, c)), Some(num)) = (panel.selected(), panel.sel_num) else {
                    let _ =
                        respond_ephemeral(http, &interaction, "先にX・Y・数字を選んでください。")
                            .await;
                    continue;
                };
                if panel.puzzle[r][c] != 0 {
                    let _ = respond_ephemeral(
                        http,
                        &interaction,
                        "最初から入っているマスは変更できません。",
                    )
                    .await;
                    continue;
                }
                let _ = defer_update(http, &interaction).await;
                panel.grid[r][c] = num;
                if is_complete_and_valid(&panel.grid) {
                    let seconds = panel.started_at.elapsed().as_secs_f64();
                    finish(
                        ctx,
                        message,
                        panel,
                        font,
                        true,
                        format!("🎉 クリア！タイム: **{seconds:.1}秒**"),
                    )
                    .await?;
                } else {
                    refresh_panel(http, message, owner, panel, font).await?;
                }
            }
            "sudoku:check" => {
                let _ = defer_update(http, &interaction).await;
                let (empty, wrong) = check_grid(&panel.puzzle, &panel.grid, &panel.solution);
                panel.status = format!("答え合わせ: 空き {empty} マス／間違い {wrong} マスです。");
                refresh_panel(http, message, owner, panel, font).await?;
            }
            "sudoku:giveup" => {
                let _ = defer_update(http, &interaction).await;
                panel.grid = panel.solution;
                finish(
                    ctx,
                    message,
                    panel,
                    font,
                    false,
                    "🏳️ あきらめました。解を表示します。".to_string(),
                )
                .await?;
            }
            _ => {
                let _ = defer_update(http, &interaction).await;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_782), (2024, 2, 29));
        assert_eq!(civil_from_days(20_453), (2025, 12, 31));
    }

    #[test]
    fn jst_date_key_epoch() {
        // 1970-01-01 00:00 UTC は JST 09:00 で同日。
        assert_eq!(jst_date_key(UNIX_EPOCH), "1970-01-01");
        // 1970-01-01 16:00 UTC は JST 翌日 01:00。
        let t = UNIX_EPOCH + Duration::from_secs(16 * 3600);
        assert_eq!(jst_date_key(t), "1970-01-02");
    }

    fn sample() -> (Grid, Grid, Grid) {
        let solution: Grid = [
            [5, 3, 4, 6, 7, 8, 9, 1, 2],
            [6, 7, 2, 1, 9, 5, 3, 4, 8],
            [1, 9, 8, 3, 4, 2, 5, 6, 7],
            [8, 5, 9, 7, 6, 1, 4, 2, 3],
            [4, 2, 6, 8, 5, 3, 7, 9, 1],
            [7, 1, 3, 9, 2, 4, 8, 5, 6],
            [9, 6, 1, 5, 3, 7, 2, 8, 4],
            [2, 8, 7, 4, 1, 9, 6, 3, 5],
            [3, 4, 5, 2, 8, 6, 1, 7, 9],
        ];
        let mut puzzle = solution;
        puzzle[0][0] = 0;
        puzzle[0][1] = 0;
        puzzle[8][8] = 0;
        let mut grid = puzzle;
        grid[0][0] = 5; // 正解
        grid[0][1] = 9; // 間違い（正解は3）
        (puzzle, grid, solution)
    }

    #[test]
    fn check_grid_counts() {
        let (puzzle, grid, solution) = sample();
        assert_eq!(check_grid(&puzzle, &grid, &solution), (1, 1));
        assert_eq!(check_grid(&puzzle, &puzzle, &solution), (3, 0));
    }

    #[test]
    fn body_text_and_label() {
        let (puzzle, grid, solution) = sample();
        let panel = Panel {
            puzzle,
            solution,
            grid,
            key: "easy".to_string(),
            date_key: None,
            started_at: Instant::now(),
            finished: false,
            status: String::new(),
            sel_row: Some(0),
            sel_col: Some(2),
            sel_num: Some(0),
        };
        let body = body_text(7, &panel);
        assert!(body.starts_with("<@7> の数独（かんたん）です。空きマス: **1**"));
        assert!(body.contains("選択中: **X=C, Y=1 / 数字 消す**"));
        let daily = Panel {
            key: "daily".to_string(),
            date_key: Some("2026-12-04".to_string()),
            ..panel
        };
        assert_eq!(daily.label(), "デイリー（2026-12-04）");
    }

    #[test]
    fn render_board_png_size() {
        let (puzzle, grid, _) = sample();
        let bytes = render_board(&puzzle, &grid, Some((0, 0)), None);
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let img = image::load_from_memory(&bytes).unwrap();
        assert_eq!((img.width(), img.height()), (510, 510));
    }
}
