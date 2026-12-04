//! ワンナイト人狼の Discord 配線。
//! 元: core/game/onenight/cog.py
//!
//! Python 版は /game ハブから `start_recruit` が呼ばれ、共通ロビー（60秒）
//! で集まった参加者で始める。ここでは `/onenight` スラッシュコマンドから
//! 同じ進行を行う。夜フェーズ（90秒）は「役職確認と夜の行動」ボタンから
//! 本人限定で開始し、占い師は対象プレイヤー1人か中央2枚を、怪盗は交換
//! 相手をそれぞれ本人限定のボタンで選ぶ。議論（120秒、ホストが早終わり
//! 可）のあと投票（60秒・セレクト）で決着する。勝者は party_ranking へ。

use std::collections::HashMap;
use std::time::Duration;

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, ComponentInteractionCollector, CreateActionRow, CreateButton, CreateEmbed,
    CreateMessage, EditMessage,
};

use crate::features::{Context, Error};
use crate::logic::game::onenight::{role_info, OneNightSession, ROBBER, SEER, WOLF};

use super::lobby::respond_ephemeral;
use super::party::{mention_list, record_wins, recruit, run_guarded};

pub const GAME_ID: &str = "onenight";
const RECRUIT_SECONDS: u64 = 60;
const NIGHT_SECONDS: u64 = 90;
const DISCUSS_SECONDS: u64 = 120;
const VOTE_SECONDS: u64 = 60;
const MIN_PLAYERS: usize = 3;
const MAX_PLAYERS: usize = 6;

/// 夜の行動案内（Python 版 on_night_act の本人限定表示相当）。
pub fn night_intro(session: &OneNightSession, user_id: u64) -> String {
    let role = session.initial.get(&user_id).copied().unwrap_or("");
    let mut body = format!(
        "あなたの役職は **{}** です。\n{}",
        role,
        role_info(role).unwrap_or("")
    );
    if role == WOLF {
        let partners = session.wolf_partners(user_id);
        if partners.is_empty() {
            body.push_str("\n仲間の人狼はいません（もう1枚は中央にあるかもしれません）。");
        } else {
            let list = partners
                .iter()
                .map(|p| format!("<@{p}>"))
                .collect::<Vec<_>>()
                .join(" ");
            body.push_str(&format!("\n仲間の人狼: {list}"));
        }
    }
    body
}

/// ワンナイト人狼を始めます（元: OneNight.start_recruit）
#[poise::command(slash_command, rename = "onenight")]
pub async fn onenight(ctx: Context<'_>) -> Result<(), Error> {
    run_guarded(ctx, GAME_ID, run_session(ctx)).await
}

/// ハブからの開始（元: OneNight.start_recruit）
pub async fn start_from_hub(ctx: Context<'_>) -> Result<(), Error> {
    run_guarded(ctx, GAME_ID, run_session(ctx)).await
}

/// 本人限定のボタンコレクタ（ephemeral にはコレクタが張れないため、
/// shard 全体から custom_id 接頭辞＋押した本人で絞る）。
async fn await_own_button(
    shard: &serenity::ShardMessenger,
    prefix: &str,
    user_id: u64,
    timeout_seconds: u64,
) -> Option<serenity::ComponentInteraction> {
    let prefix = prefix.to_string();
    ComponentInteractionCollector::new(shard)
        .filter(move |i| i.data.custom_id.starts_with(&prefix) && i.user.id.get() == user_id)
        .timeout(Duration::from_secs(timeout_seconds))
        .await
}

