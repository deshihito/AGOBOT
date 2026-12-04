//! ひとことヒント（Just One 系）の Discord 配線。
//! 元: core/game/justone/cog.py
//!
//! Python 版は /game ハブから `start_recruit` が呼ばれ、共通ロビー（60秒）
//! で集まった参加者で始める。ここでは `/justone` スラッシュコマンドから
//! 同じ進行を行う。各ラウンドは回答者以外が「お題を見る」でお題を確認し、
//! 「ヒントを出す」ボタン→モーダルで1単語のヒントを出す（60秒）。
//! 被ったヒントは消え、残ったヒントで回答者が「回答する」から当てる
//! （60秒）。全5ラウンドの協力ゲームのため、party_ranking への記録は
//! Python 版どおり行わない。

use std::time::Duration;

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use rand::seq::SliceRandom;
use serenity::{
    ButtonStyle, CreateActionRow, CreateButton, CreateEmbed, CreateInputText, CreateMessage,
    CreateModal, EditMessage, InputTextStyle,
};

use crate::features::{Context, Error};
use crate::logic::game::justone::{JustOneSession, ROUNDS_DEFAULT, WORDS};

use super::lobby::respond_ephemeral;
use super::party::{modal_field, prompt_modal, recruit, respond_modal_ephemeral, run_guarded};

pub const GAME_ID: &str = "justone";
const RECRUIT_SECONDS: u64 = 60;
const HINT_SECONDS: u64 = 60;
const GUESS_SECONDS: u64 = 60;
const MIN_PLAYERS: usize = 3;
const MAX_PLAYERS: usize = 8;

fn hint_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new("justone:look")
            .label("お題を見る")
            .style(ButtonStyle::Secondary),
        CreateButton::new("justone:hint")
            .label("ヒントを出す")
            .style(ButtonStyle::Primary),
    ])]
}

fn guess_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![CreateButton::new(
        "justone:answer",
    )
    .label("回答する")
    .style(ButtonStyle::Success)])]
}

/// ひとことヒントを始めます（元: JustOne.start_recruit）
#[poise::command(slash_command, rename = "justone")]
pub async fn justone(ctx: Context<'_>) -> Result<(), Error> {
    run_guarded(ctx, GAME_ID, run_session(ctx)).await
}

/// ハブからの開始（元: JustOne.start_recruit）
pub async fn start_from_hub(ctx: Context<'_>) -> Result<(), Error> {
    run_guarded(ctx, GAME_ID, run_session(ctx)).await
}

