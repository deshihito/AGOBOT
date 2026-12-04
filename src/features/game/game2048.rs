//! 2048 の Discord 配線。
//! 元: core/game/game2048/cog.py
//!
//! Python 版は /game ハブから `start_recruit(interaction)` が呼ばれ、
//! 即座に盤面パネル（900秒）を出す。ここでは `/game2048`
//! スラッシュコマンドから同じ進行を行う。
//! 盤面は PIL 版（core/game/hub/board_image.render_2048）と同じ
//! 配色の PNG を shared/image 基盤で描き、操作は方向ボタン。
//! スコアと最大タイルは game_records に記録する。
//!
//! パネルは Components V2 の代替として Embed＋ボタンで送る。

use std::time::{Duration, Instant};

use image::RgbaImage;
use poise::futures_util::{Stream, StreamExt};
use poise::serenity_prelude as serenity;
use rand::rngs::StdRng;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed, CreateMessage,
    Message,
};

use crate::features::{Context, Error};
use crate::logic::game::game2048::{Direction, Game2048};
use crate::logic::game::hub::records::format_2048_line;
use crate::shared::image::{draw_text_centered, rgba, to_png_bytes, TextFont};

use super::board::{board_attachment, defer_update, edit_board_panel, load_board_font};
use super::lobby::respond_ephemeral;

pub const GAME_ID: &str = "game2048";
const BOARD_FILE: &str = "board.png";
const PANEL_SECONDS: u64 = 900;
const TILE: u32 = 96;
const GAP: u32 = 10;
const PAD: u32 = 10;

// ---------------------------------------------------------------------------
// 盤面描画（元: core/game/hub/board_image.render_2048）
// ---------------------------------------------------------------------------

/// タイルの背景色（Python 版 TILE2048_COLORS）。
pub fn tile_color(value: u32) -> (u8, u8, u8) {
    match value {
        0 => (205, 193, 180),
        2 => (238, 228, 218),
        4 => (237, 224, 200),
        8 => (242, 177, 121),
        16 => (245, 149, 99),
        32 => (246, 124, 95),
        64 => (246, 94, 59),
        128 => (237, 207, 114),
        256 => (237, 204, 97),
        512 => (237, 200, 80),
        1024 => (237, 197, 63),
        2048 => (237, 194, 46),
        _ => (62, 58, 50),
    }
}

fn fill_rect(img: &mut RgbaImage, x: u32, y: u32, w: u32, h: u32, color: (u8, u8, u8)) {
    for py in y..y + h {
        for px in x..x + w {
            img.put_pixel(px, py, rgba(color));
        }
    }
}

/// 盤面 PNG（4×4、タイル 96px）。
pub fn render_board(board: &[[u32; 4]; 4], font: Option<&TextFont>) -> Vec<u8> {
    let size = PAD * 2 + TILE * 4 + GAP * 3;
    let mut img = RgbaImage::from_pixel(size, size, rgba((187, 173, 160)));
    for (r, row) in board.iter().enumerate() {
        for (c, &value) in row.iter().enumerate() {
            let x = PAD + c as u32 * (TILE + GAP);
            let y = PAD + r as u32 * (TILE + GAP);
            fill_rect(&mut img, x, y, TILE, TILE, tile_color(value));
            if value > 0 {
                if let Some(font) = font {
                    let digits = value.to_string().len();
                    let text_size = if digits <= 2 {
                        40.0
                    } else if digits == 3 {
                        34.0
                    } else {
                        28.0
                    };
                    let color = if value <= 4 {
                        (119, 110, 101)
                    } else {
                        (249, 246, 242)
                    };
                    draw_text_centered(
                        &mut img,
                        (x + TILE / 2) as i32,
                        (y + TILE / 2) as i32,
                        &value.to_string(),
                        font,
                        text_size,
                        rgba(color),
                    );
                }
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
    pub game: Game2048<StdRng>,
    pub announced_2048: bool,
    pub finished: bool,
    pub status: String,
}

/// パネル本文（Python 版 BoardPanel._body_text）。
pub fn body_text(owner: u64, panel: &Panel) -> String {
    let game = &panel.game;
    let mut lines = vec![format!(
        "<@{owner}> の 2048 です。スコア: **{}**／最大タイル: **{}**／手数: {}",
        game.score,
        game.max_tile(),
        game.moves
    )];
    if !panel.status.is_empty() {
        lines.push(panel.status.clone());
    }
    lines.join("\n")
}

fn panel_embed(owner: u64, panel: &Panel) -> CreateEmbed {
    CreateEmbed::new()
        .title("🔢 2048")
        .description(body_text(owner, panel))
        .image(format!("attachment://{BOARD_FILE}"))
}

fn panel_components(panel: &Panel) -> Vec<CreateActionRow> {
    if panel.finished {
        return vec![];
    }
    let blank = |id: &str| {
        CreateButton::new(id)
            .label("　")
            .style(ButtonStyle::Secondary)
            .disabled(true)
    };
    vec![
        CreateActionRow::Buttons(vec![
            blank("g2048:blank1"),
            CreateButton::new("g2048:up")
                .label("⬆ 上")
                .style(ButtonStyle::Primary),
            blank("g2048:blank2"),
        ]),
        CreateActionRow::Buttons(vec![
            CreateButton::new("g2048:left")
                .label("⬅ 左")
                .style(ButtonStyle::Primary),
            CreateButton::new("g2048:down")
                .label("⬇ 下")
                .style(ButtonStyle::Primary),
            CreateButton::new("g2048:right")
                .label("➡ 右")
                .style(ButtonStyle::Primary),
        ]),
        CreateActionRow::Buttons(vec![CreateButton::new("g2048:quit")
            .label("終了する")
            .style(ButtonStyle::Danger)]),
    ]
}

// ---------------------------------------------------------------------------
// 進行
// ---------------------------------------------------------------------------

/// 2048 を進行します（元: Game2048Cog.start_recruit）
#[poise::command(slash_command, rename = "game2048")]
pub async fn game2048(ctx: Context<'_>) -> Result<(), Error> {
    start_from_hub(ctx).await
}

/// ハブからの開始（スラッシュコマンドと同じ進行）。
pub async fn start_from_hub(ctx: Context<'_>) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let owner = ctx.author().id.get();
    let font = load_board_font();
    let mut panel = Panel {
        game: Game2048::new(StdRng::from_entropy()),
        announced_2048: false,
        finished: false,
        status: String::new(),
    };
    let mut message = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(panel_embed(owner, &panel))
                .components(panel_components(&panel))
                .add_file(board_attachment(
                    render_board(&panel.game.board, font.as_ref()),
                    BOARD_FILE,
                )),
        )
        .await?;
    let mut stream = Box::pin(message.await_component_interactions(&shard).stream());
    run_panel(ctx, &mut message, &mut stream, &mut panel, &font).await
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
            render_board(&panel.game.board, font.as_ref()),
            BOARD_FILE,
        )),
    )
    .await
}

