//! 星か爆弾かの Discord 配線。
//! 元: core/game/hoshi/cog.py
//!
//! Python 版は /game ハブから `start_recruit` が呼ばれ、自前ロビー
//! （60秒・3〜6人）で集まった参加者で始める。ここでは `/hoshi`
//! スラッシュコマンドから共通ロビーで同じ進行を行う。
//! 進行はフェーズごとのパネル（配置→競り→めくり）をボタンで駆動する。
//! 勝者は party_ranking へ記録する。
//!
//! TODO(未移植への依存):
//! - 盤面画像は Python 版が専用レンダラ（render_hoshi_board）で描くのに
//!   対し、ここでは shared/image 基盤で伏せ枚数と公開済みの種類を
//!   タイル表示する（公開情報の意味は同一）。
//! - パネルは Components V2 の代替として Embed＋ボタン/画像で送る。
//! - Python 版はフェーズパネルの表示期限（120秒）が切れると操作を
//!   受け付けなくなるが、ここでは期限切れでパネルを出し直して
//!   対局を継続する。

use std::time::Duration;

use image::RgbaImage;
use imageproc::drawing::draw_filled_rect_mut;
use imageproc::rect::Rect;
use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed, CreateMessage,
    CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption, EditMessage, Message,
};

use crate::features::{Context, Error};
use crate::logic::game::hoshi::{HoshiGame, Phase, BOMB, FLOWER};
use crate::shared::image::{draw_text, draw_text_centered, rgba, to_png_bytes, TextFont};

use super::board::{board_attachment, defer_update, load_board_font};
use super::lobby::{respond_ephemeral, start_ephemeral};
use super::party::{record_wins, recruit, run_guarded};

pub const GAME_ID: &str = "hoshi";
const RECRUIT_SECONDS: u64 = 60;
const PHASE_SECONDS: u64 = 120;
const MIN_PLAYERS: usize = 3;
const MAX_PLAYERS: usize = 6;
const BOARD_FILE: &str = "hoshi_board.png";

// ---------------------------------------------------------------------------
// 盤面描画（元: render_hoshi_board。描画で代替）
// ---------------------------------------------------------------------------

/// 盤面 PNG。各プレイヤー行に伏せタイル（濃色）と公開済みタイルを並べる。
pub fn render_board(game: &HoshiGame, font: Option<&TextFont>) -> Vec<u8> {
    let row_h: u32 = 64;
    let tile: u32 = 44;
    let label_w: u32 = 300;
    let max_tiles = game
        .players
        .iter()
        .map(|uid| {
            game.stacks.get(uid).map(|s| s.len()).unwrap_or(0)
                + game.flipped.iter().filter(|(o, _)| o == uid).count()
        })
        .max()
        .unwrap_or(0) as u32;
    let width = label_w + (max_tiles + 1) * (tile + 6) + 12;
    let height = game.players.len() as u32 * row_h + 12;
    let mut img = RgbaImage::from_pixel(width.max(360), height, rgba((24, 26, 32)));
    for (i, uid) in game.players.iter().enumerate() {
        let y = 6 + i as u32 * row_h;
        let eliminated = game.eliminated.contains(uid);
        let label = if eliminated {
            format!("プレイヤー{}（脱落）", i + 1)
        } else {
            format!(
                "プレイヤー{}（成功{}/2）",
                i + 1,
                game.wins.get(uid).copied().unwrap_or(0)
            )
        };
        if let Some(font) = font {
            draw_text(
                &mut img,
                10,
                (y + 10) as i32,
                &label,
                font,
                24.0,
                rgba((230, 232, 238)),
            );
        }
        let mut x = label_w;
        for _ in 0..game.stacks.get(uid).map(|s| s.len()).unwrap_or(0) {
            draw_filled_rect_mut(
                &mut img,
                Rect::at(x as i32, (y + 8) as i32).of_size(tile, tile),
                rgba((70, 76, 92)),
            );
            x += tile + 6;
        }
        for (_, kind) in game.flipped.iter().filter(|(o, _)| o == uid) {
            let (label, color) = if *kind == FLOWER {
                ("星", (255, 193, 7))
            } else {
                ("爆", (160, 60, 50))
            };
            draw_filled_rect_mut(
                &mut img,
                Rect::at(x as i32, (y + 8) as i32).of_size(tile, tile),
                rgba(color),
            );
            if let Some(font) = font {
                draw_text_centered(
                    &mut img,
                    (x + tile / 2) as i32,
                    (y + 8 + tile / 2) as i32,
                    label,
                    font,
                    24.0,
                    rgba((255, 255, 255)),
                );
            }
            x += tile + 6;
        }
    }
    to_png_bytes(&img)
}

