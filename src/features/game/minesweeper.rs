//! マインスイーパーの Discord 配線。
//! 元: core/game/minesweeper/cog.py
//!
//! Python 版は /game ハブから `start_recruit(interaction)` が呼ばれ、
//! 難易度パネル（120秒）→ 盤面パネル（600秒）の流れ。ここでは
//! `/minesweeper` スラッシュコマンドから同じ進行を行う。
//! 盤面は PIL 版（core/game/hub/board_image.render_minesweeper）と同じ
//! 見出し付き PNG を shared/image 基盤で描き、操作は
//! X（横）セレクト→Y（縦）セレクト→「開く」ボタン（旗モード切替つき）。
//! 最初のクリックは必ず安全（ロジック側の仕様）。クリアタイムは
//! game_records に難易度キー別で記録する。
//!
//! パネルは Components V2 の代替として Embed＋セレクト/ボタンで送る。

use std::time::{Duration, Instant};

use image::RgbaImage;
use imageproc::drawing::{draw_filled_circle_mut, draw_line_segment_mut};
use poise::futures_util::{Stream, StreamExt};
use poise::serenity_prelude as serenity;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed, CreateMessage,
    CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption, Message,
};

use crate::features::{Context, Error};
use crate::logic::game::hub::records::format_sweeper_line;
use crate::logic::game::minesweeper::{difficulty, MinesweeperBoard};
use crate::shared::image::{draw_text_centered, rgba, to_png_bytes, TextFont};

use super::board::{
    board_attachment, defer_update, edit_board_panel, load_board_font, select_value,
};
use super::lobby::respond_ephemeral;

pub const GAME_ID: &str = "minesweeper";
const BOARD_FILE: &str = "board.png";
const DIFFICULTY_SECONDS: u64 = 120;
const PANEL_SECONDS: u64 = 600;
const PAD: u32 = 12;
const DIFFICULTY_KEYS: [&str; 5] = ["easy", "normal", "hard", "wide", "expert"];

// ---------------------------------------------------------------------------
// 盤面描画（元: core/game/hub/board_image.render_minesweeper）
// ---------------------------------------------------------------------------

/// レンダラー用のマス状態（Python 版 board_states の (kind, value)）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellState {
    Hidden,
    Flag,
    Open(u8),
    Mine,
    Exploded,
}

/// 盤面の状態行列を作る。reveal=true で地雷を公開する（終了時）。
pub fn board_states<R: Rng>(board: &MinesweeperBoard<R>, reveal: bool) -> Vec<Vec<CellState>> {
    let mut states = Vec::new();
    for r in 0..board.rows {
        let mut row = Vec::new();
        for c in 0..board.cols {
            let cell = (r, c);
            row.push(if board.opened.contains(&cell) {
                CellState::Open(board.count_around(cell) as u8)
            } else if reveal && board.mines.contains(&cell) {
                if board.exploded == Some(cell) {
                    CellState::Exploded
                } else {
                    CellState::Mine
                }
            } else if board.flags.contains(&cell) {
                CellState::Flag
            } else {
                CellState::Hidden
            });
        }
        states.push(row);
    }
    states
}

/// 列数からタイルサイズを決める（Python 版 tile_for）。
pub fn tile_for(cols: usize) -> u32 {
    if cols <= 5 {
        52
    } else if cols <= 9 {
        44
    } else {
        34
    }
}

/// 座標の読み出し表記（X=横の列、Y=縦の行）。
pub fn coord(col: usize, row: usize) -> String {
    format!("X={}, Y={}", (b'A' + col as u8) as char, row + 1)
}

fn number_color(value: u8) -> (u8, u8, u8) {
    match value {
        1 => (37, 99, 235),
        2 => (22, 163, 74),
        3 => (220, 38, 38),
        4 => (30, 58, 138),
        5 => (154, 52, 18),
        6 => (13, 148, 136),
        7 => (30, 30, 30),
        _ => (107, 114, 128),
    }
}

