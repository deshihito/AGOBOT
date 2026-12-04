//! アゴ遺跡の秘宝の Discord 配線。
//! 元: core/game/ruins/cog.py
//!
//! Python 版は /game ハブから `start_recruit` が呼ばれ、自前ロビー
//! （60秒・3〜8人）で集まった参加者で始める。ここでは `/ruins`
//! スラッシュコマンドから共通ロビーで同じ進行を行う。
//! 各ラウンドはカードを1枚めくり、「進む／帰る」を30秒で選ぶ
//! チキンレース（未選択は「帰る」扱い）。全5ラウンド。
//! 最終結果の勝者（同点含む）は party_ranking へ記録する。
//!
//! TODO(未移植への依存):
//! - 道の画像は Python 版が PIL（render_tiles）で描くのに対し、
//!   ここでは shared/image 基盤でタイルを描画する（色・文字は同一）。
//! - パネルは Components V2 の代替として Embed＋ボタン/画像で送る。

use std::time::Duration;

use image::RgbaImage;
use imageproc::drawing::draw_filled_rect_mut;
use imageproc::rect::Rect;
use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, CreateActionRow, CreateButton, CreateEmbed, CreateMessage, EditMessage,
};

use crate::features::{Context, Error};
use crate::logic::game::ruins::{
    Card, Phase, ResolveOutcome, RevealEvent, RoundEnd, RuinsGame, TOTAL_ROUNDS,
};
use crate::shared::image::{draw_text_centered, rgba, to_png_bytes, TextFont};

use super::board::{board_attachment, load_board_font};
use super::lobby::respond_ephemeral;
use super::party::{names_of, record_wins, recruit, run_guarded};

pub const GAME_ID: &str = "ruins";
const RECRUIT_SECONDS: u64 = 60;
const DECIDE_SECONDS: u64 = 30;
const MIN_PLAYERS: usize = 3;
const MAX_PLAYERS: usize = 8;
const PATH_FILE: &str = "ruins_path.png";

// ---------------------------------------------------------------------------
// 道の描画（元: path_png / render_tiles。描画で代替）
// ---------------------------------------------------------------------------

fn hazard_tile(name: &str) -> (&'static str, (u8, u8, u8)) {
    match name {
        "落石" => ("落", (121, 85, 72)),
        "毒蛇" => ("蛇", (104, 159, 56)),
        "大蜘蛛" => ("蛛", (84, 110, 122)),
        "炎" => ("炎", (229, 115, 115)),
        "ミイラ" => ("ミ", (161, 136, 127)),
        _ => ("危", (120, 120, 120)),
    }
}

fn tile_of(card: &Card) -> (String, (u8, u8, u8)) {
    match card {
        Card::Treasure(value) => (value.to_string(), (0, 150, 136)),
        Card::Artifact(_) => ("秘".to_string(), (255, 193, 7)),
        Card::Hazard(name) => {
            let (label, color) = hazard_tile(name);
            (label.to_string(), color)
        }
    }
}

/// 道の PNG（10タイル/行、タイル56px、上にタイトル帯）。
pub fn render_path(game: &RuinsGame, font: Option<&TextFont>) -> Vec<u8> {
    let tile: u32 = 56;
    let title_h: u32 = 40;
    let tiles: Vec<(String, (u8, u8, u8))> = if game.path.is_empty() {
        vec![("・".to_string(), (60, 60, 60))]
    } else {
        game.path.iter().map(tile_of).collect()
    };
    let rows = tiles.len().div_ceil(10).max(1) as u32;
    let cols = 10u32;
    let width = cols * tile;
    let height = title_h + rows * tile;
    let mut img = RgbaImage::from_pixel(width, height, rgba((24, 26, 32)));
    if let Some(font) = font {
        draw_text_centered(
            &mut img,
            (width / 2) as i32,
            (title_h / 2) as i32,
            &format!("探検の道（ラウンド{}）", game.round_index + 1),
            font,
            24.0,
            rgba((230, 232, 238)),
        );
    }
    for (i, (label, color)) in tiles.iter().enumerate() {
        let x = (i as u32 % cols) * tile;
        let y = title_h + (i as u32 / cols) * tile;
        draw_filled_rect_mut(
            &mut img,
            Rect::at(x as i32 + 2, y as i32 + 2).of_size(tile - 4, tile - 4),
            rgba(*color),
        );
        if let Some(font) = font {
            draw_text_centered(
                &mut img,
                (x + tile / 2) as i32,
                (y + tile / 2) as i32,
                label,
                font,
                26.0,
                rgba((255, 255, 255)),
            );
        }
    }
    to_png_bytes(&img)
}