// ---------------------------------------------------------------------------
// 文面
// ---------------------------------------------------------------------------

/// 状態行（Python 版 status_text）。
pub fn status_text(game: &HoshiGame) -> String {
    game.players
        .iter()
        .map(|uid| {
            let stack = game.stacks.get(uid).map(|s| s.len()).unwrap_or(0);
            let mark = if game.eliminated.contains(uid) {
                "💀脱落".to_string()
            } else {
                let rest = game.owned.get(uid).map(|o| o.total()).unwrap_or(0) + stack as i32;
                format!(
                    "成功{}/2・残り{}枚",
                    game.wins.get(uid).copied().unwrap_or(0),
                    rest
                )
            };
            format!("<@{uid}>: 伏せ{stack}枚（{mark}）")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// フェーズ見出しと本文（Python 版 _phase_panel）。
pub fn phase_panel(game: &HoshiGame) -> (String, String) {
    let status = status_text(game);
    match game.phase {
        Phase::Place => (
            "⭐ 星か爆弾か 配置フェーズ".to_string(),
            format!(
                "{status}\n\n手番は <@{}> です。「星を置く/爆弾を置く」か、自分の山が1枚以上あれば「挑戦する」で競りを開始できます。中身は他の人には分かりません。",
                game.current().unwrap_or(0)
            ),
        ),
        Phase::Bid => (
            "🔨 競り".to_string(),
            format!(
                "{status}\n\n現在の宣言は **{}枚**（<@{}>）。手番は <@{}> です。「+1で競る」か「パス」を選んでください。",
                game.bid_amount,
                game.challenger.unwrap_or(0),
                game.current().unwrap_or(0)
            ),
        ),
        Phase::Reveal => {
            let flipped = game
                .flipped
                .iter()
                .map(|(_, kind)| if *kind == FLOWER { "⭐" } else { "💣" })
                .collect::<Vec<_>>()
                .join(" ");
            (
                "🎲 めくり".to_string(),
                format!(
                    "{status}\n\n<@{}> が {}枚に挑戦中。めくったもの: {}\nまず自分の山から、無くなったら「めくる相手を選ぶ」で他人の山をめくります。",
                    game.challenger.unwrap_or(0),
                    game.bid_amount,
                    if flipped.is_empty() { "なし".to_string() } else { flipped }
                ),
            )
        }
        Phase::Done => ("⭐ 星か爆弾か".to_string(), status),
    }
}

fn phase_components(game: &HoshiGame) -> Vec<CreateActionRow> {
    match game.phase {
        Phase::Place => vec![CreateActionRow::Buttons(vec![
            CreateButton::new("hoshi:star")
                .label("星を置く")
                .style(ButtonStyle::Primary),
            CreateButton::new("hoshi:bomb")
                .label("爆弾を置く")
                .style(ButtonStyle::Danger),
            CreateButton::new("hoshi:challenge")
                .label("挑戦する")
                .style(ButtonStyle::Success),
        ])],
        Phase::Bid => vec![CreateActionRow::Buttons(vec![
            CreateButton::new("hoshi:raise")
                .label("+1で競る")
                .style(ButtonStyle::Primary),
            CreateButton::new("hoshi:pass")
                .label("パス")
                .style(ButtonStyle::Secondary),
        ])],
        Phase::Reveal => vec![CreateActionRow::Buttons(vec![
            CreateButton::new("hoshi:flip_own")
                .label("自分の山をめくる")
                .style(ButtonStyle::Primary),
            CreateButton::new("hoshi:flip_pick")
                .label("めくる相手を選ぶ")
                .style(ButtonStyle::Secondary),
        ])],
        Phase::Done => vec![],
    }
}

fn panel_embed(game: &HoshiGame) -> CreateEmbed {
    let (title, body) = phase_panel(game);
    CreateEmbed::new()
        .title(title)
        .description(body)
        .image(format!("attachment://{BOARD_FILE}"))
}

// ---------------------------------------------------------------------------
// 進行
// ---------------------------------------------------------------------------

/// 星か爆弾かを始めます（元: Hoshi.start_recruit）
#[poise::command(slash_command, rename = "hoshi")]
pub async fn hoshi(ctx: Context<'_>) -> Result<(), Error> {
    run_guarded(ctx, GAME_ID, run_session(ctx)).await
}

async fn run_session(ctx: Context<'_>) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let guild_id = ctx.guild_id().map(|g| g.get()).unwrap_or(0);
    let Some(members) = recruit(
        ctx,
        "⭐ 星か爆弾か 参加者募集",
        "伏せたディスクをめくるブラフ＆競りゲームです（3〜6名）。",
        RECRUIT_SECONDS,
        MIN_PLAYERS,
        MAX_PLAYERS,
    )
    .await?
    else {
        return Ok(());
    };
    let ids: Vec<u64> = members.iter().map(|m| m.user_id).collect();
    let Ok(mut game) = HoshiGame::new(&ids) else {
        return Ok(());
    };
    let font = load_board_font();
    let mut rng = rand::rngs::StdRng::from_entropy();
    let mut panel = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(panel_embed(&game))
                .components(phase_components(&game))
                .add_file(board_attachment(
                    render_board(&game, font.as_ref()),
                    BOARD_FILE,
                )),
        )
        .await?;
    let mut stream = Box::pin(panel.await_component_interactions(&shard).stream());
    while game.phase != Phase::Done {
        let next = tokio::time::timeout(Duration::from_secs(PHASE_SECONDS), stream.next()).await;
        let Ok(Some(interaction)) = next else {
            // 表示期限切れはパネルを出し直して継続する（TODO 参照）。
            refresh_panel(http, &mut panel, &game, &font).await?;
            continue;
        };
        let uid = interaction.user.id.get();
        match interaction.data.custom_id.as_str() {
            "hoshi:star" | "hoshi:bomb" => {
                let kind = if interaction.data.custom_id == "hoshi:star" {
                    FLOWER
                } else {
                    BOMB
                };
                if game.place(uid, kind) {
                    let label = if kind == FLOWER { "星" } else { "爆弾" };
                    respond_ephemeral(http, &interaction, &format!("{label}を伏せて置きました。"))
                        .await?;
                    refresh_panel(http, &mut panel, &game, &font).await?;
                } else {
                    respond_ephemeral(
                        http,
                        &interaction,
                        "置けませんでした（手番でない・その種類を持っていない）。",
                    )
                    .await?;
                }
            }
            "hoshi:challenge" => {
                let stack = game.stacks.get(&uid).map(|s| s.len()).unwrap_or(0);
                if game.current() != Some(uid) || stack == 0 {
                    respond_ephemeral(
                        http,
                        &interaction,
                        "挑戦できるのは、自分の山が1枚以上ある手番の人だけです。",
                    )
                    .await?;
                    continue;
                }
                let total = game.total_on_table();
                if let Some(amount) = pick_amount(http, &shard, &interaction, uid, total).await? {
                    if game.challenge(uid, amount) {
                        channel_id
                            .send_message(
                                http,
                                CreateMessage::new()
                                    .content(format!("挑戦！ {amount}枚で競り開始。")),
                            )
                            .await?;
                        refresh_panel(http, &mut panel, &game, &font).await?;
                    }
                }
            }
            "hoshi:raise" => {
                let next_amount = game.bid_amount + 1;
                if game.raise_bid(uid, next_amount) {
                    respond_ephemeral(
                        http,
                        &interaction,
                        &format!("{}枚に競り上げました。", game.bid_amount),
                    )
                    .await?;
                    refresh_panel(http, &mut panel, &game, &font).await?;
                } else {
                    respond_ephemeral(
                        http,
                        &interaction,
                        "競れませんでした（手番でない・上限到達）。",
                    )
                    .await?;
                }
            }
            "hoshi:pass" => {
                if game.pass_bid(uid) {
                    respond_ephemeral(http, &interaction, "パスしました。").await?;
                    refresh_panel(http, &mut panel, &game, &font).await?;
                } else {
                    respond_ephemeral(http, &interaction, "パスできませんでした。").await?;
                }
            }
            "hoshi:flip_own" => {
                do_flip(
                    ctx,
                    &mut panel,
                    &interaction,
                    &mut game,
                    uid,
                    uid,
                    &font,
                    &mut rng,
                )
                .await?;
            }
            "hoshi:flip_pick" => {
                if game.challenger != Some(uid) {
                    respond_ephemeral(http, &interaction, "めくれるのは宣言者だけです。").await?;
                    continue;
                }
                if !game.stacks.get(&uid).map(|s| s.is_empty()).unwrap_or(true) {
                    respond_ephemeral(http, &interaction, "まず自分の山からめくってください。")
                        .await?;
                    continue;
                }
                let targets: Vec<u64> = game
                    .players
                    .iter()
                    .cloned()
                    .filter(|t| game.stacks.get(t).map(|s| !s.is_empty()).unwrap_or(false))
                    .collect();
                if targets.is_empty() {
                    respond_ephemeral(http, &interaction, "めくれる山がありません。").await?;
                    continue;
                }
                if let Some(target) =
                    pick_target(http, &shard, &interaction, uid, &game, &targets).await?
                {
                    do_flip(
                        ctx,
                        &mut panel,
                        &interaction,
                        &mut game,
                        uid,
                        target,
                        &font,
                        &mut rng,
                    )
                    .await?;
                }
            }
            _ => {}
        }
    }
    if let Some(winner) = game.winner {
        record_wins(ctx.data(), guild_id, GAME_ID, &[winner]);
        channel_id
            .send_message(
                http,
                CreateMessage::new().embed(
                    CreateEmbed::new()
                        .title("🏆 星か爆弾か 結果")
                        .description(format!("勝者は <@{winner}> です！")),
                ),
            )
            .await?;
    }
    Ok(())
}

async fn refresh_panel(
    http: &serenity::Context,
    panel: &mut Message,
    game: &HoshiGame,
    font: &Option<TextFont>,
) -> Result<(), Error> {
    panel
        .edit(
            http,
            EditMessage::new()
                .embed(panel_embed(game))
                .components(phase_components(game))
                .remove_all_attachments()
                .new_attachment(board_attachment(
                    render_board(game, font.as_ref()),
                    BOARD_FILE,
                )),
        )
        .await?;
    Ok(())
}

/// 挑戦の宣言枚数を ephemeral セレクトで選ぶ（元: on_challenge の Select）。
async fn pick_amount(
    http: &serenity::Context,
    shard: &serenity::ShardMessenger,
    interaction: &ComponentInteraction,
    uid: u64,
    total: i32,
) -> Result<Option<i32>, Error> {
    let options: Vec<CreateSelectMenuOption> = (1..=total)
        .map(|n| CreateSelectMenuOption::new(format!("{n}枚"), n.to_string()))
        .collect();
    let message = start_ephemeral(
        http,
        interaction,
        "何枚めくると宣言しますか",
        vec![CreateActionRow::SelectMenu(CreateSelectMenu::new(
            "hoshi:amount",
            CreateSelectMenuKind::String { options },
        ))],
    )
    .await?;
    let mut stream = Box::pin(
        message
            .await_component_interactions(shard)
            .timeout(Duration::from_secs(60))
            .stream(),
    );
    while let Some(select) = stream.next().await {
        if select.user.id.get() != uid {
            continue;
        }
        if let Some(value) = super::board::select_value(&select) {
            let _ = defer_update(http, &select).await;
            return Ok(value.parse::<i32>().ok());
        }
    }
    Ok(None)
}

/// めくる相手を ephemeral セレクトで選ぶ（元: on_flip_pick の Select）。
async fn pick_target(
    http: &serenity::Context,
    shard: &serenity::ShardMessenger,
    interaction: &ComponentInteraction,
    uid: u64,
    game: &HoshiGame,
    targets: &[u64],
) -> Result<Option<u64>, Error> {
    let options: Vec<CreateSelectMenuOption> = targets
        .iter()
        .map(|t| {
            let index = game.players.iter().position(|p| p == t).unwrap_or(0) + 1;
            CreateSelectMenuOption::new(format!("プレイヤー {index}"), t.to_string())
        })
        .collect();
    let message = start_ephemeral(
        http,
        interaction,
        "誰の山をめくりますか",
        vec![CreateActionRow::SelectMenu(CreateSelectMenu::new(
            "hoshi:target",
            CreateSelectMenuKind::String { options },
        ))],
    )
    .await?;
    let mut stream = Box::pin(
        message
            .await_component_interactions(shard)
            .timeout(Duration::from_secs(60))
            .stream(),
    );
    while let Some(select) = stream.next().await {
        if select.user.id.get() != uid {
            continue;
        }
        if let Some(value) = super::board::select_value(&select) {
            respond_ephemeral(http, &select, "受け付けました。").await?;
            return Ok(value.parse::<u64>().ok());
        }
    }
    Ok(None)
}

/// めくり1回の適用と告知（元: _do_flip）。
#[allow(clippy::too_many_arguments)]
async fn do_flip(
    ctx: Context<'_>,
    panel: &mut Message,
    interaction: &ComponentInteraction,
    game: &mut HoshiGame,
    uid: u64,
    target: u64,
    font: &Option<TextFont>,
    rng: &mut rand::rngs::StdRng,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let channel_id = ctx.channel_id();
    let result = game.flip(uid, target, rng);
    if !result.ok {
        respond_ephemeral(
            http,
            interaction,
            result.reason.unwrap_or("めくれませんでした。"),
        )
        .await?;
        return Ok(());
    }
    let kind = if result.kind == Some(FLOWER) {
        "⭐ 星"
    } else {
        "💣 爆弾"
    };
    respond_ephemeral(http, interaction, &format!("めくったのは {kind} でした。")).await?;
    if result.done {
        if result.success == Some(true) {
            let wins = game.wins.get(&uid).copied().unwrap_or(0);
            channel_id
                .send_message(
                    http,
                    CreateMessage::new().embed(
                        CreateEmbed::new()
                            .title("成功！")
                            .description(format!("🎉 <@{uid}> の挑戦成功（成功{wins}/2）")),
                    ),
                )
                .await?;
        } else {
            let lost = match result.lost {
                Some(kind) if kind == FLOWER => "⭐ 星",
                Some(_) => "💣 爆弾",
                None => "なし",
            };
            channel_id
                .send_message(
                    http,
                    CreateMessage::new().embed(CreateEmbed::new().title("失敗…").description(
                        format!("💥 <@{uid}> は爆弾を踏み、{lost}のディスクを1枚失いました。"),
                    )),
                )
                .await?;
        }
    }
    if game.phase != Phase::Done {
        refresh_panel(http, panel, game, font).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_text_lines() {
        let game = HoshiGame::new(&[1, 2, 3]).unwrap();
        let text = status_text(&game);
        assert!(text.contains("<@1>: 伏せ0枚（成功0/2・残り4枚）"));
    }

    #[test]
    fn render_board_png() {
        let game = HoshiGame::new(&[1, 2, 3]).unwrap();
        let bytes = render_board(&game, None);
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    }
}