fn hline(img: &mut RgbaImage, x0: i32, x1: i32, y: i32, width: i32, color: (u8, u8, u8)) {
    for dy in 0..width {
        draw_line_segment_mut(
            img,
            (x0 as f32, (y + dy) as f32),
            (x1 as f32, (y + dy) as f32),
            rgba(color),
        );
    }
}

fn vline(img: &mut RgbaImage, y0: i32, y1: i32, x: i32, width: i32, color: (u8, u8, u8)) {
    for dx in 0..width {
        draw_line_segment_mut(
            img,
            ((x + dx) as f32, y0 as f32),
            ((x + dx) as f32, y1 as f32),
            rgba(color),
        );
    }
}

fn fill_rect(img: &mut RgbaImage, x: u32, y: u32, w: u32, h: u32, color: (u8, u8, u8)) {
    for py in y..y + h {
        for px in x..x + w {
            img.put_pixel(px, py, rgba(color));
        }
    }
}

/// 旗をベクタ描画する（Python 版 _ms_flag）。
fn draw_flag(img: &mut RgbaImage, x: i32, y: i32, tile: i32) {
    let cx = x + tile / 2;
    let top = y + tile / 5;
    let bottom = y + tile - tile / 6;
    vline(img, top, bottom, cx, (tile / 16).max(2), (60, 60, 60));
    // 三角旗（右向き）。
    for dy in 0..tile / 3 {
        let len = (tile / 3 - dy).max(0);
        hline(img, cx, cx + len, top + dy, 1, (220, 38, 38));
    }
    hline(
        img,
        cx - tile / 4,
        cx + tile / 4,
        bottom,
        (tile / 16).max(2),
        (60, 60, 60),
    );
}

/// 地雷を描画する（Python 版 _ms_mine）。
fn draw_mine(img: &mut RgbaImage, x: i32, y: i32, tile: i32) {
    let cx = x + tile / 2;
    let cy = y + tile / 2;
    let r = tile / 4;
    for (dx, dy) in [
        (1, 0),
        (-1, 0),
        (0, 1),
        (0, -1),
        (1, 1),
        (1, -1),
        (-1, 1),
        (-1, -1),
    ] {
        draw_line_segment_mut(
            img,
            (cx as f32, cy as f32),
            (
                (cx + dx * (r + tile / 8)) as f32,
                (cy + dy * (r + tile / 8)) as f32,
            ),
            rgba((25, 25, 25)),
        );
    }
    draw_filled_circle_mut(img, (cx, cy), r, rgba((25, 25, 25)));
    draw_filled_circle_mut(
        img,
        (cx - r / 3, cy - r / 3),
        (r / 3).max(1),
        rgba((200, 200, 200)),
    );
}