async fn run_session(ctx: Context<'_>) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let guild_id = ctx.guild_id().map(|g| g.get()).unwrap_or(0);
    let host_id = ctx.author().id.get();
    let Some(members) = recruit(
        ctx,
        "🌙 ワンナイト人狼 参加者募集",
        "一夜で決着する人狼ゲームです（3〜6名）。",
        RECRUIT_SECONDS,
        MIN_PLAYERS,
        MAX_PLAYERS,
    )
    .await?
    else {
        return Ok(());
    };
    let ids: Vec<u64> = members.iter().map(|m| m.user_id).collect();
    let names: HashMap<u64, String> = members
        .iter()
        .map(|m| (m.user_id, m.name.clone()))
        .collect();
    let mut session = {
        // ブロック内に await があるため ThreadRng でなく StdRng を使う。
        let mut rng = rand::rngs::StdRng::from_rng(&mut rand::thread_rng())
            .expect("StdRng seed from thread_rng");
        match OneNightSession::new(&ids, &mut rng) {
            Ok(s) => s,
            Err(e) => {
                channel_id
                    .send_message(http, CreateMessage::new().content(e))
                    .await?;
                return Ok(());
            }
        }
    };

    // ---- 夜フェーズ ----
    let mut panel = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(
                    CreateEmbed::new().title("🌙 ワンナイト人狼 夜").description(format!(
                        "役職を配りました。「役職確認と夜の行動」から本人だけの画面で確認してください（{NIGHT_SECONDS}秒）。\n占い師と怪盗はその場で行動を選べます。"
                    )),
                )
                .components(vec![CreateActionRow::Buttons(vec![
                    CreateButton::new("onenight:act")
                        .label("役職確認と夜の行動")
                        .style(ButtonStyle::Primary),
                ])]),
        )
        .await?;
    let mut acted: Vec<u64> = Vec::new();
    {
        let mut stream = Box::pin(
            panel
                .await_component_interactions(&shard)
                .timeout(Duration::from_secs(NIGHT_SECONDS))
                .stream(),
        );
        while let Some(interaction) = stream.next().await {
            if interaction.data.custom_id != "onenight:act" {
                continue;
            }
            let uid = interaction.user.id.get();
            let Some(&role) = session.initial.get(&uid) else {
                respond_ephemeral(http, &interaction, "参加者だけが確認できます。").await?;
                continue;
            };
            if acted.contains(&uid) {
                respond_ephemeral(http, &interaction, "夜の行動は済んでいます。").await?;
                continue;
            }
            match role {
                SEER => {
                    let mut buttons: Vec<CreateButton> = ids
                        .iter()
                        .filter(|t| **t != uid)
                        .map(|t| {
                            CreateButton::new(format!("onenight:seer:{t}"))
                                .label(format!(
                                    "{} を占う",
                                    names.get(t).cloned().unwrap_or_default()
                                ))
                                .style(ButtonStyle::Primary)
                        })
                        .collect();
                    buttons.push(
                        CreateButton::new("onenight:seer:center")
                            .label("中央の2枚を見る")
                            .style(ButtonStyle::Secondary),
                    );
                    respond_ephemeral_with_buttons(
                        http,
                        &interaction,
                        &format!("{}\n誰を占いますか？", night_intro(&session, uid)),
                        vec![CreateActionRow::Buttons(buttons)],
                    )
                    .await?;
                    if let Some(pick) = await_own_button(&shard, "onenight:seer:", uid, 30).await {
                        let cid = pick.data.custom_id.clone();
                        super::board::defer_update(http, &pick).await?;
                        if cid == "onenight:seer:center" {
                            let center = session.seer_view_center(uid).join(" / ");
                            super::party::followup_ephemeral(
                                http,
                                &pick,
                                &format!("中央の2枚は **{center}** でした。"),
                            )
                            .await?;
                        } else if let Some(target) = cid
                            .strip_prefix("onenight:seer:")
                            .and_then(|s| s.parse::<u64>().ok())
                        {
                            let seen = session.seer_view_player(uid, target);
                            super::party::followup_ephemeral(
                                http,
                                &pick,
                                &format!("<@{target}> の役職は **{seen}** でした。",),
                            )
                            .await?;
                        }
                        acted.push(uid);
                    }
                }
                ROBBER => {
                    let buttons: Vec<CreateButton> = ids
                        .iter()
                        .filter(|t| **t != uid)
                        .map(|t| {
                            CreateButton::new(format!("onenight:rob:{t}"))
                                .label(format!(
                                    "{} と交換",
                                    names.get(t).cloned().unwrap_or_default()
                                ))
                                .style(ButtonStyle::Primary)
                        })
                        .collect();
                    respond_ephemeral_with_buttons(
                        http,
                        &interaction,
                        &format!(
                            "{}\n誰と役職を交換しますか？（押さなければ交換しません）",
                            night_intro(&session, uid)
                        ),
                        vec![CreateActionRow::Buttons(buttons)],
                    )
                    .await?;
                    if let Some(pick) = await_own_button(&shard, "onenight:rob:", uid, 30).await {
                        let cid = pick.data.custom_id.clone();
                        super::board::defer_update(http, &pick).await?;
                        if let Some(target) = cid
                            .strip_prefix("onenight:rob:")
                            .and_then(|s| s.parse::<u64>().ok())
                        {
                            session.set_robber_target(uid, target);
                            let new_role = session.initial.get(&target).copied().unwrap_or("");
                            super::party::followup_ephemeral(
                                http,
                                &pick,
                                &format!(
                                    "<@{target}> と交換しました。あなたの新しい役職は **{new_role}** です。"
                                ),
                            )
                            .await?;
                        }
                        acted.push(uid);
                    }
                }
                _ => {
                    respond_ephemeral(http, &interaction, &night_intro(&session, uid)).await?;
                    acted.push(uid);
                }
            }
            if acted.len() >= ids.len() {
                break;
            }
        }
    }
    session.resolve_night();
    panel
        .edit(
            http,
            EditMessage::new()
                .embed(
                    CreateEmbed::new()
                        .title("🌙 夜が明けました")
                        .description("夜の行動が終わりました。議論を始めてください。"),
                )
                .components(vec![]),
        )
        .await?;

    // ---- 議論フェーズ ----
    let mut discuss = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(
                    CreateEmbed::new().title("☀️ 議論フェーズ").description(format!(
                        "人狼だと思う人を話し合ってください（{DISCUSS_SECONDS}秒）。ホストは「議論を終える」で投票へ進めます。"
                    )),
                )
                .components(vec![CreateActionRow::Buttons(vec![
                    CreateButton::new("onenight:end_discuss")
                        .label("議論を終える（ホスト）")
                        .style(ButtonStyle::Secondary),
                ])]),
        )
        .await?;
    {
        let mut stream = Box::pin(
            discuss
                .await_component_interactions(&shard)
                .timeout(Duration::from_secs(DISCUSS_SECONDS))
                .stream(),
        );
        while let Some(interaction) = stream.next().await {
            if interaction.data.custom_id != "onenight:end_discuss" {
                continue;
            }
            if interaction.user.id.get() == host_id {
                super::board::defer_update(http, &interaction).await?;
                break;
            }
            respond_ephemeral(http, &interaction, "議論を終えられるのはホストだけです。").await?;
        }
    }
    discuss
        .edit(
            http,
            EditMessage::new()
                .embed(
                    CreateEmbed::new()
                        .title("☀️ 議論フェーズ")
                        .description("議論が終わりました。"),
                )
                .components(vec![]),
        )
        .await?;

    // ---- 投票フェーズ ----
    let buttons: Vec<CreateButton> = ids
        .iter()
        .map(|t| {
            CreateButton::new(format!("onenight:vote:{t}"))
                .label(format!(
                    "{} に投票",
                    names.get(t).cloned().unwrap_or_default()
                ))
                .style(ButtonStyle::Danger)
        })
        .collect();
    let mut vote_panel = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(
                    CreateEmbed::new().title("🗳️ 投票フェーズ").description(format!(
                        "処刑したい人を選んでください（{VOTE_SECONDS}秒）。全員が投票すると締め切ります。"
                    )),
                )
                .components(vec![CreateActionRow::Buttons(buttons)]),
        )
        .await?;
    let mut voted: Vec<u64> = Vec::new();
    {
        let mut stream = Box::pin(
            vote_panel
                .await_component_interactions(&shard)
                .timeout(Duration::from_secs(VOTE_SECONDS))
                .stream(),
        );
        while let Some(interaction) = stream.next().await {
            let cid = interaction.data.custom_id.clone();
            let Some(target) = cid
                .strip_prefix("onenight:vote:")
                .and_then(|s| s.parse::<u64>().ok())
            else {
                continue;
            };
            let uid = interaction.user.id.get();
            if session.vote(uid, target) {
                voted.push(uid);
                respond_ephemeral(http, &interaction, "投票しました。").await?;
            } else {
                respond_ephemeral(http, &interaction, "投票できませんでした。").await?;
            }
            if voted.len() >= ids.len() {
                break;
            }
        }
    }
    let result = session.result();
    record_wins(ctx.data(), guild_id, GAME_ID, &result.winners);
    let mut body = String::new();
    body.push_str("最終役職:\n");
    for uid in &ids {
        let role = session.final_roles.get(uid).copied().unwrap_or("");
        body.push_str(&format!("・<@{uid}> — {role}\n"));
    }
    body.push_str(&format!("\n中央のカード: {}\n", session.center.join(" / ")));
    if result.executed.is_empty() {
        body.push_str("誰も処刑されませんでした。\n");
    } else {
        let list = result
            .executed
            .iter()
            .map(|uid| format!("<@{uid}>"))
            .collect::<Vec<_>>()
            .join(" ");
        body.push_str(&format!("処刑されたのは {list} でした。\n"));
    }
    body.push_str(if result.village_win {
        "🎉 村人陣営の勝ちです！"
    } else {
        "人狼陣営の勝ちです。"
    });
    body.push_str(&format!(
        "\n勝者: {}",
        if result.winners.is_empty() {
            "なし".to_string()
        } else {
            mention_list(&result.winners)
        }
    ));
    vote_panel
        .edit(
            http,
            EditMessage::new()
                .embed(
                    CreateEmbed::new()
                        .title("🌙 ワンナイト人狼 結果")
                        .description(body),
                )
                .components(vec![]),
        )
        .await?;
    Ok(())
}

/// ボタン付きの ephemeral 応答（onenight の夜行動用に lobby の応答を拡張）。
async fn respond_ephemeral_with_buttons(
    http: &serenity::Context,
    interaction: &serenity::ComponentInteraction,
    content: &str,
    components: Vec<CreateActionRow>,
) -> Result<(), Error> {
    interaction
        .create_response(
            http,
            serenity::CreateInteractionResponse::Message(
                serenity::CreateInteractionResponseMessage::new()
                    .content(content)
                    .components(components)
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn night_intro_by_role() {
        use rand::SeedableRng;
        let mut rng = rand::rngs::StdRng::seed_from_u64(7);
        let s = OneNightSession::new(&[1, 2, 3, 4], &mut rng).unwrap();
        for uid in [1u64, 2, 3, 4] {
            let text = night_intro(&s, uid);
            assert!(text.contains("あなたの役職は"));
            let role = s.initial[&uid];
            assert!(text.contains(role));
            if role == WOLF {
                // 狼の紹介文には仲間情報が付く。
                assert!(text.contains("仲間の人狼"));
            }
        }
    }
}
