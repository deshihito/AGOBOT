//! ハイ＆ローの Discord 配線。
//! 元: core/game/highlow/cog.py
//!
//! Python 版は /game ハブから `start_recruit(interaction)` が呼ばれ、
//! その場でソロの挑戦が始まる。ここでは `/highlow` スラッシュコマンド
//! から同じ進行を行う。パネルはボタン（高い/低い/やめる、同点時は
//! 続ける/ここでやめる）で操作し、本人以外は押せない。
//! 終了時に連続正解数を game_records へ記録する（Python 版どおり）。
//!
//! TODO(未移植への依存):
//! - カード画像（board_image.render_card_hand）は未配線のため、
//!   パネルはテキスト（カード表記）で代替する（gauge 配線と同じ方針）。

use std::time::Duration;

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed,
    CreateInteractionResponse, CreateInteractionResponseMessage, EditMessage, Message,
};

use rand::SeedableRng;

use crate::features::{Context, Error};
use crate::logic::game::highlow::{card_label, Card, Direction, HighLowGame, Outcome};
use crate::logic::game::hub::records::format_highlow_line;

use super::lobby::respond_ephemeral;

pub const GAME_ID: &str = "highlow";
/// 同点の選択肢の制限時間（秒、Python 版 TIE_SECONDS）。
pub const TIE_SECONDS: u64 = 120;
/// 通常プレイのパネル制限時間（秒、Python 版 GamePanelView の timeout=600）。
pub const PLAY_SECONDS: u64 = 600;

/// パネルの状態（Python 版 HighLowPanel.mode）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Play,
    Tie,
    Done,
}

/// パネル本文（Python 版 game_text）。
pub fn game_text(game: &HighLowGame, owner: u64, status: &str) -> String {
    let mut desc = format!(
        "<@{owner}> の挑戦です。\n今のカード: **{}**\n連続正解: **{}回**／残りの山札: {}枚",
        card_label(&game.current),
        game.streak,
        game.remaining()
    );
    if !status.is_empty() {
        desc += &format!("\n{status}");
    }
    desc
}

/// 正解時のステータス（Python 版 _guess）。
pub fn status_correct(prev: &Card, drawn: &Card, streak: u32) -> String {
    format!(
        "{} → **{}** … 正解！連続 **{}回**。次はこのカードより高い？低い？",
        card_label(prev),
        card_label(drawn),
        streak
    )
}

/// 外れ時のステータス。
pub fn status_wrong(prev: &Card, drawn: &Card, streak: u32) -> String {
    format!(
        "{} → **{}** … 外れ。\n連続正解 **{}回** で終了です。",
        card_label(prev),
        card_label(drawn),
        streak
    )
}

/// 山札を当て切ったときのステータス。
pub fn status_cleared(prev: &Card, drawn: &Card) -> String {
    format!(
        "{} → **{}** … 正解！\n🎉 山札を全部当て切りました！",
        card_label(prev),
        card_label(drawn)
    )
}

/// 同点時のステータス（続行を選べる）。
pub fn status_tie(prev: &Card, drawn: &Card, streak: u32) -> String {
    format!(
        "{} → **{}** … **同じ数字！同点です。**\n引き分けとして、この札を今のカードにして続けられます（連続正解は **{}回** のまま維持）。{}秒以内に選ばないと、ここでやめた扱いになります。",
        card_label(prev),
        card_label(drawn),
        streak,
        TIE_SECONDS
    )
}

/// 同点だが山札が尽きたときのステータス。
pub fn status_tie_last(prev: &Card, drawn: &Card, streak: u32) -> String {
    format!(
        "{} → **{}** … 同じ数字（同点）でしたが、山札が尽きたためここで終了です。\n連続正解 **{}回** でした。",
        card_label(prev),
        card_label(drawn),
        streak
    )
}

/// 同点から続行したときのステータス。
pub fn status_continue(game: &HighLowGame) -> String {
    format!(
        "同点の札 **{}** で続けます。連続正解は **{}回** のまま。次はこのカードより高い？低い？",
        card_label(&game.current),
        game.streak
    )
}

fn panel_embed(game: &HighLowGame, owner: u64, status: &str) -> CreateEmbed {
    CreateEmbed::new()
        .title("🃏 ハイ＆ロー")
        .description(game_text(game, owner, status))
}