/// 盤面 PNG。見出し（列は A〜、行は 1〜）と X/Y 軸ラベルつき。
pub fn render_board(
    states: &[Vec<CellState>],
    selected: Option<(usize, usize)>,
    tile: u32,
    font: Option<&TextFont>,
) -> Vec<u8> {
    let rows = states.len();
    let cols = states.first().map(|r| r.len()).unwrap_or(0);
    let head = tile;
    let width = head + cols as u32 * tile + PAD;
    let height = head + rows as u32 * tile + PAD;
    let mut img = RgbaImage::from_pixel(width, height, rgba((24, 26, 32)));
    if let Some(font) = font {
        let head_color = rgba((170, 178, 195));
        let head_size = (tile as f32 / 3.0).max(13.0);
        for c in 0..cols {
            let label = if c < 26 {
                ((b'A' + c as u8) as char).to_string()
            } else {
                (c + 1).to_string()
            };
            draw_text_centered(
                &mut img,
                (head + c as u32 * tile + tile / 2) as i32,
                (head / 2) as i32,
                &label,
                font,
                head_size,
                head_color,
            );
        }
        for r in 0..rows {
            draw_text_centered(
                &mut img,
                (head / 2) as i32,
                (head + r as u32 * tile + tile / 2) as i32,
                &(r + 1).to_string(),
                font,
                head_size,
                head_color,
            );
        }
        let axis_color = rgba((250, 204, 21));
        draw_text_centered(
            &mut img,
            (head as f32 * 0.68) as i32,
            (head as f32 * 0.30) as i32,
            "X",
            font,
            head_size,
            axis_color,
        );
        draw_text_centered(
            &mut img,
            (head as f32 * 0.32) as i32,
            (head as f32 * 0.70) as i32,
            "Y",
            font,
            head_size,
            axis_color,
        );
    }
    let tile_i = tile as i32;
    for (r, row) in states.iter().enumerate() {
        for (c, &state) in row.iter().enumerate() {
            let x = (head + c as u32 * tile) as i32;
            let y = (head + r as u32 * tile) as i32;
            match state {
                CellState::Open(value) => {
                    fill_rect(&mut img, x as u32, y as u32, tile, tile, (224, 227, 232));
                    if value > 0 {
                        if let Some(font) = font {
                            draw_text_centered(
                                &mut img,
                                x + tile_i / 2,
                                y + tile_i / 2,
                                &value.to_string(),
                                font,
                                tile as f32 * 0.52,
                                rgba(number_color(value)),
                            );
                        }
                    }
                }
                CellState::Mine | CellState::Exploded => {
                    let bg = if state == CellState::Exploded {
                        (248, 113, 113)
                    } else {
                        (224, 227, 232)
                    };
                    fill_rect(&mut img, x as u32, y as u32, tile, tile, bg);
                    draw_mine(&mut img, x, y, tile_i);
                }
                CellState::Hidden | CellState::Flag => {
                    fill_rect(&mut img, x as u32, y as u32, tile, tile, (172, 182, 198));
                    hline(&mut img, x, x + tile_i - 1, y, 3, (226, 232, 240));
                    vline(&mut img, y, y + tile_i - 1, x, 3, (226, 232, 240));
                    hline(
                        &mut img,
                        x,
                        x + tile_i - 1,
                        y + tile_i - 3,
                        3,
                        (100, 110, 128),
                    );
                    vline(
                        &mut img,
                        y,
                        y + tile_i - 1,
                        x + tile_i - 3,
                        3,
                        (100, 110, 128),
                    );
                    if state == CellState::Flag {
                        draw_flag(&mut img, x, y, tile_i);
                    }
                }
            }
            if selected == Some((r, c)) {
                // 選択中マスの黄色枠。
                hline(&mut img, x + 1, x + tile_i - 2, y + 1, 3, (250, 204, 21));
                hline(
                    &mut img,
                    x + 1,
                    x + tile_i - 2,
                    y + tile_i - 4,
                    3,
                    (250, 204, 21),
                );
                vline(&mut img, y + 1, y + tile_i - 2, x + 1, 3, (250, 204, 21));
                vline(
                    &mut img,
                    y + 1,
                    y + tile_i - 2,
                    x + tile_i - 4,
                    3,
                    (250, 204, 21),
                );
            }
        }
    }
    to_png_bytes(&img)
}

// ---------------------------------------------------------------------------
// パネル状態と文面
// ---------------------------------------------------------------------------

/// 盤面パネルの状態（Python 版 BoardPanel）。
pub struct Panel {
    pub board: MinesweeperBoard<StdRng>,
    pub difficulty_key: String,
    pub flag_mode: bool,
    pub sel_row: Option<usize>,
    pub sel_col: Option<usize>,
    pub started_at: Option<Instant>,
    pub finished: bool,
    pub status: String,
}

impl Panel {
    fn new(difficulty_key: &str) -> Result<Self, Error> {
        Ok(Self {
            board: MinesweeperBoard::new(difficulty_key, StdRng::from_entropy())?,
            difficulty_key: difficulty_key.to_string(),
            flag_mode: false,
            sel_row: None,
            sel_col: None,
            started_at: None,
            finished: false,
            status: String::new(),
        })
    }

    fn selected(&self) -> Option<(usize, usize)> {
        match (self.sel_row, self.sel_col) {
            (Some(r), Some(c)) => Some((r, c)),
            _ => None,
        }
    }