async fn run_session(ctx: Context<'_>) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let Some(members) = recruit(
        ctx,
        "💡 ひとことヒント 参加者募集",
        "ヒントが他の人と被ると消えてしまう協力ワードゲームです（3〜8名）。",
        RECRUIT_SECONDS,
        MIN_PLAYERS,
        MAX_PLAYERS,
    )
    .await?
    else {
        return Ok(());
    };
    let ids: Vec<u64> = members.iter().map(|m| m.user_id).collect();
    let words: Vec<String> = {
        let mut rng = rand::thread_rng();
        WORDS
            .choose_multiple(&mut rng, ROUNDS_DEFAULT)
            .map(|s| s.to_string())
            .collect()
    };
    let total_rounds = words.len();
    let mut session = match JustOneSession::new(&ids, words) {
        Ok(s) => s,
        Err(e) => {
            channel_id
                .send_message(http, CreateMessage::new().content(e))
                .await?;
            return Ok(());
        }
    };

    while let Some(word) = session.next_round() {
        let round_no = session.round_index + 1;
        let guesser = session.guesser().expect("round in progress");
        // ---- ヒントフェーズ ----
        let mut panel = channel_id
            .send_message(
                http,
                CreateMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .title(format!("💡 第{round_no}ラウンド / {total_rounds}"))
                            .description(format!(
                                "回答者は <@{guesser}> さんです。\n回答者以外の人は「お題を見る」でお題を確認し、「ヒントを出す」から1単語のヒントを入力してください（{HINT_SECONDS}秒）。\n被ったヒントは消えてしまいます。"
                            )),
                    )
                    .components(hint_components()),
            )
            .await?;
        {
            let mut stream = Box::pin(
                panel
                    .await_component_interactions(&shard)
                    .timeout(Duration::from_secs(HINT_SECONDS))
                    .stream(),
            );
            while let Some(interaction) = stream.next().await {
                let uid = interaction.user.id.get();
                match interaction.data.custom_id.as_str() {
                    "justone:look" => {
                        if uid == guesser {
                            respond_ephemeral(
                                http,
                                &interaction,
                                "あなたは回答者です。お題は見られません。",
                            )
                            .await?;
                        } else if ids.contains(&uid) {
                            respond_ephemeral(
                                http,
                                &interaction,
                                &format!("お題は **{word}** です。"),
                            )
                            .await?;
                        } else {
                            respond_ephemeral(http, &interaction, "参加者だけが見られます。")
                                .await?;
                        }
                    }
                    "justone:hint" => {
                        if uid == guesser || !ids.contains(&uid) {
                            respond_ephemeral(
                                http,
                                &interaction,
                                "ヒントを出せるのは回答者以外の参加者です。",
                            )
                            .await?;
                            continue;
                        }
                        if session.hints.iter().any(|(a, _)| *a == uid) {
                            respond_ephemeral(
                                http,
                                &interaction,
                                "このラウンドはもうヒントを出しています。",
                            )
                            .await?;
                            continue;
                        }
                        let modal =
                            CreateModal::new("justone:hint_modal", "ヒントを出す（1単語だけ）")
                                .components(vec![CreateActionRow::InputText(
                                    CreateInputText::new(InputTextStyle::Short, "ヒント", "hint")
                                        .max_length(30)
                                        .required(true),
                                )]);
                        let Some(submit) = prompt_modal(
                            http,
                            &shard,
                            &interaction,
                            modal,
                            "justone:hint_modal",
                            uid,
                            60,
                        )
                        .await
                        else {
                            continue;
                        };
                        let hint = modal_field(&submit, "hint");
                        if session.submit_hint(uid, &hint) {
                            respond_modal_ephemeral(http, &submit, "ヒントを受け付けました。")
                                .await?;
                        } else {
                            respond_modal_ephemeral(
                                http,
                                &submit,
                                "そのヒントは受け付けられませんでした（空白を含む・空など）。",
                            )
                            .await?;
                        }
                        if session.all_hints_in() {
                            break;
                        }
                    }
                    _ => {}
                }
            }
        }

        // ---- 回答フェーズ ----
        let (kept, removed) = session.kept_hints();
        let mut body = String::new();
        if removed.is_empty() {
            body.push_str("消えたヒントはありませんでした。\n");
        } else {
            body.push_str(&format!(
                "被って消えたヒント: {}\n",
                removed
                    .iter()
                    .map(|h| format!("「{h}」"))
                    .collect::<Vec<_>>()
                    .join(" ")
            ));
        }
        if kept.is_empty() {
            body.push_str("残ったヒントはありません…。勘で当ててください。\n");
        } else {
            body.push_str("残ったヒント:\n");
            for (uid, hint) in &kept {
                body.push_str(&format!("・<@{uid}> 「{hint}」\n"));
            }
        }
        body.push_str(&format!(
            "\n<@{guesser}> さん、「回答する」からお題を当ててください（{GUESS_SECONDS}秒）。"
        ));
        panel
            .edit(
                http,
                EditMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .title(format!("💡 第{round_no}ラウンド 回答"))
                            .description(body),
                    )
                    .components(guess_components()),
            )
            .await?;
        let mut answered = false;
        {
            let mut stream = Box::pin(
                panel
                    .await_component_interactions(&shard)
                    .timeout(Duration::from_secs(GUESS_SECONDS))
                    .stream(),
            );
            while let Some(interaction) = stream.next().await {
                if interaction.data.custom_id != "justone:answer" {
                    continue;
                }
                let uid = interaction.user.id.get();
                if uid != guesser {
                    respond_ephemeral(http, &interaction, "回答できるのは回答者だけです。").await?;
                    continue;
                }
                let modal =
                    CreateModal::new("justone:guess_modal", "お題を当てる").components(vec![
                        CreateActionRow::InputText(
                            CreateInputText::new(InputTextStyle::Short, "お題", "guess")
                                .max_length(30)
                                .required(true),
                        ),
                    ]);
                let Some(submit) = prompt_modal(
                    http,
                    &shard,
                    &interaction,
                    modal,
                    "justone:guess_modal",
                    uid,
                    60,
                )
                .await
                else {
                    continue;
                };
                let guess = modal_field(&submit, "guess");
                let ok = session.answer(&guess);
                answered = true;
                respond_modal_ephemeral(
                    http,
                    &submit,
                    if ok {
                        "🎉 正解です！"
                    } else {
                        "残念、不正解でした。"
                    },
                )
                .await?;
                break;
            }
        }
        let result_body = if !answered {
            format!("時間切れで回答がありませんでした。お題は **{word}** でした。")
        } else if session.guess.as_deref() == Some(word.as_str())
            || crate::logic::game::justone::normalize(session.guess.as_deref().unwrap_or_default())
                == crate::logic::game::justone::normalize(&word)
        {
            format!("🎉 <@{guesser}> さんが「{word}」を当てました！")
        } else {
            format!(
                "残念、<@{guesser}> さんの回答「{}」は外れでした。お題は **{word}** でした。",
                session.guess.as_deref().unwrap_or_default()
            )
        };
        panel
            .edit(
                http,
                EditMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .title(format!("💡 第{round_no}ラウンド 結果"))
                            .description(result_body),
                    )
                    .components(vec![]),
            )
            .await?;
        tokio::time::sleep(Duration::from_secs(3)).await;
    }

    channel_id
        .send_message(
            http,
            CreateMessage::new().embed(
                CreateEmbed::new()
                    .title("💡 ひとことヒント 終了")
                    .description(format!(
                    "全{total_rounds}ラウンド中、**{}ラウンド成功**でした。おつかれさまでした！",
                    session.successes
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
    fn constants_match_python() {
        assert_eq!(ROUNDS_DEFAULT, 5);
        assert_eq!(WORDS.len(), 160);
    }
}
