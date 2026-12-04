//! NGワード配線（原本: src/core/support/ngword/cog.py）。
//!
//! 状態は Data の ngword_games（チャンネル単位）に置く。発言検出は
//! main.rs の Message 分岐から handle_message を呼ぶ。
//! 「みんなのNGワードを見る」ボタン（ngword:peek）も main.rs 経由。
//! 表示名は Python 版が display_name だが、AGOBOT ではメンションで代替する。

use std::sync::{Arc, Mutex};

use poise::serenity_prelude as serenity;
use rand::rngs::StdRng;
use rand::SeedableRng;
use serenity::{ButtonStyle, CreateActionRow, CreateButton, CreateEmbed, CreateMessage, Message};

use super::lobby::respond_ephemeral;
use super::party::{record_wins, recruit};
use crate::features::{Context, Data, Error};
use crate::logic::support::ngword::{
    mode_label, NgGame, COLOR, MAX_PLAYERS, MIN_PLAYERS, RECRUIT_SECONDS,
};

pub const GAME_ID: &str = "ngword";

/// 進行中セッション（ゲーム本体＋最新の経過/脱落表示メッセージ）。
pub struct NgSession {
    pub game: NgGame,
    pub last_notice: Option<u64>,
}

/// /ngword: NGワードを開始する（Python 版は /game ハブ専用。
/// AGOBOT の既定パターンでスラッシュも用意する）。
#[poise::command(slash_command, rename = "ngword")]
pub async fn ngword(
    ctx: Context<'_>,
    #[description = "制限時間（分）: 3 / 5 / 10"] minutes: Option<i64>,
    #[description = "モード: word（ワード）/ char（一文字）"] mode: Option<String>,
) -> Result<(), Error> {
    start_from_hub(ctx, minutes.unwrap_or(3), mode.as_deref().unwrap_or("word")).await
}