    fn label(&self) -> &'static str {
        difficulty(&self.difficulty_key)
            .map(|d| d.name)
            .unwrap_or("")
    }
}

/// パネル本文（Python 版 BoardPanel._body_text）。
pub fn body_text(owner: u64, panel: &Panel) -> String {
    let board = &panel.board;
    let mut lines = vec![format!(
        "<@{owner}> の盤面（{}: {}列×{}行）です。残りの地雷の目安: **{}**",
        panel.label(),
        board.cols,
        board.rows,
        board.mines_left()
    )];
    if let Some((r, c)) = panel.selected() {
        let mut line = format!("選択中: **{}**", coord(c, r));
        if panel.flag_mode {
            line += "（旗モード）";
        }
        lines.push(line);
    }
    if !panel.status.is_empty() {
        lines.push(panel.status.clone());
    }
    lines.join("\n")
}

fn panel_embed(owner: u64, panel: &Panel) -> CreateEmbed {
    CreateEmbed::new()
        .title(format!("💣 マインスイーパー（{}）", panel.label()))
        .description(body_text(owner, panel))
        .image(format!("attachment://{BOARD_FILE}"))
}

fn panel_components(panel: &Panel) -> Vec<CreateActionRow> {
    if panel.finished {
        return vec![];
    }
    let board = &panel.board;
    let last_letter = (b'A' + (board.cols - 1) as u8) as char;
    let col_options = (0..board.cols)
        .map(|i| {
            CreateSelectMenuOption::new(format!("X={}", (b'A' + i as u8) as char), i.to_string())
                .default_selection(panel.sel_col == Some(i))
        })
        .collect::<Vec<_>>();
    let row_options = (0..board.rows)
        .map(|i| {
            CreateSelectMenuOption::new(format!("Y={}", i + 1), i.to_string())
                .default_selection(panel.sel_row == Some(i))
        })
        .collect::<Vec<_>>();
    vec![
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                "minesweeper:x",
                CreateSelectMenuKind::String {
                    options: col_options,
                },
            )
            .placeholder(format!("X（横）: 列（A〜{last_letter}）")),
        ),
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                "minesweeper:y",
                CreateSelectMenuKind::String {
                    options: row_options,
                },
            )
            .placeholder(format!("Y（縦）: 行（1〜{}）", board.rows)),
        ),
        CreateActionRow::Buttons(vec![
            CreateButton::new("minesweeper:act")
                .label(if panel.flag_mode {
                    "🚩 旗を立てる/外す"
                } else {
                    "⛏ 開く"
                })
                .style(ButtonStyle::Success),
            CreateButton::new("minesweeper:flag")
                .label(if panel.flag_mode {
                    "🚩 旗モード: ON"
                } else {
                    "🚩 旗モード: OFF"
                })
                .style(if panel.flag_mode {
                    ButtonStyle::Primary
                } else {
                    ButtonStyle::Secondary
                }),
            CreateButton::new("minesweeper:giveup")
                .label("あきらめる")
                .style(ButtonStyle::Danger),
        ]),
    ]
}

fn difficulty_embed() -> CreateEmbed {
    CreateEmbed::new().title("💣 マインスイーパー").description(
        "難易度を選んでください。盤面は画像で表示され、最初のクリックは必ず安全です。\n\
             かんたん/ふつう/むずかしい は従来の 5列×4行、ひろびろ・エキスパートは大きな盤面です。",
    )
}

fn difficulty_components() -> Vec<CreateActionRow> {
    let buttons = DIFFICULTY_KEYS
        .iter()
        .filter_map(|&key| difficulty(key).map(|d| (key, d)))
        .map(|(key, d)| {
            CreateButton::new(format!("minesweeper:diff:{key}"))
                .label(format!(
                    "{}（{}×{}・地雷{}）",
                    d.name, d.cols, d.rows, d.mine_total
                ))
                .style(ButtonStyle::Primary)
        })
        .collect::<Vec<_>>();
    vec![CreateActionRow::Buttons(buttons)]
}

