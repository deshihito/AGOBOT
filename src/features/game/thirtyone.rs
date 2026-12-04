//! 31ゲームの Discord 配線。
//! 元: core/game/thirtyone/cog.py
//!
//! Python 版は /game ハブから `start_recruit` が呼ばれ、共通ロビー（30秒）
//! で集まった参加者で始める。ここでは `/thirtyone` スラッシュコマンド
//! から同じ進行を行う。手番は30秒で、時間切れは自動で +1 する
//! （Python 版 _watchdog と同じ）。勝者は party_ranking へ記録する。

use std::time::Duration;

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, CreateActionRow, CreateButton, CreateEmbed, CreateMessage, EditMessage,
};

use crate::features::{Context, Error};
use crate::logic::game::thirtyone::ThirtyOneGame;

use super::lobby::respond_ephemeral;
use super::party::{mention_list, names_of, record_wins, recruit, run_guarded};

pub const GAME_ID: &str = "thirtyone";
const RECRUIT_SECONDS: u64 = 30;
const TURN_SECONDS: u64 = 30;
const MAX_PLAYERS: usize = 8;

/// 盤面テキスト（Python 版 state_text 相当）。
pub fn state_text(game: &ThirtyOneGame, note: &str) -> String {
    let mut lines = vec![format!("現在のカウント: **{}**", game.total)];
    if !game.last_said.is_empty() {
        let said = game
            .last_said
            .iter()
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join("、");
        lines.push(format!("直前に言った数字: {said}"));
    }
    lines.push(format!("生存: {}", mention_list(&game.alive)));
    if !game.eliminated.is_empty() {
        lines.push(format!("脱落: {}", mention_list(&game.eliminated)));
    }
    if !note.is_empty() {
        lines.push(String::new());
        lines.push(note.to_string());
    }
    lines.join("\n")
}

fn turn_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new("thirtyone:1")
            .label("1つ進める")
            .style(ButtonStyle::Primary),
        CreateButton::new("thirtyone:2")
            .label("2つ進める")
            .style(ButtonStyle::Primary),
        CreateButton::new("thirtyone:3")
            .label("3つ進める")
            .style(ButtonStyle::Primary),
    ])]
}

/// 31ゲームを始めます（元: ThirtyOne.start_recruit）
#[poise::command(slash_command, rename = "thirtyone")]
pub async fn thirtyone(ctx: Context<'_>) -> Result<(), Error> {
    run_guarded(ctx, GAME_ID, run_session(ctx)).await
}

/// ハブからの開始（元: ThirtyOne.start_recruit）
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
        "🔢 31ゲーム 参加者募集",
        "順番に1〜3個ずつ数字を数え進め、31を言った人が脱落するゲームです（2〜8名）。",
        RECRUIT_SECONDS,
        2,
        MAX_PLAYERS,
    )
    .await?
    else {
        return Ok(());
    };
    let _names = names_of(&members);
    let ids: Vec<u64> = members.iter().map(|m| m.user_id).collect();
    let mut game = match ThirtyOneGame::new(&ids) {
        Ok(g) => g,
        Err(e) => {
            channel_id
                .send_message(http, CreateMessage::new().content(e))
                .await?;
            return Ok(());
        }
    };

    let mut panel = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(
                    CreateEmbed::new()
                        .title("🔢 31ゲーム")
                        .description(state_text(&game, "ゲーム開始！")),
                )
                .components(turn_components()),
        )
        .await?;

    while !game.finished {
        let current = game.current().expect("not finished");
        // 手番プレイヤーの有効な押下を1つ待つ。時間切れは自動 +1。
        let mut step: Option<u32> = None;
        {
            let mut stream = Box::pin(
                panel
                    .await_component_interactions(&shard)
                    .timeout(Duration::from_secs(TURN_SECONDS))
                    .stream(),
            );
            while let Some(interaction) = stream.next().await {
                let s = match interaction.data.custom_id.as_str() {
                    "thirtyone:1" => 1,
                    "thirtyone:2" => 2,
                    "thirtyone:3" => 3,
                    _ => continue,
                };
                if interaction.user.id.get() != current {
                    respond_ephemeral(http, &interaction, "現在の手番のプレイヤーだけが押せます。")
                        .await?;
                    continue;
                }
                super::board::defer_update(http, &interaction).await?;
                step = Some(s);
                break;
            }
        }
        let auto = step.is_none();
        let step = step.unwrap_or(1);
        let actor = game.current().expect("not finished");
        let result = match game.apply(step) {
            Ok(r) => r,
            Err(_) => continue,
        };
        let said = result
            .said
            .iter()
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join("、");
        let mut note = format!("<@{actor}> さんが「{said}」を言いました。");
        if auto {
            note = format!("（時間切れで自動）{note}");
        }
        if result.hit31 {
            note += &format!("\n💥 <@{actor}> さんが31を言って脱落…カウントは0に戻ります。");
        }
        if game.finished {
            panel
                .edit(
                    http,
                    EditMessage::new()
                        .embed(
                            CreateEmbed::new()
                                .title("🔢 31ゲーム")
                                .description(state_text(&game, &note)),
                        )
                        .components(vec![]),
                )
                .await?;
        } else {
            let next = game.current().expect("not finished");
            note += &format!("\n次は <@{next}> さんの番です。31を言ったら脱落です。");
            panel
                .edit(
                    http,
                    EditMessage::new()
                        .embed(
                            CreateEmbed::new()
                                .title("🔢 31ゲーム")
                                .description(state_text(&game, &note)),
                        )
                        .components(turn_components()),
                )
                .await?;
        }
    }

    if let Some(winner) = game.winner {
        record_wins(ctx.data(), guild_id, GAME_ID, &[winner]);
        channel_id
            .send_message(
                http,
                CreateMessage::new().embed(
                    CreateEmbed::new()
                        .title("🔢 31ゲーム 終了")
                        .description(format!(
                            "🏆 勝者は <@{winner}> さんです！\n脱落順: {}",
                            mention_list(&game.eliminated)
                        )),
                ),
            )
            .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_text_includes_count_and_players() {
        let mut game = ThirtyOneGame::new(&[10, 20, 30]).unwrap();
        let text = state_text(&game, "");
        assert!(text.contains("現在のカウント: **0**"));
        assert!(text.contains("生存: <@10> <@20> <@30>"));
        game.apply(3).unwrap();
        let text = state_text(&game, "メモ");
        assert!(text.contains("現在のカウント: **3**"));
        assert!(text.contains("直前に言った数字: 1、2、3"));
        assert!(text.ends_with("メモ"));
    }
}
