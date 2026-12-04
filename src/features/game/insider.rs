//! 潜入者の Discord 配線。
//! 元: core/game/insider/cog.py
//!
//! Python 版は /game ハブから `start_recruit` が呼ばれ、共通ロビー（60秒）
//! で集まった参加者で始める。ここでは `/insider` スラッシュコマンドから
//! 同じ進行を行う。質問フェーズは実時間の上限なし（マスターの回答回数
//! 40回で必ず終わる設計）で、マスターはボタンで はい/いいえ/関係ない を
//! 回答し、参加者は「お題を当てる」モーダルで挑戦する。お題が出たら
//! 投票フェーズ（60秒・セレクト）へ進む。勝者は party_ranking へ記録。

use std::time::Duration;

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, CreateActionRow, CreateButton, CreateEmbed, CreateInputText, CreateMessage,
    CreateModal, CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption, EditMessage,
    InputTextStyle,
};

use crate::features::{Context, Error};
use crate::logic::game::insider::{GameResult, InsiderGame, Phase};

use super::board::select_value;
use super::lobby::respond_ephemeral;
use super::party::{
    modal_field, prompt_modal, record_wins, recruit, respond_modal_ephemeral, run_guarded,
};

pub const GAME_ID: &str = "insider";
const RECRUIT_SECONDS: u64 = 60;
const VOTE_SECONDS: u64 = 60;
/// 質問フェーズのコレクタ上限（実質無制限。回答回数制で必ず終わる）。
const QUESTION_PHASE_CAP_SECONDS: u64 = 3600;
const MIN_PLAYERS: usize = 4;
const MAX_PLAYERS: usize = 8;

/// 役職の本人向け説明（Python 版 on_role 相当）。
pub fn role_text(game: &InsiderGame, user_id: u64) -> String {
    if user_id == game.master {
        format!(
            "あなたは **マスター** です。お題は **{}**。質問に正直に答えてください。",
            game.topic
        )
    } else if user_id == game.insider {
        format!(
            "あなたは **潜入者** です。お題は **{}**。バレないように誘導してください。",
            game.topic
        )
    } else {
        "あなたは **市民** です。お題は分かりません。質問してお題と潜入者を探してください。"
            .to_string()
    }
}

fn question_components() -> Vec<CreateActionRow> {
    vec![
        CreateActionRow::Buttons(vec![
            CreateButton::new("insider:role")
                .label("役職を見る")
                .style(ButtonStyle::Secondary),
            CreateButton::new("insider:guess")
                .label("お題を当てる")
                .style(ButtonStyle::Success),
        ]),
        CreateActionRow::Buttons(vec![
            CreateButton::new("insider:yes")
                .label("はい")
                .style(ButtonStyle::Primary),
            CreateButton::new("insider:no")
                .label("いいえ")
                .style(ButtonStyle::Primary),
            CreateButton::new("insider:na")
                .label("関係ない")
                .style(ButtonStyle::Primary),
        ]),
    ]
}

/// 潜入者を始めます（元: Insider.start_recruit）
#[poise::command(slash_command, rename = "insider")]
pub async fn insider(ctx: Context<'_>) -> Result<(), Error> {
    run_guarded(ctx, GAME_ID, run_session(ctx)).await
}

