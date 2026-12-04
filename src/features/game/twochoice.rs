//! 究極の二択の Discord 配線。
//! 元: core/game/twochoice/cog.py
//!
//! Python 版は /game ハブから `start_recruit(interaction)` が呼ばれ、
//! 押したチャンネルでそのままセッションが始まる。ここでは
//! `/twochoice` スラッシュコマンドから同じ進行を行う。
//! お題を 5 題出し、各題 20 秒ボタンで投票（変更可）、結果は割合と
//! 少数派とあわせて表示する。参加記録は game_records へ残す。
//!
//! TODO(未移植への依存):
//! - 結果の棒グラフ画像（board_image.render_bars）は未配線のため、
//!   結果パネルはテキストのみ（割合は本文に含まれる）。

use std::collections::HashMap;
use std::time::Duration;

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, CreateActionRow, CreateButton, CreateEmbed, CreateMessage, EditMessage,
};

use crate::features::{Context, Error};
use crate::logic::game::twochoice::{minority_side, pick_questions, tally, QUESTIONS_PER_SESSION};

use super::lobby::respond_ephemeral;

pub const GAME_ID: &str = "twochoice";
/// 1 題の投票時間（秒、Python 版 VOTE_SECONDS）。
pub const VOTE_SECONDS: u64 = 20;

/// 結果本文（Python 版 _run_session の結果組み立て）。
pub fn result_text(opt_a: &str, opt_b: &str, votes: &HashMap<u64, char>) -> String {
    let (a, b) = tally(votes);
    let total = a + b;
    if total == 0 {
        return "投票がありませんでした。".to_string();
    }
    let pa = a * 100 / total;
    let pb = 100 - pa;
    let mut lines = vec![
        format!("A: {opt_a} — {a}票（{pa}%）"),
        format!("B: {opt_b} — {b}票（{pb}%）"),
    ];
    match minority_side(votes) {
        Some(side) => lines.push(format!("少数派は **{side}** でした。")),
        None => lines.push("ちょうど同数でした。".to_string()),
    }
    lines.join("\n")
}

/// 究極の二択のセッションを進行します（元: TwoChoice.start_recruit）
#[poise::command(slash_command, rename = "twochoice")]
pub async fn twochoice(ctx: Context<'_>) -> Result<(), Error> {
    start_from_hub(ctx).await
}

/// ハブからの開始（スラッシュコマンドと同じ進行）。
pub async fn start_from_hub(ctx: Context<'_>) -> Result<(), Error> {
    let channel_id = ctx.channel_id().get();
    let already_active = {
        let mut active = ctx.data().twochoice_active_channels.lock().unwrap();
        !active.insert(channel_id)
    };
    if already_active {
        ctx.send(
            poise::CreateReply::default()
                .content("このチャンネルでは既に二択が進行中です。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let result = run_session(ctx).await;
    ctx.data()
        .twochoice_active_channels
        .lock()
        .unwrap()
        .remove(&channel_id);
    result
}

/// セッション本体（元: TwoChoice._run_session）。
async fn run_session(ctx: Context<'_>) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    ctx.send(poise::CreateReply::default().content("究極の二択を始めます。"))
        .await?;

    let questions = {
        let mut rng = rand::thread_rng();
        pick_questions(&mut rng, QUESTIONS_PER_SESSION)
    };
    let total_questions = questions.len();
    let mut per_user_votes: HashMap<u64, i64> = HashMap::new();
    let mut per_user_minority: HashMap<u64, i64> = HashMap::new();
    let mut last_panel: Option<serenity::Message> = None;

    for (index, (opt_a, opt_b)) in questions.iter().enumerate() {
        let idx = index + 1;
        let mut panel = channel_id
            .send_message(
                http,
                CreateMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .title(format!("⚖ 究極の二択（{idx}/{total_questions}）"))
                            .description(format!(
                                "**A: {opt_a}**\n**B: {opt_b}**\n\n{VOTE_SECONDS}秒で締め切ります。どちらか押してください。"
                            )),
                    )
                    .components(vec![CreateActionRow::Buttons(vec![
                        CreateButton::new("twochoice:a")
                            .label("A")
                            .style(ButtonStyle::Primary),
                        CreateButton::new("twochoice:b")
                            .label("B")
                            .style(ButtonStyle::Primary),
                    ])]),
            )
            .await?;

        let mut votes: HashMap<u64, char> = HashMap::new();
        {
            let mut stream = Box::pin(
                panel
                    .await_component_interactions(&shard)
                    .timeout(Duration::from_secs(VOTE_SECONDS))
                    .stream(),
            );
            while let Some(interaction) = stream.next().await {
                let side = match interaction.data.custom_id.as_str() {
                    "twochoice:a" => 'A',
                    "twochoice:b" => 'B',
                    _ => continue,
                };
                votes.insert(interaction.user.id.get(), side);
                respond_ephemeral(
                    http,
                    &interaction,
                    &format!(
                        "{side} に投票しました（現在 {} 票）。締め切りまでに変更もできます。",
                        votes.len()
                    ),
                )
                .await?;
            }
        }

        if !votes.is_empty() {
            let minority = minority_side(&votes);
            for (uid, side) in &votes {
                *per_user_votes.entry(*uid).or_insert(0) += 1;
                if minority == Some(*side) {
                    *per_user_minority.entry(*uid).or_insert(0) += 1;
                }
            }
        }
        // 結果パネルに差し替える（Python 版 game_panels.replace 相当）。
        panel
            .edit(
                http,
                EditMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .title(format!("⚖ 結果（{idx}/{total_questions}）"))
                            .description(result_text(opt_a, opt_b, &votes)),
                    )
                    .components(vec![]),
            )
            .await?;
        last_panel = Some(panel);
        tokio::time::sleep(Duration::from_secs(3)).await;
    }

    {
        let mut records = ctx.data().game_records.lock().unwrap();
        for (uid, count) in &per_user_votes {
            records.record_twochoice(
                *uid as i64,
                *count,
                per_user_minority.get(uid).copied().unwrap_or(0),
            );
        }
    }
    // 最後の結果パネルを片付け、終了の 1 通だけを残す。
    if let Some(panel) = last_panel {
        let _ = panel.delete(http).await;
    }
    channel_id
        .send_message(
            http,
            CreateMessage::new().embed(
                CreateEmbed::new().title("⚖ 究極の二択 終了").description(format!(
                    "{total_questions}題が終わりました。参加してくれた {} 人、ありがとうございました。",
                    per_user_votes.len()
                )),
            ),
        )
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn votes(pairs: &[(u64, char)]) -> HashMap<u64, char> {
        pairs.iter().copied().collect()
    }

    #[test]
    fn result_text_no_votes() {
        assert_eq!(
            result_text("犬派", "猫派", &HashMap::new()),
            "投票がありませんでした。"
        );
    }

    #[test]
    fn result_text_percentages_and_minority() {
        // A 2票 / B 1票 → 66% / 34%、少数派は B。
        let text = result_text("犬派", "猫派", &votes(&[(1, 'A'), (2, 'A'), (3, 'B')]));
        assert_eq!(
            text,
            "A: 犬派 — 2票（66%）\nB: 猫派 — 1票（34%）\n少数派は **B** でした。"
        );
        // 同数は割合 50/50 で「ちょうど同数でした。」
        let text = result_text("犬派", "猫派", &votes(&[(1, 'A'), (2, 'B')]));
        assert_eq!(
            text,
            "A: 犬派 — 1票（50%）\nB: 猫派 — 1票（50%）\nちょうど同数でした。"
        );
    }
}
