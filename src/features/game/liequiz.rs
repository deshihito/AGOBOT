//! うそ答えクイズの Discord 配線。
//! 元: core/game/liequiz/cog.py
//!
//! Python 版は /game ハブから `start_recruit` が呼ばれ、共通ロビー（60秒）
//! で集まった参加者で始める。ここでは `/liequiz` スラッシュコマンドから
//! 同じ進行を行う。各ラウンドはお題に「嘘を書く」ボタン→モーダルで嘘を
//! 集め（45秒）、本物＋全員の嘘からセレクトで投票する（30秒）。
//! 得点は本物を選ぶと+2点、自分の嘘が選ばれるごとに+1点。全5ラウンド。
//! 勝者は party_ranking へ記録する。

use std::time::Duration;

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use rand::seq::SliceRandom;
use serenity::{
    ButtonStyle, CreateActionRow, CreateButton, CreateEmbed, CreateInputText, CreateMessage,
    CreateModal, CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption, EditMessage,
    InputTextStyle,
};

use crate::features::{Context, Error};
use crate::logic::game::liequiz::{LieQuizSession, SubmitLieResult, QUESTIONS, ROUNDS_DEFAULT};

use super::board::select_value;
use super::lobby::respond_ephemeral;
use super::party::{
    modal_field, prompt_modal, record_wins, recruit, respond_modal_ephemeral, run_guarded,
};

pub const GAME_ID: &str = "liequiz";
const RECRUIT_SECONDS: u64 = 60;
const LIE_SECONDS: u64 = 45;
const VOTE_SECONDS: u64 = 30;
const MIN_PLAYERS: usize = 3;
const MAX_PLAYERS: usize = 8;

/// 順位表の本文。
pub fn standings_text(session: &LieQuizSession) -> String {
    let rows = session.standings();
    if rows.is_empty() {
        return "参加者がいませんでした。".to_string();
    }
    rows.iter()
        .enumerate()
        .map(|(i, (uid, score))| format!("{}. <@{uid}> — {score}点", i + 1))
        .collect::<Vec<_>>()
        .join("\n")
}

/// うそ答えクイズを始めます（元: LieQuiz.start_recruit）
#[poise::command(slash_command, rename = "liequiz")]
pub async fn liequiz(ctx: Context<'_>) -> Result<(), Error> {
    run_guarded(ctx, GAME_ID, run_session(ctx)).await
}

