//! ビンゴ配線（原本: src/core/game/bingo/cog.py）。
//!
//! カード・全体盤は PIL 版と同じ寸法・配色で PNG 化して添付する
//! （board_image.render_bingo_board / render_bingo_card 相当）。
//! フォントが読めない環境では従来のテキスト表示へフォールバックする
//! （カードは logic の format_card、全体盤は引かれた番号の列挙）。
//! 進行中セッションは Data の bingo_sessions（チャンネル単位）に置き、
//! 「手札を確認」ボタン（bingo:check）は main.rs のルーティングで受ける。

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use poise::serenity_prelude as serenity;
use rand::rngs::StdRng;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, CreateActionRow, CreateAttachment, CreateButton, CreateEmbed, CreateMessage,
    Message,
};

use super::board::load_board_font;
use super::lobby::respond_ephemeral;
use super::party::{record_wins, recruit, run_guarded};
use crate::features::{Context, Data, Error};
use crate::logic::game::bingo::{format_card, BingoCard, BingoSession};
use crate::logic::support::emojis::POYOPOYO;
use crate::shared::image::{
    board_theme, draw_rounded_rect, draw_text_centered, new_canvas, rgba, to_png_bytes, TextFont,
};

pub const BOARD_FILENAME: &str = "bingo_board.png";
pub const CARD_FILENAME: &str = "bingo_card.png";

/// 全体盤を描く（board_image.render_bingo_board 相当）。
/// 列は B(1-15)/I(16-30)/N(31-45)/G(46-60)/O(61-75)、番号は
/// n = col*15 + row + 1。出た番号は橙＋白文字、未出は暗色＋灰文字。
pub fn render_bingo_board(font: &TextFont, drawn: &[u8]) -> Vec<u8> {
    let drawn_set: HashSet<u8> = drawn.iter().copied().collect();
    let pad = board_theme::PAD as i32;
    let gap = board_theme::GAP as i32;
    let cell: i32 = 44;
    let header_h: i32 = 34;
    let width = pad * 2 + 5 * cell + 4 * gap;
    let height = pad * 2 + header_h + 15 * cell + 14 * gap;
    let mut img = new_canvas(width as u32, height as u32, board_theme::BG);
    for (col, letter) in "BINGO".chars().enumerate() {
        let x = pad + col as i32 * (cell + gap);
        draw_text_centered(
            &mut img,
            x + cell / 2,
            pad + header_h / 2,
            &letter.to_string(),
            font,
            24.0,
            rgba(board_theme::FG),
        );
        for row in 0..15i32 {
            let n = (col as i32 * 15 + row + 1) as u8;
            let y = pad + header_h + row * (cell + gap);
            let (fill, ink) = if drawn_set.contains(&n) {
                ((232, 126, 32), (255, 255, 255))
            } else {
                ((52, 56, 68), (148, 154, 168))
            };
            draw_rounded_rect(
                &mut img,
                x,
                y,
                cell as u32,
                cell as u32,
                8,
                Some(rgba(fill)),
                None,
            );
            draw_text_centered(
                &mut img,
                x + cell / 2,
                y + cell / 2,
                &n.to_string(),
                font,
                21.0,
                rgba(ink),
            );
        }
    }
    to_png_bytes(&img)
}