/// 終了処理（元: BoardPanel._finish）。
async fn finish(
    ctx: Context<'_>,
    message: &mut Message,
    panel: &mut Panel,
    font: &Option<TextFont>,
    status: String,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let owner = ctx.author().id.get();
    panel.finished = true;
    panel.status = status;
    {
        let recorded = ctx.data().game_records.lock().unwrap().record_2048(
            owner as i64,
            panel.game.score as i64,
            panel.game.max_tile() as i64,
        );
        panel.status += &format!(
            "\n{}",
            format_2048_line(
                &recorded.entry,
                recorded.best_updated,
                panel.game.score as i64,
                panel.game.max_tile() as i64,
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
        let direction = match interaction.data.custom_id.as_str() {
            "g2048:up" => Some(Direction::Up),
            "g2048:down" => Some(Direction::Down),
            "g2048:left" => Some(Direction::Left),
            "g2048:right" => Some(Direction::Right),
            "g2048:quit" => {
                let _ = defer_update(http, &interaction).await;
                finish(ctx, message, panel, font, "⏹ 終了しました。".to_string()).await?;
                continue;
            }
            _ => None,
        };
        let Some(direction) = direction else {
            let _ = defer_update(http, &interaction).await;
            continue;
        };
        let _ = defer_update(http, &interaction).await;
        // Python 版は status を毎手組み立て直す（前回の注記は残らない）。
        let mut status = if panel.game.move_dir(direction) {
            String::new()
        } else {
            "その方向には動かせません。".to_string()
        };
        if panel.game.won && !panel.announced_2048 {
            panel.announced_2048 = true;
            status += "\n🎉 2048 に到達しました！このまま続けられます。";
        }
        if panel.game.game_over() {
            finish(
                ctx,
                message,
                panel,
                font,
                "🏁 ゲームオーバーです。".to_string(),
            )
            .await?;
        } else {
            panel.status = status;
            refresh_panel(http, message, owner, panel, font).await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    #[test]
    fn tile_color_table() {
        assert_eq!(tile_color(0), (205, 193, 180));
        assert_eq!(tile_color(2), (238, 228, 218));
        assert_eq!(tile_color(2048), (237, 194, 46));
        assert_eq!(tile_color(4096), (62, 58, 50));
    }

    #[test]
    fn body_text_lines() {
        let mut game = Game2048::with_board(
            [[2, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 4]],
            rand::rngs::StdRng::seed_from_u64(1),
        );
        game.score = 10;
        game.moves = 3;
        let panel = Panel {
            game,
            announced_2048: false,
            finished: false,
            status: String::new(),
        };
        assert_eq!(
            body_text(9, &panel),
            "<@9> の 2048 です。スコア: **10**／最大タイル: **4**／手数: 3"
        );
    }

    #[test]
    fn render_board_png_size() {
        let board = [[2, 4, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 2048]];
        let bytes = render_board(&board, None);
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let img = image::load_from_memory(&bytes).unwrap();
        // PAD 10×2 + 96×4 + GAP 10×3 = 434
        assert_eq!((img.width(), img.height()), (434, 434));
    }

    #[test]
    fn components_have_directions() {
        let panel = Panel {
            game: Game2048::new(rand::rngs::StdRng::seed_from_u64(1)),
            announced_2048: false,
            finished: false,
            status: String::new(),
        };
        let debug = format!("{:?}", panel_components(&panel));
        assert!(debug.contains("g2048:up"));
        assert!(debug.contains("g2048:quit"));
        let finished = Panel {
            finished: true,
            ..panel
        };
        assert!(panel_components(&finished).is_empty());
    }
}