// ---------------------------------------------------------------------------
// 文面
// ---------------------------------------------------------------------------

/// ラウンド終了イベントの文（Python 版 event_text の round_end）。
pub fn round_end_text(event: &RoundEnd) -> String {
    let mut base = format!("🏁 ラウンド{}終了: {}", event.round, event.reason);
    if let Some(lost) = &event.lost {
        let mut pairs: Vec<(&u64, &i32)> = lost.iter().collect();
        pairs.sort_by_key(|(uid, _)| **uid);
        let joined = pairs
            .iter()
            .filter(|(_, v)| **v != 0)
            .map(|(uid, v)| format!("<@{uid}>:-{v}"))
            .collect::<Vec<_>>()
            .join("、");
        if !joined.is_empty() {
            base += &format!("\n没収: {joined}");
        }
    }
    base
}

/// めくりイベントの文（Python 版 event_text）。
pub fn event_text(event: &RevealEvent) -> String {
    match event {
        RevealEvent::Treasure {
            value,
            share,
            path_gems,
        } => format!("💎 宝石 {value}！ 中の全員で山分け（1人 +{share}、道に {path_gems} 残り）"),
        RevealEvent::Artifact { value } => {
            format!("🏺 秘宝（{value}点）が道に現れました。1人だけで帰ると全部もらえます。")
        }
        RevealEvent::Hazard { value, .. } => {
            format!("⚠️ 危険「{value}」が現れました。もう1枚出るとバーストです。")
        }
        RevealEvent::RoundEnd(end) => round_end_text(end),
    }
}

// ---------------------------------------------------------------------------
// 進行
// ---------------------------------------------------------------------------

/// アゴ遺跡の秘宝を始めます（元: Ruins.start_recruit）
#[poise::command(slash_command, rename = "ruins")]
pub async fn ruins(ctx: Context<'_>) -> Result<(), Error> {
    run_guarded(ctx, GAME_ID, run_session(ctx)).await
}