/// 自分のカードを描く（board_image.render_bingo_card 相当）。
/// 中央フリーは黄＋「★」、マーク済みは橙、通常は淡灰で、文字は共通で暗色。
pub fn render_bingo_card(font: &TextFont, card: &BingoCard) -> Vec<u8> {
    let pad = board_theme::PAD as i32;
    let gap = board_theme::GAP as i32;
    let tile: i32 = 56;
    let head: i32 = 30;
    let width = pad * 2 + 5 * tile + 4 * gap;
    let height = pad + head + 5 * tile + 4 * gap + pad;
    let mut img = new_canvas(width as u32, height as u32, board_theme::BG);
    for (c, letter) in "BINGO".chars().enumerate() {
        let x = pad + c as i32 * (tile + gap);
        draw_text_centered(
            &mut img,
            x + tile / 2,
            pad + head / 2,
            &letter.to_string(),
            font,
            20.0,
            rgba((170, 178, 195)),
        );
    }
    for r in 0..5i32 {
        for c in 0..5i32 {
            let x = pad + c * (tile + gap);
            let y = pad + head + r * (tile + gap);
            let value = card.grid[r as usize][c as usize];
            let (fill, label) = match value {
                None => ((255, 193, 7), "★".to_string()),
                Some(v) if card.marked[r as usize][c as usize] => ((255, 152, 0), v.to_string()),
                Some(v) => ((236, 239, 241), v.to_string()),
            };
            draw_rounded_rect(
                &mut img,
                x,
                y,
                tile as u32,
                tile as u32,
                10,
                Some(rgba(fill)),
                None,
            );
            draw_text_centered(
                &mut img,
                x + tile / 2,
                y + tile / 2,
                &label,
                font,
                24.0,
                rgba((20, 20, 20)),
            );
        }
    }
    to_png_bytes(&img)
}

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
        // 引かれた番号の一覧は全体盤の画像が担う（Python 版と同じ）。
        // フォントが無い環境では従来どおりテキストで列挙する。
        let board_png = load_board_font().map(|font| render_bingo_board(&font, &drawn));
        let mut edit = serenity::EditMessage::new().components(check_components());
        match board_png {
            Some(png) => {
                edit = edit
                    .content(lines.join("\n"))
                    .embed(CreateEmbed::new().image(format!("attachment://{BOARD_FILENAME}")))
                    .remove_all_attachments()
                    .new_attachment(CreateAttachment::bytes(png, BOARD_FILENAME.to_string()));
            }
            None => {
                let mut sorted = drawn.clone();
                sorted.sort_unstable();
                let drawn_text: Vec<String> = sorted.iter().map(|n| n.to_string()).collect();
                lines.push(format!("引かれた番号: {}", drawn_text.join("、")));
                edit = edit.content(lines.join("\n")).remove_all_attachments();
            }
        }
        let _ = tease.channel_id.edit_message(http, tease.id, edit).await;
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
    let card_png = load_board_font().map(|font| render_bingo_card(&font, &card));
    let mut response = serenity::CreateInteractionResponseMessage::new().ephemeral(true);
    match card_png {
        Some(png) => {
            let embed = CreateEmbed::new()
                .title("あなたのビンゴカード")
                .description(format!(
                    "{caption}\n橙色はマーク済み、★ はフリースポットです。"
                ))
                .image(format!("attachment://{CARD_FILENAME}"));
            response = response
                .embed(embed)
                .add_file(CreateAttachment::bytes(png, CARD_FILENAME.to_string()));
        }
        None => {
            let embed = CreateEmbed::new()
                .title("あなたのビンゴカード")
                .description(format!(
                    "{caption}\n[ ] はマーク済み、★ はフリースポットです。\n```\n{}\n```",
                    format_card(&card)
                ));
            response = response.embed(embed);
        }
    }
    interaction
        .create_response(ctx, serenity::CreateInteractionResponse::Message(response))
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::game::bingo::BingoCard;

    #[test]
    fn bingo_images_have_python_dimensions() {
        let Some(font) = load_board_font() else {
            return;
        };
        let board = render_bingo_board(&font, &[1, 16, 75]);
        let img = image::load_from_memory(&board).unwrap();
        assert_eq!((img.width(), img.height()), (268, 802));
        let card = BingoCard::generate(&mut StdRng::seed_from_u64(7));
        let png = render_bingo_card(&font, &card);
        let img = image::load_from_memory(&png).unwrap();
        assert_eq!((img.width(), img.height()), (328, 358));
    }
}
