//! クイズ大会の Discord 配線。
//! 元: core/game/quiz/cog.py
//!
//! Python 版は /game ハブから `start_recruit` が呼ばれ、共通ロビー（60秒）
//! で集まった参加者で始める。ここでは `/quiz` スラッシュコマンドから
//! 同じ進行を行う。4択クイズ全10問、各問20秒ボタンで回答（途中参加は
//! 次の問題から自動で参加）。得点は正解100点＋速度ボーナス＋連続正解
//! ボーナス（計算は logic::game::quiz）。勝者は party_ranking へ記録する。

use std::time::{Duration, Instant};

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, CreateActionRow, CreateButton, CreateEmbed, CreateMessage, EditMessage,
};

use crate::features::{Context, Error};
use crate::logic::game::quiz::{BankQuizSource, QuizSession};

use super::lobby::respond_ephemeral;
use super::party::{mention_list, record_wins, recruit, run_guarded};

pub const GAME_ID: &str = "quiz";
const RECRUIT_SECONDS: u64 = 60;
const QUESTION_SECONDS: u64 = 20;
const QUESTION_COUNT: usize = 10;
const MAX_PLAYERS: usize = 99;

/// 順位表の本文（Python 版 standings 表示相当）。
pub fn standings_text(session: &QuizSession) -> String {
    let rows = session.standings();
    if rows.is_empty() {
        return "参加者がいませんでした。".to_string();
    }
    rows.iter()
        .enumerate()
        .map(|(i, (uid, score, correct, answered))| {
            format!(
                "{}. <@{uid}> — {score}点（{correct}/{answered}問正解）",
                i + 1
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn choice_components(choices: &[&str; 4]) -> Vec<CreateActionRow> {
    vec![
        CreateActionRow::Buttons(vec![
            CreateButton::new("quiz:0")
                .label(format!("1. {}", choices[0]))
                .style(ButtonStyle::Primary),
            CreateButton::new("quiz:1")
                .label(format!("2. {}", choices[1]))
                .style(ButtonStyle::Primary),
        ]),
        CreateActionRow::Buttons(vec![
            CreateButton::new("quiz:2")
                .label(format!("3. {}", choices[2]))
                .style(ButtonStyle::Primary),
            CreateButton::new("quiz:3")
                .label(format!("4. {}", choices[3]))
                .style(ButtonStyle::Primary),
        ]),
    ]
}

/// クイズ大会を始めます（元: Quiz.start_recruit）
#[poise::command(slash_command, rename = "quiz")]
pub async fn quiz(ctx: Context<'_>) -> Result<(), Error> {
    run_guarded(ctx, GAME_ID, run_session(ctx)).await
}

/// ハブからの開始（元: Quiz.start_recruit）
pub async fn start_from_hub(ctx: Context<'_>) -> Result<(), Error> {
    run_guarded(ctx, GAME_ID, run_session(ctx)).await
}

async fn run_session(ctx: Context<'_>) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let guild_id = ctx.guild_id().map(|g| g.get()).unwrap_or(0);
    let Some(members) = recruit(
        ctx,
        "❓ クイズ大会 参加者募集",
        &format!(
            "{QUESTION_COUNT}問の4択クイズで競います。\nホストが「開始する」を押すか、{RECRUIT_SECONDS}秒たつと開始します（途中参加もできます）。"
        ),
        RECRUIT_SECONDS,
        1,
        MAX_PLAYERS,
    )
    .await?
    else {
        return Ok(());
    };
    let questions = {
        let mut rng = rand::thread_rng();
        BankQuizSource::default().get_questions(QUESTION_COUNT, &mut rng)
    };
    let total = questions.len();
    let mut session = QuizSession::new(questions);
    for m in &members {
        session.add_player(m.user_id);
    }

    while let Some(question) = session.next_question().cloned() {
        let number = session.index + 1;
        let mut panel = channel_id
            .send_message(
                http,
                CreateMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .title(format!(
                                "❓ 第{number}問 / {total}（{}）",
                                question.category
                            ))
                            .description(format!(
                                "**{}**\n制限時間: {QUESTION_SECONDS}秒",
                                question.q
                            )),
                    )
                    .components(choice_components(&question.choices)),
            )
            .await?;
        let started = Instant::now();
        {
            let mut stream = Box::pin(
                panel
                    .await_component_interactions(&shard)
                    .timeout(Duration::from_secs(QUESTION_SECONDS))
                    .stream(),
            );
            while let Some(interaction) = stream.next().await {
                let choice: i64 = match interaction.data.custom_id.as_str() {
                    "quiz:0" => 0,
                    "quiz:1" => 1,
                    "quiz:2" => 2,
                    "quiz:3" => 3,
                    _ => continue,
                };
                let elapsed = started.elapsed().as_secs_f64();
                let ratio =
                    ((QUESTION_SECONDS as f64 - elapsed) / QUESTION_SECONDS as f64).clamp(0.0, 1.0);
                let uid = interaction.user.id.get();
                if session.submit(uid, choice, ratio) {
                    respond_ephemeral(http, &interaction, "回答を受け付けました。").await?;
                } else {
                    respond_ephemeral(http, &interaction, "この問題はもう回答しています。").await?;
                }
                if session.all_answered() {
                    break;
                }
            }
        }
        let gained = session.close_question();
        let correct_text = question.choices[question.answer];
        let scorers: Vec<String> = gained
            .iter()
            .filter(|(_, pts)| *pts > 0)
            .map(|(uid, pts)| format!("<@{uid}> +{pts}点"))
            .collect();
        panel
            .edit(
                http,
                EditMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .title(format!("❓ 第{number}問 結果"))
                            .description(format!(
                                "正解は **{}** でした。\n{}",
                                correct_text,
                                if scorers.is_empty() {
                                    "正解者はいませんでした。".to_string()
                                } else {
                                    scorers.join("\n")
                                }
                            )),
                    )
                    .components(vec![]),
            )
            .await?;
        tokio::time::sleep(Duration::from_secs(3)).await;
    }

    let winners = session.winners();
    record_wins(ctx.data(), guild_id, GAME_ID, &winners);
    channel_id
        .send_message(
            http,
            CreateMessage::new().embed(CreateEmbed::new().title("❓ クイズ大会 終了").description(
                format!(
                    "{}\n\n🏆 勝者: {}",
                    standings_text(&session),
                    if winners.is_empty() {
                        "なし".to_string()
                    } else {
                        mention_list(&winners)
                    }
                ),
            )),
        )
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::game::quiz::Question;

    #[test]
    fn standings_text_format() {
        let q = Question {
            category: "テスト",
            q: "q",
            choices: ["a", "b", "c", "d"],
            answer: 0,
        };
        let mut s = QuizSession::new(vec![q]);
        s.add_player(7);
        s.next_question();
        s.submit(7, 0, 1.0);
        s.close_question();
        assert_eq!(standings_text(&s), "1. <@7> — 150点（1/1問正解）");
        let empty = QuizSession::new(vec![]);
        assert_eq!(standings_text(&empty), "参加者がいませんでした。");
    }
}