pub async fn start_from_hub(ctx: Context<'_>, minutes: i64, mode: &str) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let channel_id = ctx.channel_id();
    let data = ctx.data();
    if data
        .ngword_games
        .lock()
        .unwrap()
        .contains_key(&channel_id.get())
    {
        ctx.send(
            poise::CreateReply::default()
                .embed(
                    CreateEmbed::new()
                        .description("このチャンネルでは既にNGワードが進行中です。")
                        .colour(COLOR),
                )
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let host_id = ctx.author().id.get();
    let guild_id = ctx.guild_id().map(|g| g.get()).unwrap_or(0);
    let game = NgGame::new(
        channel_id.get() as i64,
        guild_id as i64,
        host_id as i64,
        minutes,
        mode,
    );
    let session = Arc::new(Mutex::new(NgSession {
        game,
        last_notice: None,
    }));
    data.ngword_games
        .lock()
        .unwrap()
        .insert(channel_id.get(), session.clone());
    let result = run_recruit_and_game(ctx, &session).await;
    data.ngword_games.lock().unwrap().remove(&channel_id.get());
    let _ = http;
    result
}

async fn run_recruit_and_game(
    ctx: Context<'_>,
    session: &Arc<Mutex<NgSession>>,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let channel_id = ctx.channel_id();
    let data = ctx.data();
    let (minutes, mode) = {
        let guard = session.lock().unwrap();
        (guard.game.minutes, guard.game.mode.clone())
    };
    let label = mode_label(&mode).unwrap_or("ワードモード");
    let Some(members) = recruit(
        ctx,
        "NGワード 参加者募集",
        &format!("{label}・{minutes}分"),
        RECRUIT_SECONDS,
        MIN_PLAYERS,
        MAX_PLAYERS,
    )
    .await?
    else {
        return Ok(());
    };
    {
        let mut guard = session.lock().unwrap();
        guard.game.players = members.iter().map(|m| m.user_id as i64).collect();
        let mut rng = StdRng::from_entropy();
        guard.game.deal(&mut rng);
        guard.game.phase = "playing".to_string();
    }
    let (players, seconds, guild_id) = {
        let guard = session.lock().unwrap();
        (
            guard.game.players.clone(),
            guard.game.seconds,
            guard.game.guild_id,
        )
    };
    let names: Vec<String> = players.iter().map(|uid| format!("<@{uid}>")).collect();
    let mut body = format!("参加者: {}\n\n", names.join("、"));
    if mode == "char" {
        body += "一文字モード: NGは **ひらがな1文字** です。カタカナ・小さい文字（ゃ・っ）も同じ文字として数えます。\n";
    }
    body += &format!(
        "一人ひとりに、本人だけが知らないNGワードが付きました。\nボタンで **自分以外の** NGワードを確認し、会話の中で相手に言わせましょう。\n自分のNGワードを発言したら脱落です。制限時間は{minutes}分、最後まで残った人の勝ち！"
    );
    let _ = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(
                    CreateEmbed::new()
                        .title("NGワード スタート！")
                        .description(body)
                        .colour(COLOR),
                )
                .components(vec![CreateActionRow::Buttons(vec![CreateButton::new(
                    "ngword:peek",
                )
                .label("みんなのNGワードを見る")
                .style(ButtonStyle::Primary)])]),
        )
        .await;

    let mut elapsed = 0i64;
    loop {
        let (alive_count, playing) = {
            let guard = session.lock().unwrap();
            (guard.game.alive().len(), guard.game.phase == "playing")
        };
        if !playing || elapsed >= seconds || alive_count <= 1 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        elapsed += 1;
        if elapsed % 60 == 0 && elapsed < seconds {
            let alive_count = session.lock().unwrap().game.alive().len();
            if alive_count > 1 {
                let notice = channel_id
                    .send_message(
                        http,
                        CreateMessage::new().content(format!(
                            "残り{}分（生存 {alive_count}人）",
                            (seconds - elapsed) / 60
                        )),
                    )
                    .await
                    .ok();
                let old = {
                    let mut guard = session.lock().unwrap();
                    let old = guard.last_notice.take();
                    guard.last_notice = notice.map(|m| m.id.get());
                    old
                };
                if let Some(old_id) = old {
                    let _ = channel_id.delete_message(http, old_id).await;
                }
            }
        }
    }

    // 終了処理（Python 版 finish）。
    let (winners, reveal_lines) = {
        let mut guard = session.lock().unwrap();
        guard.game.phase = "done".to_string();
        let winners = guard.game.alive();
        let lines: Vec<String> = guard
            .game
            .players
            .iter()
            .map(|uid| {
                let word = guard
                    .game
                    .words
                    .get(uid)
                    .cloned()
                    .unwrap_or_else(|| "-".to_string());
                let mark = if guard.game.out.contains(uid) {
                    "（脱落）"
                } else {
                    ""
                };
                format!("<@{uid}>: {word}{mark}")
            })
            .collect();
        (winners, lines)
    };
    for winner in &winners {
        record_wins(data, guild_id as u64, GAME_ID, &[*winner as u64]);
    }
    let old_notice = session.lock().unwrap().last_notice.take();
    if let Some(old_id) = old_notice {
        let _ = channel_id.delete_message(http, old_id).await;
    }
    let win_text = if winners.is_empty() {
        "なし".to_string()
    } else {
        winners
            .iter()
            .map(|uid| format!("<@{uid}>"))
            .collect::<Vec<_>>()
            .join("、")
    };
    let mut reveal = reveal_lines.join("\n");
    if reveal.chars().count() > 3900 {
        reveal = reveal.chars().take(3900).collect();
    }
    let _ = channel_id
        .send_message(
            http,
            CreateMessage::new().embed(
                CreateEmbed::new()
                    .title("NGワード 終了")
                    .description(format!(
                        "🏆 勝者: {win_text}\n\nNGワードの答え合わせ\n{reveal}"
                    ))
                    .colour(COLOR),
            ),
        )
        .await;
    Ok(())
}

/// 発言検出（main.rs の Message 分岐から呼ぶ）。脱落させたら true。
pub async fn handle_message(ctx: &serenity::Context, msg: &Message, data: &Data) -> bool {
    let session = data
        .ngword_games
        .lock()
        .unwrap()
        .get(&msg.channel_id.get())
        .cloned();
    let Some(session) = session else {
        return false;
    };
    let uid = msg.author.id.get() as i64;
    let (eliminated, word, alive_count) = {
        let mut guard = session.lock().unwrap();
        let word = guard.game.words.get(&uid).cloned().unwrap_or_default();
        let hit = guard.game.apply_message(uid, &msg.content);
        (hit, word, guard.game.alive().len())
    };
    if !eliminated {
        return false;
    }
    let notice = msg
        .channel_id
        .send_message(
            ctx,
            CreateMessage::new().content(format!(
                "💥 <@{}> さんがNGワード「**{word}**」を言ってしまいました！ 脱落です。（残り {alive_count}人）",
                msg.author.id.get()
            )),
        )
        .await
        .ok();
    let old = {
        let mut guard = session.lock().unwrap();
        let old = guard.last_notice.take();
        guard.last_notice = notice.map(|m| m.id.get());
        old
    };
    if let Some(old_id) = old {
        let _ = msg.channel_id.delete_message(ctx, old_id).await;
    }
    true
}

/// 「みんなのNGワードを見る」ボタン（ngword:peek）を main.rs から受ける。
pub async fn handle_component(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &serenity::ComponentInteraction,
) -> Result<(), Error> {
    let session = data
        .ngword_games
        .lock()
        .unwrap()
        .get(&interaction.channel_id.get())
        .cloned();
    let Some(session) = session else {
        respond_ephemeral(ctx, interaction, "参加者だけが見られます。").await?;
        return Ok(());
    };
    let user_id = interaction.user.id.get() as i64;
    let lines = {
        let guard = session.lock().unwrap();
        if !guard.game.players.contains(&user_id) {
            None
        } else {
            Some(
                guard
                    .game
                    .players
                    .iter()
                    .map(|uid| {
                        if *uid == user_id {
                            format!("<@{uid}>（あなた）: ？？？")
                        } else {
                            let mark = if guard.game.out.contains(uid) {
                                "（脱落）"
                            } else {
                                ""
                            };
                            let word = guard.game.words.get(uid).cloned().unwrap_or_default();
                            format!("<@{uid}>{mark}: **{word}**")
                        }
                    })
                    .collect::<Vec<_>>(),
            )
        }
    };
    let Some(lines) = lines else {
        respond_ephemeral(ctx, interaction, "参加者だけが見られます。").await?;
        return Ok(());
    };
    interaction
        .create_response(
            ctx,
            serenity::CreateInteractionResponse::Message(
                serenity::CreateInteractionResponseMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .title("みんなのNGワード")
                            .description(lines.join("\n"))
                            .colour(COLOR),
                    )
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(())
}