async fn run_session(ctx: Context<'_>) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let channel_id = ctx.channel_id();
    let guild_id = ctx.guild_id().map(|g| g.get()).unwrap_or(0);
    let Some(members) = recruit(
        ctx,
        "🏺 アゴ遺跡の秘宝 参加者募集",
        &format!(
            "進むか帰るかを選ぶチキンレースです（{MIN_PLAYERS}〜{MAX_PLAYERS}名、{TOTAL_ROUNDS}ラウンド）。"
        ),
        RECRUIT_SECONDS,
        MIN_PLAYERS,
        MAX_PLAYERS,
    )
    .await?
    else {
        return Ok(());
    };
    let _names = names_of(&members);
    let ids: Vec<u64> = members.iter().map(|m| m.user_id).collect();
    let Ok(mut game) = RuinsGame::new(&ids) else {
        return Ok(());
    };
    let font = load_board_font();
    let mut rng = rand::rngs::StdRng::from_entropy();

    while !game.game_finished() {
        game.start_round(&mut rng);
        if game.game_finished() {
            break;
        }
        let banked_line = game
            .players
            .iter()
            .map(|uid| format!("<@{uid}>:{}", game.banked.get(uid).copied().unwrap_or(0)))
            .collect::<Vec<_>>()
            .join("、");
        channel_id
            .send_message(
                http,
                CreateMessage::new().embed(
                    CreateEmbed::new()
                        .title(format!("ラウンド{} 開始", game.round_index + 1))
                        .description(format!(
                            "探検隊が遺跡に入ります。確定済みの宝石: {banked_line}"
                        )),
                ),
            )
            .await?;
        while game.phase == Phase::Decide && !game.in_ruin.is_empty() {
            let event = game.reveal();
            let is_round_end = matches!(event, RevealEvent::RoundEnd(_));
            channel_id
                .send_message(
                    http,
                    CreateMessage::new()
                        .embed(
                            CreateEmbed::new()
                                .title("探検の道")
                                .description(event_text(&event))
                                .image(format!("attachment://{PATH_FILE}")),
                        )
                        .add_file(board_attachment(
                            render_path(&game, font.as_ref()),
                            PATH_FILE,
                        )),
                )
                .await?;
            if is_round_end {
                break;
            }
            decision_phase(ctx, &mut game).await?;
            match game.resolve_decisions(false) {
                ResolveOutcome::Continue {
                    leavers, gained, ..
                } => {
                    if !leavers.is_empty() {
                        let line = leavers
                            .iter()
                            .map(|uid| {
                                format!("<@{uid}>:+{}", gained.get(uid).copied().unwrap_or(0))
                            })
                            .collect::<Vec<_>>()
                            .join("、");
                        channel_id
                            .send_message(
                                http,
                                CreateMessage::new().embed(
                                    CreateEmbed::new()
                                        .title("帰還")
                                        .description(format!("帰った人: {line}")),
                                ),
                            )
                            .await?;
                    }
                }
                ResolveOutcome::RoundEnd(end) => {
                    channel_id
                        .send_message(
                            http,
                            CreateMessage::new().embed(
                                CreateEmbed::new()
                                    .title("ラウンド終了")
                                    .description(round_end_text(&end)),
                            ),
                        )
                        .await?;
                    break;
                }
            }
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }

    let mut rows: Vec<(u64, i32)> = game
        .players
        .iter()
        .map(|uid| (*uid, game.banked.get(uid).copied().unwrap_or(0)))
        .collect();
    rows.sort_by_key(|(_, v)| std::cmp::Reverse(*v));
    let text = rows
        .iter()
        .enumerate()
        .map(|(i, (uid, v))| format!("{}. <@{uid}> — {v}個", i + 1))
        .collect::<Vec<_>>()
        .join("\n");
    channel_id
        .send_message(
            http,
            CreateMessage::new().embed(
                CreateEmbed::new()
                    .title("🏆 アゴ遺跡の秘宝 最終結果")
                    .description(text),
            ),
        )
        .await?;
    let winners = game.winners();
    record_wins(ctx.data(), guild_id, GAME_ID, &winners);
    Ok(())
}

/// 「進む？ 帰る？」の選択フェーズ（元: _decision_phase）。
async fn decision_phase(ctx: Context<'_>, game: &mut RuinsGame) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let mut in_ruin: Vec<u64> = game.in_ruin.iter().cloned().collect();
    in_ruin.sort_unstable();
    let status = in_ruin
        .iter()
        .map(|uid| {
            format!(
                "<@{uid}>:所持{}",
                game.carrying.get(uid).copied().unwrap_or(0)
            )
        })
        .collect::<Vec<_>>()
        .join("、");
    let artifacts = if game.path_artifacts.is_empty() {
        "なし".to_string()
    } else {
        game.path_artifacts
            .iter()
            .map(|v| v.to_string())
            .collect::<Vec<_>>()
            .join("、")
    };
    let mut panel = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(
                    CreateEmbed::new().title("進む？ 帰る？").description(format!(
                        "中にいる人: {status}\n道の端数: {}／秘宝: {artifacts}\n{DECIDE_SECONDS}秒以内に選んでください（未選択は「帰る」扱い）。",
                        game.path_gems
                    )),
                )
                .components(vec![CreateActionRow::Buttons(vec![
                    CreateButton::new("ruins:go")
                        .label("進む")
                        .style(ButtonStyle::Danger),
                    CreateButton::new("ruins:back")
                        .label("帰る")
                        .style(ButtonStyle::Success),
                ])]),
        )
        .await?;
    {
        let mut stream = Box::pin(
            panel
                .await_component_interactions(&shard)
                .timeout(Duration::from_secs(DECIDE_SECONDS))
                .stream(),
        );
        while let Some(interaction) = stream.next().await {
            let go = interaction.data.custom_id == "ruins:go";
            let label = if go { "進む" } else { "帰る" };
            if game.decide(interaction.user.id.get(), go) {
                respond_ephemeral(http, &interaction, &format!("「{label}」を選びました。"))
                    .await?;
            } else {
                respond_ephemeral(http, &interaction, "選べませんでした（中にいない・締切）。")
                    .await?;
            }
            if game.all_decided() {
                break;
            }
        }
    }
    panel
        .edit(http, EditMessage::new().components(vec![]))
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn event_texts() {
        assert_eq!(
            event_text(&RevealEvent::Treasure {
                value: 7,
                share: 2,
                path_gems: 1
            }),
            "💎 宝石 7！ 中の全員で山分け（1人 +2、道に 1 残り）"
        );
        assert!(event_text(&RevealEvent::Hazard {
            value: "炎",
            count: 1
        })
        .contains("危険「炎」"));
    }

    #[test]
    fn round_end_text_with_lost() {
        let end = RoundEnd {
            reason: "バースト".to_string(),
            round: 2,
            lost: Some(HashMap::from([(9u64, 3), (5u64, 0)])),
            hazard: Some("炎"),
        };
        assert_eq!(
            round_end_text(&end),
            "🏁 ラウンド2終了: バースト\n没収: <@9>:-3"
        );
    }

    #[test]
    fn render_path_png() {
        let mut game = RuinsGame::new(&[1, 2, 3]).unwrap();
        let mut rng = rand::rngs::StdRng::seed_from_u64(7);
        game.start_round(&mut rng);
        game.reveal();
        let bytes = render_path(&game, None);
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    }
}
