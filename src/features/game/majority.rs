//! マジョリティ連想ゲームの Discord 配線。
//! 元: core/game/majority/cog.py
//!
//! Python 版は /game ハブから `start_recruit` が呼ばれ、共通ロビー（60秒）
//! で集まった参加者で始める。ここでは `/majority` スラッシュコマンド
//! から同じ進行を行う。各ラウンドはお題を出し、「答えを出す」ボタン→
//! モーダルで回答を集める（45秒）。同じ答えを書いた人数がそのまま得点
//! （1人だけの答えは0点）。全5ラウンド。勝者は party_ranking へ記録する。

use std::collections::HashMap;
use std::time::Duration;

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use rand::seq::SliceRandom;
use serenity::{
    ButtonStyle, CreateActionRow, CreateButton, CreateEmbed, CreateInputText, CreateMessage,
    CreateModal, EditMessage, InputTextStyle,
};

use crate::features::{Context, Error};
use crate::logic::game::majority::{MajoritySession, TallyResult, TOPICS};

use super::lobby::respond_ephemeral;
use super::party::{
    modal_field, names_of, prompt_modal, record_wins, recruit, respond_modal_ephemeral, run_guarded,
};

pub const GAME_ID: &str = "majority";
const RECRUIT_SECONDS: u64 = 60;
const ANSWER_SECONDS: u64 = 45;
const ROUNDS: usize = 5;
const MIN_PLAYERS: usize = 3;
const MAX_PLAYERS: usize = 99;

/// 集計結果の本文（グループ→得点の順に並べる）。
pub fn tally_text(result: &TallyResult, names: &HashMap<u64, String>) -> String {
    let gained: HashMap<u64, i32> = result.gained.iter().cloned().collect();
    let mut groups: Vec<&(String, Vec<u64>)> = result.groups.iter().collect();
    groups.sort_by_key(|g| std::cmp::Reverse(g.1.len()));
    let mut lines = Vec::new();
    for (answer, members) in groups {
        let pts = gained.get(&members[0]).copied().unwrap_or(0);
        let who = members
            .iter()
            .map(|uid| format!("<@{uid}>"))
            .collect::<Vec<_>>()
            .join(" ");
        let _ = names;
        lines.push(format!(
            "「{answer}」— {}人（{who}）: **{pts}点**",
            members.len()
        ));
    }
    if lines.is_empty() {
        lines.push("回答がありませんでした。".to_string());
    }
    lines.join("\n")
}

/// 順位表の本文。
pub fn standings_text(session: &MajoritySession) -> String {
    session
        .standings()
        .iter()
        .enumerate()
        .map(|(i, (uid, score))| format!("{}. <@{uid}> — {score}点", i + 1))
        .collect::<Vec<_>>()
        .join("\n")
}

fn answer_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![CreateButton::new(
        "majority:answer",
    )
    .label("答えを出す")
    .style(ButtonStyle::Primary)])]
}

/// マジョリティを始めます（元: Majority.start_recruit）
#[poise::command(slash_command, rename = "majority")]
pub async fn majority(ctx: Context<'_>) -> Result<(), Error> {
    run_guarded(ctx, GAME_ID, run_session(ctx)).await
}

/// ハブからの開始（元: Majority.start_recruit）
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
        "🗳️ マジョリティ 参加者募集",
        "お題に全員が答えを出し、同じ答えを書いた人数が多いほど得点になるゲームです（3名〜）。",
        RECRUIT_SECONDS,
        MIN_PLAYERS,
        MAX_PLAYERS,
    )
    .await?
    else {
        return Ok(());
    };
    let names = names_of(&members);
    let ids: Vec<u64> = members.iter().map(|m| m.user_id).collect();
    let topics: Vec<String> = {
        let mut rng = rand::thread_rng();
        TOPICS
            .choose_multiple(&mut rng, ROUNDS)
            .map(|s| s.to_string())
            .collect()
    };
    let mut session = MajoritySession::new(&topics);
    for id in &ids {
        session.add_player(*id);
    }

    let total_rounds = topics.len();
    while let Some(topic) = session.next_round() {
        let round_no = session.index + 1;
        let mut panel = channel_id
            .send_message(
                http,
                CreateMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .title(format!("🗳️ 第{round_no}ラウンド / {total_rounds}"))
                            .description(format!(
                                "お題: **{topic}**\n「答えを出す」ボタンから、みんなが書きそうな答えを1つ出してください（{ANSWER_SECONDS}秒）。"
                            )),
                    )
                    .components(answer_components()),
            )
            .await?;
        {
            let mut stream = Box::pin(
                panel
                    .await_component_interactions(&shard)
                    .timeout(Duration::from_secs(ANSWER_SECONDS))
                    .stream(),
            );
            while let Some(interaction) = stream.next().await {
                if interaction.data.custom_id != "majority:answer" {
                    continue;
                }
                let uid = interaction.user.id.get();
                if !ids.contains(&uid) {
                    respond_ephemeral(http, &interaction, "参加者だけが答えを出せます。").await?;
                    continue;
                }
                if session.answers.iter().any(|(a, _)| *a == uid) {
                    respond_ephemeral(http, &interaction, "このラウンドはもう答えを出しています。")
                        .await?;
                    continue;
                }
                let modal = CreateModal::new("majority:modal", "答えを出す").components(vec![
                    CreateActionRow::InputText(
                        CreateInputText::new(InputTextStyle::Short, "答え", "answer")
                            .max_length(50)
                            .required(true),
                    ),
                ]);
                let Some(submit) =
                    prompt_modal(http, &shard, &interaction, modal, "majority:modal", uid, 60)
                        .await
                else {
                    continue;
                };
                let answer = modal_field(&submit, "answer");
                if session.submit(uid, &answer) {
                    respond_modal_ephemeral(http, &submit, "答えを受け付けました。").await?;
                } else {
                    respond_modal_ephemeral(
                        http,
                        &submit,
                        "その答えは受け付けられませんでした（空の答え・二重提出など）。",
                    )
                    .await?;
                }
                if session.all_answered() {
                    break;
                }
            }
        }
        let result = session.tally();
        panel
            .edit(
                http,
                EditMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .title(format!("🗳️ 第{round_no}ラウンド 結果"))
                            .description(format!(
                                "お題: **{topic}**\n{}",
                                tally_text(&result, &names)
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
            CreateMessage::new().embed(
                CreateEmbed::new()
                    .title("🗳️ マジョリティ 終了")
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

    fn names() -> HashMap<u64, String> {
        HashMap::from([
            (1, "a".to_string()),
            (2, "b".to_string()),
            (3, "c".to_string()),
        ])
    }

    #[test]
    fn tally_text_groups_by_count() {
        let mut s = MajoritySession::new(&["お題".to_string()]);
        s.add_player(1);
        s.add_player(2);
        s.add_player(3);
        s.next_round();
        s.submit(1, "りんご");
        s.submit(2, "りんご");
        s.submit(3, "バナナ");
        let text = tally_text(&s.tally(), &names());
        assert!(text.contains("「りんご」— 2人（<@1> <@2>）: **2点**"));
        assert!(text.contains("「バナナ」— 1人（<@3>）: **0点**"));
    }

    #[test]
    fn standings_text_format() {
        let mut s = MajoritySession::new(&["お題".to_string()]);
        s.add_player(1);
        s.add_player(2);
        s.next_round();
        s.submit(1, "x");
        s.submit(2, "x");
        s.tally();
        let text = standings_text(&s);
        assert_eq!(text, "1. <@1> — 2点\n2. <@2> — 2点");
    }
}