fn panel_components(mode: Mode) -> Vec<CreateActionRow> {
    match mode {
        Mode::Play => vec![CreateActionRow::Buttons(vec![
            CreateButton::new("highlow:high")
                .label("⬆ 高い")
                .style(ButtonStyle::Primary),
            CreateButton::new("highlow:low")
                .label("⬇ 低い")
                .style(ButtonStyle::Primary),
            CreateButton::new("highlow:quit")
                .label("やめる")
                .style(ButtonStyle::Secondary),
        ])],
        Mode::Tie => vec![CreateActionRow::Buttons(vec![
            CreateButton::new("highlow:continue")
                .label("続ける")
                .style(ButtonStyle::Primary),
            CreateButton::new("highlow:stop")
                .label("ここでやめる")
                .style(ButtonStyle::Secondary),
        ])],
        Mode::Done => Vec::new(),
    }
}

/// ハイ＆ローの挑戦を進行します（元: HighLow.start_recruit）
#[poise::command(slash_command, rename = "highlow")]
pub async fn highlow(ctx: Context<'_>) -> Result<(), Error> {
    start_from_hub(ctx).await
}

/// ハブからの開始（元: HighLow.start_recruit）
pub async fn start_from_hub(ctx: Context<'_>) -> Result<(), Error> {
    let mut rng = rand::rngs::StdRng::from_entropy();
    let mut game = HighLowGame::new(&mut rng);
    run_panel(ctx, &mut game).await
}

/// パネルの進行本体。
async fn run_panel(ctx: Context<'_>, game: &mut HighLowGame) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let owner = ctx.author().id.get();
    let mut mode = Mode::Play;
    let mut status = "次のカードはこのカードより高い？低い？".to_string();
    let reply = ctx
        .send(
            poise::CreateReply::default()
                .embed(panel_embed(game, owner, &status))
                .components(panel_components(mode)),
        )
        .await?;
    let mut message = reply.message().await?.into_owned();

    loop {
        // 現在のモードで「決定的な操作」が来るまで待つ。
        // 本人以外の押下は Python 版 interaction_check と同じく弾く。
        let timeout = if mode == Mode::Tie {
            TIE_SECONDS
        } else {
            PLAY_SECONDS
        };
        let mut action: Option<ComponentInteraction> = None;
        {
            let mut stream = Box::pin(
                message
                    .await_component_interactions(&shard)
                    .timeout(Duration::from_secs(timeout))
                    .stream(),
            );
            while let Some(interaction) = stream.next().await {
                if interaction.user.id.get() != owner {
                    respond_ephemeral(http, &interaction, "これは他の人の挑戦です。").await?;
                    continue;
                }
                let decisive = match mode {
                    Mode::Play => matches!(
                        interaction.data.custom_id.as_str(),
                        "highlow:high" | "highlow:low" | "highlow:quit"
                    ),
                    Mode::Tie => matches!(
                        interaction.data.custom_id.as_str(),
                        "highlow:continue" | "highlow:stop"
                    ),
                    Mode::Done => false,
                };
                if decisive {
                    action = Some(interaction);
                    break;
                }
                respond_ephemeral(http, &interaction, "いまはそのボタンを押せません。").await?;
            }
        }

        let Some(interaction) = action else {
            // 時間切れ。同点の選択を放置したら「ここでやめる」扱いで
            // 記録して終える（Python 版 on_timeout）。通常プレイの
            // 時間切れは記録せず、ボタンを外して終える。
            if mode == Mode::Tie {
                let status = format!(
                    "同点のまま時間切れのため、ここで終了しました。連続正解は **{}回** でした。",
                    game.streak
                );
                finish(ctx, &mut message, game, owner, &status, None).await?;
            } else {
                message
                    .edit(
                        http,
                        EditMessage::new()
                            .embed(panel_embed(game, owner, &status))
                            .components(vec![]),
                    )
                    .await?;
            }
            return Ok(());
        };

        match (mode, interaction.data.custom_id.as_str()) {
            (Mode::Play, "highlow:quit") => {
                let status = format!(
                    "ここでやめました。連続正解は **{}回** でした。",
                    game.streak
                );
                finish(ctx, &mut message, game, owner, &status, Some(&interaction)).await?;
                return Ok(());
            }
            (Mode::Play, id @ ("highlow:high" | "highlow:low")) => {
                if game.finished {
                    respond_ephemeral(http, &interaction, "この挑戦は終わっています。").await?;
                    continue;
                }
                let direction = if id == "highlow:high" {
                    Direction::High
                } else {
                    Direction::Low
                };
                let prev = game.current;
                game.guess(direction);
                let drawn = game.last_drawn.unwrap_or(game.current);
                match game.last_outcome {
                    Some(Outcome::Tie) => {
                        if game.finished {
                            let status = status_tie_last(&prev, &drawn, game.streak);
                            finish(ctx, &mut message, game, owner, &status, Some(&interaction))
                                .await?;
                            return Ok(());
                        }
                        mode = Mode::Tie;
                        status = status_tie(&prev, &drawn, game.streak);
                        update_panel(http, &interaction, game, owner, &status, mode).await?;
                    }
                    Some(Outcome::Correct) => {
                        if game.cleared {
                            let status = status_cleared(&prev, &drawn);
                            finish(ctx, &mut message, game, owner, &status, Some(&interaction))
                                .await?;
                            return Ok(());
                        }
                        status = status_correct(&prev, &drawn, game.streak);
                        update_panel(http, &interaction, game, owner, &status, mode).await?;
                    }
                    Some(Outcome::Wrong) => {
                        let status = status_wrong(&prev, &drawn, game.streak);
                        finish(ctx, &mut message, game, owner, &status, Some(&interaction)).await?;
                        return Ok(());
                    }
                    None => {}
                }
            }
            (Mode::Tie, "highlow:continue") => {
                mode = Mode::Play;
                status = status_continue(game);
                update_panel(http, &interaction, game, owner, &status, mode).await?;
            }
            (Mode::Tie, "highlow:stop") => {
                let status = format!(
                    "同点でここでやめました。連続正解は **{}回** でした。",
                    game.streak
                );
                finish(ctx, &mut message, game, owner, &status, Some(&interaction)).await?;
                return Ok(());
            }
            _ => {}
        }
    }
}

