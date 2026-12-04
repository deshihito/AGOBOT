//! ビンゴ配線（原本: src/core/game/bingo/cog.py）。
//!
//! カード・全体盤の画像（PIL）はテキストで代替する
//! （カードは logic の format_card、全体盤は引かれた番号の列挙）。
//! 進行中セッションは Data の bingo_sessions（チャンネル単位）に置き、
//! 「手札を確認」ボタン（bingo:check）は main.rs のルーティングで受ける。

use std::sync::{Arc, Mutex};

use poise::serenity_prelude as serenity;
use rand::rngs::StdRng;
use rand::SeedableRng;
use serenity::{ButtonStyle, CreateActionRow, CreateButton, CreateEmbed, CreateMessage, Message};

use super::lobby::respond_ephemeral;
use super::party::{record_wins, recruit, run_guarded};
use crate::features::{Context, Data, Error};
use crate::logic::game::bingo::{format_card, BingoSession};
use crate::logic::support::emojis::POYOPOYO;

pub const GAME_ID: &str = "bingo";
const RECRUIT_SECONDS: u64 = 60;
const DRAW_INTERVAL_SECONDS: u64 = 10;
const TEASE_SECONDS: u64 = 7;
const MIN_PLAYERS: usize = 2;
const MAX_PLAYERS: usize = 99;

fn check_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![CreateButton::new(
        "bingo:check",
    )
    .label("手札を確認")
    .style(ButtonStyle::Secondary)])]
}

/// /bingo: ビンゴ大会を開始する（Python 版は /game ハブ専用。
/// AGOBOT の既定パターンでスラッシュも用意する）。
#[poise::command(slash_command, rename = "bingo")]
pub async fn bingo(ctx: Context<'_>) -> Result<(), Error> {
    start_from_hub(ctx).await
}

pub async fn start_from_hub(ctx: Context<'_>) -> Result<(), Error> {
    run_guarded(ctx, GAME_ID, run_session(ctx)).await
}

async fn run_session(ctx: Context<'_>) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let channel_id = ctx.channel_id();
    let guild_id = ctx.guild_id().map(|g| g.get()).unwrap_or(0);
    let data = ctx.data();
    let Some(members) = recruit(
        ctx,
        "🎱 ビンゴ大会 参加者募集",
        "ビンゴ大会です。カードは「手札を確認」ボタンで見られます。",
        RECRUIT_SECONDS,
        MIN_PLAYERS,
        MAX_PLAYERS,
    )
    .await?
    else {
        return Ok(());
    };
    let ids: Vec<u64> = members.iter().map(|m| m.user_id).collect();
    let mut rng = StdRng::from_entropy();
    let session = Arc::new(Mutex::new(BingoSession::new(&ids, &mut rng)));
    data.bingo_sessions
        .lock()
        .unwrap()
        .insert(channel_id.get(), session.clone());
    let mentions = super::mentions(&ids);
    let mut last_message: Option<Message> = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .content(format!(
                    "{mentions}\nビンゴを開始します！カードは「手札を確認」ボタンで見られます。抽選は{DRAW_INTERVAL_SECONDS}秒ごとに自動で進みます。"
                ))
                .components(check_components()),
        )
        .await
        .ok();

    loop {
        let finished = session.lock().unwrap().finished;
        if finished {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_secs(TEASE_SECONDS)).await;
        let next_count = session.lock().unwrap().drawn.len() + 1;
        let Ok(tease) = channel_id
            .send_message(
                http,
                CreateMessage::new().content(format!(
                    "{POYOPOYO} 抽選中… 次の番号は…？（{next_count}球目）"
                )),
            )
            .await
        else {
            break;
        };
        tokio::time::sleep(std::time::Duration::from_secs(
            DRAW_INTERVAL_SECONDS - TEASE_SECONDS,
        ))
        .await;
        let (number, winners, reach, drawn) = {
            let mut guard = session.lock().unwrap();
            let (number, winners, reach) = guard.draw_next();
            (number, winners, reach, guard.drawn.clone())
        };
        let Some(number) = number else {
            let _ = tease
                .channel_id
                .edit_message(
                    http,
                    tease.id,
                    serenity::EditMessage::new().content("抽選できる番号がなくなりました。"),
                )
                .await;
            break;
        };
        let mut lines = vec![format!(
            "🎱 **{number}** が出ました。（{}球目）",
            drawn.len()
        )];
        for uid in &reach {
            lines.push(format!("<@{uid}> さんが **リーチ** です！"));
        }
        let mut sorted = drawn.clone();
        sorted.sort_unstable();
        let drawn_text: Vec<String> = sorted.iter().map(|n| n.to_string()).collect();
        lines.push(format!("引かれた番号: {}", drawn_text.join("、")));
        let _ = tease
            .channel_id
            .edit_message(
                http,
                tease.id,
                serenity::EditMessage::new()
                    .content(lines.join("\n"))
                    .components(check_components()),
            )
            .await;
        if let Some(previous) = last_message.take() {
            let _ = previous.delete(http).await;
        }
        if !winners.is_empty() {
            let _ = tease.delete(http).await;
            let names = super::mentions(&winners);
            let _ = channel_id
                .send_message(
                    http,
                    CreateMessage::new().content(format!(
                        "🎉 ビンゴ！\n{names} さんが最初にラインを揃えました！"
                    )),
                )
                .await;
            record_wins(data, guild_id, GAME_ID, &winners);
            break;
        }
        last_message = Some(tease);
    }
    data.bingo_sessions
        .lock()
        .unwrap()
        .remove(&channel_id.get());
    Ok(())
}

/// 「手札を確認」ボタン（bingo:check）を main.rs から受ける。
pub async fn handle_component(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &serenity::ComponentInteraction,
) -> Result<(), Error> {
    let session = data
        .bingo_sessions
        .lock()
        .unwrap()
        .get(&interaction.channel_id.get())
        .cloned();
    let Some(session) = session else {
        respond_ephemeral(ctx, interaction, "あなたは参加していません。").await?;
        return Ok(());
    };
    let user_id = interaction.user.id.get();
    let card = {
        let guard = session.lock().unwrap();
        guard
            .cards
            .iter()
            .find(|(uid, _)| *uid == user_id)
            .map(|(_, card)| card.clone())
    };
    let Some(card) = card else {
        respond_ephemeral(ctx, interaction, "あなたは参加していません。").await?;
        return Ok(());
    };
    let needed = card.marks_needed();
    let caption = if card.has_bingo() {
        "🎉 ビンゴ成立！".to_string()
    } else if needed == 1 {
        "🔥 **リーチ！** あと1個でビンゴです。".to_string()
    } else {
        format!("あと **{needed}** 個でビンゴです。")
    };
    let embed = CreateEmbed::new()
        .title("あなたのビンゴカード")
        .description(format!(
            "{caption}\n[ ] はマーク済み、★ はフリースポットです。\n```\n{}\n```",
            format_card(&card)
        ));
    interaction
        .create_response(
            ctx,
            serenity::CreateInteractionResponse::Message(
                serenity::CreateInteractionResponseMessage::new()
                    .embed(embed)
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(())
}