// ---------------------------------------------------------------------------
// 進行
// ---------------------------------------------------------------------------

/// マインスイーパーを進行します（元: Minesweeper.start_recruit）
#[poise::command(slash_command, rename = "minesweeper")]
pub async fn minesweeper(ctx: Context<'_>) -> Result<(), Error> {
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
                .embed(difficulty_embed())
                .components(difficulty_components()),
        )
        .await?;
    let mut stream = Box::pin(message.await_component_interactions(&shard).stream());

    // 難易度選択（120秒、本人だけ）。
    let deadline = Duration::from_secs(DIFFICULTY_SECONDS);
    let chosen = tokio::time::timeout(deadline, async {
        loop {
            let interaction = stream.next().await?;
            if interaction.user.id.get() != owner {
                continue;
            }
            let Some(key) = interaction.data.custom_id.strip_prefix("minesweeper:diff:") else {
                let _ = defer_update(http, &interaction).await;
                continue;
            };
            if !DIFFICULTY_KEYS.contains(&key) {
                let _ = defer_update(http, &interaction).await;
                continue;
            }
            let _ = defer_update(http, &interaction).await;
            return Some(key.to_string());
        }
    })
    .await;
    let Ok(Some(difficulty_key)) = chosen else {
        return Ok(());
    };

    let mut panel = Panel::new(&difficulty_key)?;
    refresh_panel(http, &mut message, owner, &panel, &font, false).await?;
    run_panel(ctx, &mut message, &mut stream, &mut panel, &font).await
}

/// 盤面パネルを現在の状態で編集する。
async fn refresh_panel(
    http: &serenity::Context,
    message: &mut Message,
    owner: u64,
    panel: &Panel,
    font: &Option<TextFont>,
    reveal: bool,
) -> Result<(), Error> {
    let states = board_states(&panel.board, reveal);
    let selected = if reveal { None } else { panel.selected() };
    let png = render_board(&states, selected, tile_for(panel.board.cols), font.as_ref());
    edit_board_panel(
        http,
        message,
        panel_embed(owner, panel),
        panel_components(panel),
        Some(board_attachment(png, BOARD_FILE)),
    )
    .await
}

/// 終了処理（元: BoardPanel._finish）。
async fn finish(
    ctx: Context<'_>,
    message: &mut Message,
    panel: &mut Panel,
    font: &Option<TextFont>,
    cleared: bool,
    status: String,
    seconds: Option<f64>,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let owner = ctx.author().id.get();
    panel.finished = true;
    panel.status = status;
    {
        let recorded = ctx.data().game_records.lock().unwrap().record_sweeper(
            owner as i64,
            &panel.difficulty_key,
            cleared,
            seconds,
        );
        panel.status += &format!(
            "\n{}",
            format_sweeper_line(&recorded.entry, recorded.best_updated, panel.label())
        );
    }
    refresh_panel(http, message, owner, panel, font, true).await
}