/// ボタン応答でパネルを差し替える。
async fn update_panel(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
    game: &HighLowGame,
    owner: u64,
    status: &str,
    mode: Mode,
) -> Result<(), Error> {
    interaction
        .create_response(
            http,
            CreateInteractionResponse::UpdateMessage(
                CreateInteractionResponseMessage::new()
                    .embed(panel_embed(game, owner, status))
                    .components(panel_components(mode)),
            ),
        )
        .await?;
    Ok(())
}

/// 終了処理: 記録してボタンのない最終パネルに差し替える
/// （元: HighLow.finish_panel）。
async fn finish(
    ctx: Context<'_>,
    message: &mut Message,
    game: &mut HighLowGame,
    owner: u64,
    status: &str,
    interaction: Option<&ComponentInteraction>,
) -> Result<(), Error> {
    game.finished = true;
    let mut status = status.to_string();
    {
        let mut records = ctx.data().game_records.lock().unwrap();
        let recorded = records.record_highlow(owner as i64, game.streak as i64);
        status += &format!(
            "\n{}",
            format_highlow_line(&recorded.entry, recorded.best_updated, game.streak as i64)
        );
    }
    match interaction {
        Some(interaction) => {
            update_panel(
                ctx.serenity_context(),
                interaction,
                game,
                owner,
                &status,
                Mode::Done,
            )
            .await?;
        }
        None => {
            message
                .edit(
                    ctx.serenity_context(),
                    EditMessage::new()
                        .embed(panel_embed(game, owner, &status))
                        .components(vec![]),
                )
                .await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::game::highlow::Card;

    fn card(rank: u8) -> Card {
        Card { rank, suit: "♠" }
    }

    fn sample_game() -> HighLowGame {
        let mut rng = rand::rngs::StdRng::seed_from_u64(3);
        HighLowGame::new(&mut rng)
    }

    #[test]
    fn game_text_matches_python_format() {
        let mut g = sample_game();
        g.current = card(13);
        g.streak = 2;
        let text = game_text(&g, 42, "");
        assert!(text.starts_with("<@42> の挑戦です。\n今のカード: **♠K**"));
        assert!(text.contains("連続正解: **2回**"));
        assert!(text.contains("残りの山札: 51枚"));
        let text = game_text(&g, 42, "状態メモ");
        assert!(text.ends_with("\n状態メモ"));
    }

    #[test]
    fn status_texts() {
        assert_eq!(
            status_correct(&card(5), &card(9), 3),
            "♠5 → **♠9** … 正解！連続 **3回**。次はこのカードより高い？低い？"
        );
        assert_eq!(
            status_wrong(&card(9), &card(5), 3),
            "♠9 → **♠5** … 外れ。\n連続正解 **3回** で終了です。"
        );
        assert_eq!(
            status_cleared(&card(5), &card(9)),
            "♠5 → **♠9** … 正解！\n🎉 山札を全部当て切りました！"
        );
        let tie = status_tie(&card(7), &card(7), 2);
        assert!(tie.contains("**同じ数字！同点です。**"));
        assert!(tie.contains("120秒以内に選ばないと、ここでやめた扱いになります。"));
        let tie_last = status_tie_last(&card(7), &card(7), 2);
        assert!(tie_last.contains("山札が尽きたためここで終了です。"));
    }

    #[test]
    fn status_continue_uses_current_card() {
        let mut g = sample_game();
        g.current = card(11);
        g.streak = 4;
        assert_eq!(
            status_continue(&g),
            "同点の札 **♠J** で続けます。連続正解は **4回** のまま。次はこのカードより高い？低い？"
        );
    }
}
