//! ワードウルフの Discord 配線。
//! 元: core/game/wordwolf/cog.py
//!
//! Python 版は /game ハブから `start_recruit` が呼ばれ、共通ロビー（60秒）
//! で集まった参加者で始める。ここでは `/wordwolf` スラッシュコマンドから
//! 同じ進行を行う。お題ワードは「ワード確認」ボタンで本人だけに表示し、
//! 雑談フェーズ（5分）のあいだパネルのセレクトからチャレンジできる。
//! ※ Python 版のチャレンジは「チャットで Bot をメンションして対象を
//! 指名」する方式だが、配線ではパネルのセレクトで代替している（差分）。
//! 1分ごとの残り時間・チャレンジ残数の告知も Python 版にはあるが、
//! ここではパネルの表示更新で代替する。勝者は party_ranking へ記録する。

use std::time::Duration;

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, CreateActionRow, CreateButton, CreateEmbed, CreateMessage, CreateSelectMenu,
    CreateSelectMenuKind, CreateSelectMenuOption, EditMessage,
};

use crate::features::{Context, Error};
use crate::logic::game::wordwolf::{
    ChallengeOutcome, GameResult, WordWolfSession, CHAT_MINUTES, MIN_PLAYERS, RECRUIT_SECONDS,
};

/// 制限時間切れのときの結果（Python 版は時間切れでウルフの勝ち）。
const TIMEOUT_RESULT: GameResult = GameResult::WolfWin;

use super::board::select_value;
use super::lobby::respond_ephemeral;
use super::party::{mention_list, record_wins, recruit, run_guarded};

pub const GAME_ID: &str = "wordwolf";
const MAX_PLAYERS: usize = 12;

/// チャレンジ結果の公開文（Python 版 _announce 相当）。
pub fn challenge_text(outcome: &ChallengeOutcome, challenger: u64, target: u64) -> String {
    match outcome {
        ChallengeOutcome::WolfSelfDestruct => {
            format!("💥 <@{challenger}> のチャレンジは自爆でした…。")
        }
        ChallengeOutcome::WolfCaught => {
            format!("🎯 <@{challenger}> がウルフ <@{target}> を捕まえました！")
        }
        ChallengeOutcome::MissContinue => {
            format!("❌ <@{target}> はウルフではありませんでした。話し合いを続けてください。")
        }
        ChallengeOutcome::MissChallengesExhausted => {
            format!("❌ <@{target}> はウルフではありませんでした。チャレンジを使い切りました…。")
        }
        ChallengeOutcome::MissFewAlive => {
            format!("❌ <@{target}> はウルフではありませんでした。")
        }
    }
}

/// ワードウルフを始めます（元: WordWolf.start_recruit）
#[poise::command(slash_command, rename = "wordwolf")]
pub async fn wordwolf(ctx: Context<'_>) -> Result<(), Error> {
    run_guarded(ctx, GAME_ID, run_session(ctx)).await
}