/// ハブからの開始（元: Insider.start_recruit）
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
        "🕵️ 潜入者 参加者募集",
        "お題を知っている潜入者を探すゲームです（4〜8名）。",
        RECRUIT_SECONDS,
        MIN_PLAYERS,
        MAX_PLAYERS,
    )
    .await?
    else {
        return Ok(());
    };
    let ids: Vec<u64> = members.iter().map(|m| m.user_id).collect();
    let mut game = {
        // ThreadRng は Send でないため StdRng を使う。
        let mut rng = rand::rngs::StdRng::from_rng(&mut rand::thread_rng())
            .expect("StdRng seed from thread_rng");
        match InsiderGame::new(&ids, None, &mut rng) {
            Ok(g) => g,
            Err(e) => {
                channel_id
                    .send_message(http, CreateMessage::new().content(e))
                    .await?;
                return Ok(());
            }
        }
    };

    // ---- 質問フェーズ ----
    let question_body = |game: &InsiderGame| {
        format!(
            "マスターは <@{}> です。お題はマスターと潜入者だけが知っています。\nチャットで自由に質問し、マスターはボタンで回答してください。\n回答は残り {} 回まで。お題が分かったら「お題を当てる」から答えてください。\n自分の役職は「役職を見る」で本人だけ確認できます。",
            game.master,
            game.question_limit - game.answers_used
        )
    };
    let mut panel = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(
                    CreateEmbed::new()
                        .title("🕵️ 潜入者 質問フェーズ")
                        .description(question_body(&game)),
                )
                .components(question_components()),
        )
        .await?;
    {
        let mut stream = Box::pin(
            panel
                .await_component_interactions(&shard)
                .timeout(Duration::from_secs(QUESTION_PHASE_CAP_SECONDS))
                .stream(),
        );
        while let Some(interaction) = stream.next().await {
            if game.phase != Phase::Question {
                break;
            }
            let uid = interaction.user.id.get();
            match interaction.data.custom_id.as_str() {
                "insider:role" => {
                    if !ids.contains(&uid) {
                        respond_ephemeral(http, &interaction, "参加者だけが見られます。").await?;
                    } else {
                        respond_ephemeral(http, &interaction, &role_text(&game, uid)).await?;
                    }
                }
                "insider:yes" | "insider:no" | "insider:na" => {
                    if uid != game.master {
                        respond_ephemeral(http, &interaction, "回答できるのはマスターだけです。")
                            .await?;
                        continue;
                    }
                    let label = match interaction.data.custom_id.as_str() {
                        "insider:yes" => "はい",
                        "insider:no" => "いいえ",
                        _ => "関係ない",
                    };
                    if !game.answer_question() {
                        respond_ephemeral(http, &interaction, "質問フェーズは終わっています。")
                            .await?;
                        continue;
                    }
                    channel_id
                        .send_message(
                            http,
                            CreateMessage::new().content(format!(
                                "マスターの回答: **{label}**（残り {} 回）",
                                game.question_limit - game.answers_used
                            )),
                        )
                        .await?;
                    super::board::defer_update(http, &interaction).await?;
                    if game.phase != Phase::Question {
                        panel
                            .edit(
                                http,
                                EditMessage::new()
                                    .embed(
                                        CreateEmbed::new()
                                            .title("🕵️ 潜入者 質問フェーズ")
                                            .description(
                                                "回答回数を使い切りました。結果発表に進みます。",
                                            ),
                                    )
                                    .components(vec![]),
                            )
                            .await?;
                        break;
                    }
                }
                "insider:guess" => {
                    if uid == game.master || !ids.contains(&uid) {
                        respond_ephemeral(
                            http,
                            &interaction,
                            "お題当てはマスター以外の参加者ができます。",
                        )
                        .await?;
                        continue;
                    }
                    let modal = CreateModal::new("insider:modal", "お題を当てる").components(vec![
                        CreateActionRow::InputText(
                            CreateInputText::new(InputTextStyle::Short, "お題", "topic")
                                .max_length(30)
                                .required(true),
                        ),
                    ]);
                    let Some(submit) =
                        prompt_modal(http, &shard, &interaction, modal, "insider:modal", uid, 60)
                            .await
                    else {
                        continue;
                    };
                    let text = modal_field(&submit, "topic");
                    if game.guess_topic(uid, &text) {
                        respond_modal_ephemeral(
                            http,
                            &submit,
                            &format!(
                                "🎉 <@{uid}> がお題「{}」を当てました！ 投票フェーズに進みます。",
                                game.topic
                            ),
                        )
                        .await?;
                        break;
                    } else {
                        respond_modal_ephemeral(http, &submit, "違います。").await?;
                    }
                }
                _ => {}
            }
        }
    }

    // ---- 投票フェーズ ----
    if game.phase == Phase::Vote {
        let options: Vec<CreateSelectMenuOption> = ids
            .iter()
            .enumerate()
            .filter(|(_, uid)| **uid != game.master)
            .map(|(i, uid)| {
                CreateSelectMenuOption::new(format!("プレイヤー {}", i + 1), uid.to_string())
            })
            .collect();
        let names = ids
            .iter()
            .enumerate()
            .filter(|(_, uid)| **uid != game.master)
            .map(|(i, uid)| format!("プレイヤー {}: <@{uid}>", i + 1))
            .collect::<Vec<_>>()
            .join("\n");
        panel
            .edit(
                http,
                EditMessage::new()
                    .embed(
                        CreateEmbed::new().title("🗳️ 潜入者は誰？").description(format!(
                            "お題は「{}」でした。潜入者だと思う人を選んでください（マスターは除く）。\n{names}\n{VOTE_SECONDS}秒で締め切ります。同票の場合は潜入者の勝ちです。",
                            game.topic
                        )),
                    )
                    .components(vec![CreateActionRow::SelectMenu(
                        CreateSelectMenu::new(
                            "insider:vote",
                            CreateSelectMenuKind::String { options },
                        )
                        .placeholder("潜入者だと思う人"),
                    )]),
            )
            .await?;
        let mut stream = Box::pin(
            panel
                .await_component_interactions(&shard)
                .timeout(Duration::from_secs(VOTE_SECONDS))
                .stream(),
        );
        while let Some(interaction) = stream.next().await {
            if interaction.data.custom_id != "insider:vote" {
                continue;
            }
            let uid = interaction.user.id.get();
            let Some(value) = select_value(&interaction) else {
                continue;
            };
            let Ok(suspect) = value.parse::<u64>() else {
                continue;
            };
            if game.vote(uid, suspect) {
                respond_ephemeral(http, &interaction, "投票しました。").await?;
            } else {
                respond_ephemeral(http, &interaction, "投票できませんでした。").await?;
            }
            if game.all_voted() {
                break;
            }
        }
        game.settle();
    }

    // ---- 結果 ----
    let result = game.result.unwrap_or(GameResult::Insider);
    let winners = match result {
        GameResult::Citizens => game.citizens(),
        GameResult::Insider => vec![game.insider],
    };
    record_wins(ctx.data(), guild_id, GAME_ID, &winners);
    let mut body = format!(
        "お題は「{}」でした。潜入者は <@{}> でした。\n",
        game.topic, game.insider
    );
    match result {
        GameResult::Citizens => body.push_str("🎉 市民の勝ちです！"),
        GameResult::Insider => {
            if game.guesser.is_none() {
                body.push_str("回答回数を使い切ってもお題が出ませんでした。潜入者の勝ちです！");
            } else {
                body.push_str("潜入者を見抜けませんでした。潜入者の勝ちです！");
            }
        }
    }
    channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(CreateEmbed::new().title("🕵️ 潜入者 結果").description(body)),
        )
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_text_by_role() {
        use rand::SeedableRng;
        let mut rng = rand::rngs::StdRng::seed_from_u64(42);
        let game = InsiderGame::new(&[1, 2, 3, 4], Some("りんご".to_string()), &mut rng).unwrap();
        assert!(role_text(&game, game.master).contains("マスター"));
        assert!(role_text(&game, game.master).contains("りんご"));
        assert!(role_text(&game, game.insider).contains("潜入者"));
        let citizen = game
            .citizens()
            .into_iter()
            .find(|p| *p != game.master)
            .unwrap();
        assert!(role_text(&game, citizen).contains("市民"));
        assert!(!role_text(&game, citizen).contains("りんご"));
    }
}