/// ハブからの開始（元: LieQuiz.start_recruit）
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
        "🤥 うそ答えクイズ 参加者募集",
        "本物そっくりの嘘を作って騙し合うクイズです（3〜8名）。",
        RECRUIT_SECONDS,
        MIN_PLAYERS,
        MAX_PLAYERS,
    )
    .await?
    else {
        return Ok(());
    };
    let ids: Vec<u64> = members.iter().map(|m| m.user_id).collect();
    let questions: Vec<(String, String)> = {
        let mut rng = rand::thread_rng();
        QUESTIONS
            .choose_multiple(&mut rng, ROUNDS_DEFAULT)
            .map(|(q, a)| (q.to_string(), a.to_string()))
            .collect()
    };
    let total_rounds = questions.len();
    let mut session = match LieQuizSession::new(&ids, questions) {
        Ok(s) => s,
        Err(e) => {
            channel_id
                .send_message(http, CreateMessage::new().content(e))
                .await?;
            return Ok(());
        }
    };

    while let Some(question) = session.next_round() {
        let round_no = session.round_index + 1;
        // ---- 嘘の提出フェーズ ----
        let mut panel = channel_id
            .send_message(
                http,
                CreateMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .title(format!("🤥 第{round_no}ラウンド / {total_rounds}"))
                            .description(format!(
                                "お題: **{question}**\n「嘘を書く」から本物っぽい嘘の答えを入力してください（{LIE_SECONDS}秒）。"
                            )),
                    )
                    .components(vec![CreateActionRow::Buttons(vec![
                        CreateButton::new("liequiz:lie")
                            .label("嘘を書く")
                            .style(ButtonStyle::Primary),
                    ])]),
            )
            .await?;
        {
            let mut stream = Box::pin(
                panel
                    .await_component_interactions(&shard)
                    .timeout(Duration::from_secs(LIE_SECONDS))
                    .stream(),
            );
            while let Some(interaction) = stream.next().await {
                if interaction.data.custom_id != "liequiz:lie" {
                    continue;
                }
                let uid = interaction.user.id.get();
                if !ids.contains(&uid) {
                    respond_ephemeral(http, &interaction, "参加者だけが書けます。").await?;
                    continue;
                }
                if session.lies.iter().any(|(a, _)| *a == uid) {
                    respond_ephemeral(http, &interaction, "このラウンドはもう嘘を書いています。")
                        .await?;
                    continue;
                }
                let modal = CreateModal::new("liequiz:modal", "嘘の答えを書く").components(vec![
                    CreateActionRow::InputText(
                        CreateInputText::new(InputTextStyle::Short, "嘘の答え", "lie")
                            .max_length(50)
                            .required(true),
                    ),
                ]);
                let Some(submit) =
                    prompt_modal(http, &shard, &interaction, modal, "liequiz:modal", uid, 60).await
                else {
                    continue;
                };
                let text = modal_field(&submit, "lie");
                match session.submit_lie(uid, &text) {
                    SubmitLieResult::Ok => {
                        respond_modal_ephemeral(http, &submit, "嘘を受け付けました。").await?
                    }
                    SubmitLieResult::IsTruth => {
                        respond_modal_ephemeral(
                            http,
                            &submit,
                            "それは本物の答えです。別の嘘を書いてください。",
                        )
                        .await?
                    }
                    SubmitLieResult::Duplicate => {
                        respond_modal_ephemeral(
                            http,
                            &submit,
                            "誰かと同じ嘘になりました。別の嘘を書いてください。",
                        )
                        .await?
                    }
                    SubmitLieResult::Invalid => {
                        respond_modal_ephemeral(http, &submit, "その嘘は受け付けられませんでした。")
                            .await?
                    }
                }
                if session.lies.len() >= ids.len() {
                    break;
                }
            }
        }

        // ---- 投票フェーズ ----
        let choices = session.build_choices().to_vec();
        let options: Vec<CreateSelectMenuOption> = choices
            .iter()
            .enumerate()
            .map(|(i, c)| {
                CreateSelectMenuOption::new(format!("{}. {}", i + 1, c.text), i.to_string())
            })
            .collect();
        panel
            .edit(
                http,
                EditMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .title(format!("🤥 第{round_no}ラウンド 投票"))
                            .description(format!(
                                "お題: **{question}**\n本物だと思う答えを選んでください（自分の嘘には投票できません）。{VOTE_SECONDS}秒で締め切ります。"
                            )),
                    )
                    .components(vec![CreateActionRow::SelectMenu(
                        CreateSelectMenu::new(
                            "liequiz:vote",
                            CreateSelectMenuKind::String {
                                options: options.clone(),
                            },
                        )
                        .placeholder("本物だと思う答え"),
                    )]),
            )
            .await?;
        {
            let mut stream = Box::pin(
                panel
                    .await_component_interactions(&shard)
                    .timeout(Duration::from_secs(VOTE_SECONDS))
                    .stream(),
            );
            while let Some(interaction) = stream.next().await {
                if interaction.data.custom_id != "liequiz:vote" {
                    continue;
                }
                let uid = interaction.user.id.get();
                let Some(value) = select_value(&interaction) else {
                    continue;
                };
                let Ok(index) = value.parse::<usize>() else {
                    continue;
                };
                if session.vote(uid, index) {
                    respond_ephemeral(http, &interaction, "投票しました。").await?;
                } else {
                    respond_ephemeral(
                        http,
                        &interaction,
                        "投票できませんでした（参加者以外・自分の嘘・二重投票など）。",
                    )
                    .await?;
                }
                if session.votes.len() >= ids.len() {
                    break;
                }
            }
        }

        // ---- 結果 ----
        let result = session.tally();
        let truth = session
            .current_q()
            .map(|(_, a)| a.clone())
            .unwrap_or_default();
        let mut lines = vec![format!("本物の答えは **{truth}** でした。")];
        for (i, choice) in choices.iter().enumerate() {
            let voters: Vec<String> = session
                .votes
                .iter()
                .filter(|(_, idx)| **idx == i)
                .map(|(uid, _)| format!("<@{uid}>"))
                .collect();
            let head = match choice.author {
                None => format!("{}. 「{}」— ✨本物", i + 1, choice.text),
                Some(author) => format!("{}. 「{}」— <@{author}> の嘘", i + 1, choice.text),
            };
            lines.push(format!(
                "{head}（{}票{}）",
                voters.len(),
                if voters.is_empty() {
                    String::new()
                } else {
                    format!(": {}", voters.join(" "))
                }
            ));
        }
        let gained_lines: Vec<String> = ids
            .iter()
            .filter_map(|uid| {
                let pts = result.gained.get(uid).copied().unwrap_or(0);
                (pts > 0).then(|| format!("<@{uid}> +{pts}点"))
            })
            .collect();
        if !gained_lines.is_empty() {
            lines.push(String::new());
            lines.extend(gained_lines);
        }
        panel
            .edit(
                http,
                EditMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .title(format!("🤥 第{round_no}ラウンド 結果"))
                            .description(lines.join("\n")),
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
            CreateMessage::new().embed(
                CreateEmbed::new()
                    .title("🤥 うそ答えクイズ 終了")
                    .description(format!(
                        "{}\n\n🏆 勝者: {}",
                        standings_text(&session),
                        if winners.is_empty() {
                            "なし".to_string()
                        } else {
                            super::party::mention_list(&winners)
                        }
                    )),
            ),
        )
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standings_text_format() {
        let qs = vec![("Q".to_string(), "A".to_string())];
        let mut s = LieQuizSession::new(&[1, 2, 3], qs).unwrap();
        s.next_round();
        s.submit_lie(1, "嘘1");
        s.submit_lie(2, "嘘2");
        s.build_choices();
        assert_eq!(
            standings_text(&s),
            "1. <@1> — 0点\n2. <@2> — 0点\n3. <@3> — 0点"
        );
        let empty = LieQuizSession::new(&[1, 2, 3], vec![]).unwrap();
        assert_eq!(
            standings_text(&empty),
            "1. <@1> — 0点\n2. <@2> — 0点\n3. <@3> — 0点"
        );
    }
}