/// ハブからの開始（元: WordWolf.start_recruit）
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
        "🐺 ワードウルフ 参加者募集",
        "1人だけ違うワードが配られます。話し合いでウルフを見つけ、チャレンジで指名してください（3名以上）。",
        RECRUIT_SECONDS,
        MIN_PLAYERS,
        MAX_PLAYERS,
    )
    .await?
    else {
        return Ok(());
    };
    let ids: Vec<u64> = members.iter().map(|m| m.user_id).collect();
    let mut session = WordWolfSession::new("standard");
    {
        let mut rng = rand::thread_rng();
        session.begin(ids.clone(), &mut rng);
    }

    let panel_body = |session: &WordWolfSession, log: &[String]| {
        let alive = session
            .alive_players
            .iter()
            .map(|u| format!("<@{u}>"))
            .collect::<Vec<_>>()
            .join(" ");
        format!(
            "お題リスト「{}」からワードを配りました。「ワード確認」で自分のワードを確認してください。\n雑談しながらウルフだと思う人をチャレンジで指名してください（残り {} 回）。\n制限時間: {}分。\n\n生存者: {}\n{}",
            session.list_name(),
            session.remaining_challenges,
            CHAT_MINUTES,
            alive,
            if log.is_empty() {
                String::new()
            } else {
                format!("\n{}", log.join("\n"))
            }
        )
    };
    let challenge_options = |session: &WordWolfSession| {
        session
            .alive_players
            .iter()
            .enumerate()
            .map(|(i, uid)| {
                CreateSelectMenuOption::new(format!("プレイヤー {}", i + 1), uid.to_string())
            })
            .collect::<Vec<_>>()
    };
    let panel_components = |session: &WordWolfSession| {
        let mut rows = vec![CreateActionRow::Buttons(vec![CreateButton::new(
            "wordwolf:look",
        )
        .label("ワード確認")
        .style(ButtonStyle::Secondary)])];
        rows.push(CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                "wordwolf:challenge",
                CreateSelectMenuKind::String {
                    options: challenge_options(session),
                },
            )
            .placeholder("チャレンジ: ウルフだと思う人"),
        ));
        rows
    };

    let mut log: Vec<String> = Vec::new();
    let mut final_result: Option<GameResult> = None;
    let mut panel = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(
                    CreateEmbed::new()
                        .title("🐺 ワードウルフ")
                        .description(panel_body(&session, &log)),
                )
                .components(panel_components(&session)),
        )
        .await?;
    {
        let mut stream = Box::pin(
            panel
                .await_component_interactions(&shard)
                .timeout(Duration::from_secs(CHAT_MINUTES * 60))
                .stream(),
        );
        while let Some(interaction) = stream.next().await {
            if !session.game_running {
                break;
            }
            let uid = interaction.user.id.get();
            match interaction.data.custom_id.as_str() {
                "wordwolf:look" => match session.word_of(uid) {
                    Some(word) => {
                        respond_ephemeral(
                            http,
                            &interaction,
                            &format!("あなたのワードは **{word}** です。"),
                        )
                        .await?
                    }
                    None => {
                        respond_ephemeral(http, &interaction, "参加者だけが見られます。").await?
                    }
                },
                "wordwolf:challenge" => {
                    let Some(value) = select_value(&interaction) else {
                        continue;
                    };
                    let Ok(target) = value.parse::<u64>() else {
                        continue;
                    };
                    if !session.alive_players.contains(&uid) {
                        respond_ephemeral(
                            http,
                            &interaction,
                            "チャレンジできるのは生存している参加者だけです。",
                        )
                        .await?;
                        continue;
                    }
                    if target == uid {
                        respond_ephemeral(http, &interaction, "自分にはチャレンジできません。")
                            .await?;
                        continue;
                    }
                    let outcome = session.execute_challenge(uid, target);
                    if let Some(result) = outcome.game_result() {
                        final_result = Some(result);
                    }
                    log.push(challenge_text(&outcome, uid, target));
                    super::board::defer_update(http, &interaction).await?;
                    panel
                        .edit(
                            http,
                            EditMessage::new()
                                .embed(
                                    CreateEmbed::new()
                                        .title("🐺 ワードウルフ")
                                        .description(panel_body(&session, &log)),
                                )
                                .components(panel_components(&session)),
                        )
                        .await?;
                }
                _ => {}
            }
        }
    }

    // ---- 結果 ----
    let result = final_result.unwrap_or(TIMEOUT_RESULT);
    let winners = session.winners(result);
    record_wins(ctx.data(), guild_id, GAME_ID, &winners);
    let wolf_id = session.wolf.unwrap_or(0);
    let wolf_word = session.word_of(wolf_id).unwrap_or("").to_string();
    let majority_word = session
        .players
        .iter()
        .find(|uid| **uid != wolf_id)
        .and_then(|uid| session.word_of(*uid))
        .unwrap_or("")
        .to_string();
    let body = format!(
        "多数派のワードは **{majority_word}**、ウルフ <@{wolf_id}> のワードは **{wolf_word}** でした。\n{}\n勝者: {}",
        match result {
            GameResult::VillagerWin => "🎉 市民の勝ちです！",
            GameResult::WolfWin => "🐺 ウルフの勝ちです。",
        },
        if winners.is_empty() {
            "なし".to_string()
        } else {
            mention_list(&winners)
        }
    );
    panel
        .edit(
            http,
            EditMessage::new()
                .embed(
                    CreateEmbed::new()
                        .title("🐺 ワードウルフ 結果")
                        .description(body),
                )
                .components(vec![]),
        )
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn challenge_text_variants() {
        assert!(challenge_text(&ChallengeOutcome::WolfCaught, 1, 2).contains("捕まえました"));
        assert!(challenge_text(&ChallengeOutcome::WolfSelfDestruct, 1, 2).contains("自爆"));
        assert!(challenge_text(&ChallengeOutcome::MissContinue, 1, 2).contains("ではありません"));
        assert!(
            challenge_text(&ChallengeOutcome::MissChallengesExhausted, 1, 2).contains("使い切り")
        );
        assert!(challenge_text(&ChallengeOutcome::MissFewAlive, 1, 2).contains("ではありません"));
    }
}