/// 盤面パネルの操作ループ（600秒）。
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
            "minesweeper:x" => {
                panel.sel_col = select_value(&interaction).and_then(|v| v.parse().ok());
                let _ = defer_update(http, &interaction).await;
                refresh_panel(http, message, owner, panel, font, false).await?;
            }
            "minesweeper:y" => {
                panel.sel_row = select_value(&interaction).and_then(|v| v.parse().ok());
                let _ = defer_update(http, &interaction).await;
                refresh_panel(http, message, owner, panel, font, false).await?;
            }
            "minesweeper:flag" => {
                panel.flag_mode = !panel.flag_mode;
                let _ = defer_update(http, &interaction).await;
                refresh_panel(http, message, owner, panel, font, false).await?;
            }
            "minesweeper:act" => {
                let Some(sel) = panel.selected() else {
                    let _ =
                        respond_ephemeral(http, &interaction, "先にXとYを選んでください。").await;
                    continue;
                };
                let _ = defer_update(http, &interaction).await;
                if panel.flag_mode {
                    panel.board.toggle_flag(sel);
                    refresh_panel(http, message, owner, panel, font, false).await?;
                    continue;
                }
                let was_started = panel.board.started;
                panel.board.open(sel);
                if panel.board.started && !was_started {
                    panel.started_at = Some(Instant::now());
                }
                if panel.board.exploded.is_some() {
                    finish(
                        ctx,
                        message,
                        panel,
                        font,
                        false,
                        "💥 地雷を踏んでしまいました…".to_string(),
                        None,
                    )
                    .await?;
                } else if panel.board.cleared {
                    let seconds = panel.started_at.map(|t| t.elapsed().as_secs_f64());
                    let status = match seconds {
                        Some(s) => format!("🎉 クリア！タイム: **{s:.1}秒**"),
                        None => "🎉 クリア！".to_string(),
                    };
                    finish(ctx, message, panel, font, true, status, seconds).await?;
                } else {
                    refresh_panel(http, message, owner, panel, font, false).await?;
                }
            }
            "minesweeper:giveup" => {
                let _ = defer_update(http, &interaction).await;
                finish(
                    ctx,
                    message,
                    panel,
                    font,
                    false,
                    "🏳️ あきらめました。地雷の位置を表示します。".to_string(),
                    None,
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

    fn panel_with_mines() -> Panel {
        let mut panel = Panel::new("easy").unwrap();
        panel.board.started = true;
        panel.board.mines = [(0, 4), (3, 0), (1, 3)].into_iter().collect();
        panel.board.mine_total = 3;
        panel
    }

    #[test]
    fn tile_for_table() {
        assert_eq!(tile_for(5), 52);
        assert_eq!(tile_for(9), 44);
        assert_eq!(tile_for(16), 34);
    }

    #[test]
    fn coord_text() {
        assert_eq!(coord(0, 0), "X=A, Y=1");
        assert_eq!(coord(4, 3), "X=E, Y=4");
    }

    #[test]
    fn board_states_kinds() {
        let mut panel = panel_with_mines();
        panel.board.open((2, 4));
        panel.board.toggle_flag((0, 4));
        let states = board_states(&panel.board, false);
        // (1,3) の地雷が隣接するので数字1のマスとして開く（フラッドフィルなし）。
        assert_eq!(states[2][4], CellState::Open(1));
        assert_eq!(states[0][4], CellState::Flag);
        assert_eq!(states[0][0], CellState::Hidden);
        // 終了時の公開では旗のない地雷が Mine になる。
        let revealed = board_states(&panel.board, true);
        assert_eq!(revealed[3][0], CellState::Mine);
        assert_eq!(revealed[0][4], CellState::Mine);
    }

    #[test]
    fn body_text_lines() {
        let mut panel = Panel::new("normal").unwrap();
        let body = body_text(42, &panel);
        assert_eq!(
            body,
            "<@42> の盤面（ふつう: 5列×4行）です。残りの地雷の目安: **6**"
        );
        panel.sel_col = Some(1);
        panel.sel_row = Some(2);
        panel.flag_mode = true;
        let body = body_text(42, &panel);
        assert!(body.contains("選択中: **X=B, Y=3**（旗モード）"));
        panel.status = "状態".to_string();
        assert!(body_text(42, &panel).ends_with("\n状態"));
    }

    #[test]
    fn render_board_png_size() {
        let panel = panel_with_mines();
        let states = board_states(&panel.board, false);
        let bytes = render_board(&states, Some((1, 1)), tile_for(5), None);
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let img = image::load_from_memory(&bytes).unwrap();
        // head 52 + 5列×52 + PAD 12 = 324、head 52 + 4行×52 + 12 = 272
        assert_eq!((img.width(), img.height()), (324, 272));
    }

    #[test]
    fn difficulty_components_labels() {
        let rows = difficulty_components();
        let debug = format!("{:?}", rows[0]);
        assert!(debug.contains("かんたん（5×4・地雷4）"));
        assert!(debug.contains("エキスパート（16×12・地雷35）"));
    }
}
