//! お題しりとりの Discord 配線。
//! 元: core/game/shiritori/cog.py
//!
//! Python 版は /game ハブから `start_recruit` が呼ばれ、共通ロビー相当
//! （60秒・3〜8人）で集まった参加者で始める。ここでは `/shiritori`
//! スラッシュコマンドから共通ロビーで同じ進行を行う。
//! 回答は手番の人のチャット発言で受け付ける（main.rs の Message
//! イベントから handle_message が呼ばれ、Data の共有ゲーム状態へ
//! logic の try_answer を適用する）。言い直し理由はチャンネルへ通知する。
//! 答えた言葉はお題投票（答えた人以外が OK/NG、10秒、NG>OK で脱落）。
//! 勝者（最後の1人。複数残りもあり得る）は party_ranking へ記録する。
//!
//! TODO(未移植への依存):
//! - 再起動復旧（restore_after_restart）は未配線。チェックポイントの
//!   保存と終了時の掃除は Python 版と同じ形式
//!   （data/game_restore.json の "shiritori" セクション）で行う。
//! - 進行表示（notice）は Python 版と同じく最新1通だけ残す。
//! - パネルは Components V2 の代替として Embed＋ボタンで送る。

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use rand::seq::SliceRandom;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, CreateActionRow, CreateButton, CreateEmbed, CreateMessage, EditMessage, Message,
};

use crate::features::{Context, Data, Error};
use crate::logic::game::shiritori::{
    check_answer, last_kana, normalize, topic_verdict, AnswerAttempt, CheckResult, Phase,
    ShiritoriGame, TOPICS, TURN_SECONDS, VOTE_SECONDS,
};
use crate::logic::support::common::Json;
use crate::logic::support::emojis::CROCK;

use super::board::{clear_session, member_ref_json, save_session};
use super::lobby::respond_ephemeral;
use super::party::{record_wins, recruit};

pub const GAME_ID: &str = "shiritori";
const RECRUIT_SECONDS: u64 = 60;
const MIN_PLAYERS: usize = 3;
const MAX_PLAYERS: usize = 8;
const POLL_MS: u64 = 250;

/// 復旧スナップショットの state（Python 版 _save_snapshot の形式）。
pub fn state_json(game: &ShiritoriGame, host_id: u64, names: &HashMap<u64, String>) -> Json {
    let players: Vec<Json> = game
        .players
        .iter()
        .map(|uid| {
            Json::Arr(vec![
                Json::Int(*uid as i64),
                member_ref_json(*uid, names.get(uid).map(String::as_str).unwrap_or("")),
            ])
        })
        .collect();
    let mut used: Vec<String> = game.used.iter().cloned().collect();
    used.sort();
    Json::Obj(vec![
        ("host_id".to_string(), Json::Int(host_id as i64)),
        ("players".to_string(), Json::Arr(players)),
        (
            "out".to_string(),
            Json::Arr(game.out.iter().map(|uid| Json::Int(*uid as i64)).collect()),
        ),
        (
            "topic".to_string(),
            game.topic.clone().map(Json::Str).unwrap_or(Json::Null),
        ),
        (
            "last_word".to_string(),
            game.last_word.clone().map(Json::Str).unwrap_or(Json::Null),
        ),
        (
            "used".to_string(),
            Json::Arr(used.into_iter().map(Json::Str).collect()),
        ),
        (
            "history".to_string(),
            Json::Arr(
                game.history
                    .iter()
                    .map(|(uid, word)| {
                        Json::Arr(vec![Json::Int(*uid as i64), Json::Str(word.clone())])
                    })
                    .collect(),
            ),
        ),
        ("turn_index".to_string(), Json::Int(game.turn_index as i64)),
    ])
}

/// お題しりとりを始めます（元: OdaiShiritori.start_recruit）
#[poise::command(slash_command, rename = "shiritori")]
pub async fn shiritori(ctx: Context<'_>) -> Result<(), Error> {
    let channel_id = ctx.channel_id().get();
    if !super::party::try_begin(ctx.data(), channel_id, GAME_ID) {
        ctx.send(
            poise::CreateReply::default()
                .content("このチャンネルでは既にお題しりとりが進行中です。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let result = run_session(ctx).await;
    super::party::finish(ctx.data(), channel_id, GAME_ID);
    ctx.data()
        .shiritori_games
        .lock()
        .unwrap()
        .remove(&channel_id);
    clear_session(&ctx.data().restore_ctx(), GAME_ID, channel_id);
    result
}

async fn run_session(ctx: Context<'_>) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let channel_id = ctx.channel_id();
    let guild_id = ctx.guild_id().map(|g| g.get()).unwrap_or(0);
    let host_id = ctx.author().id.get();
    let Some(members) = recruit(
        ctx,
        "お題しりとり 参加者募集",
        "お題に合う言葉でしりとりをつなぐゲームです（3〜8名）。",
        RECRUIT_SECONDS,
        MIN_PLAYERS,
        MAX_PLAYERS,
    )
    .await?
    else {
        return Ok(());
    };
    let names: HashMap<u64, String> = members
        .iter()
        .map(|m| (m.user_id, m.name.clone()))
        .collect();
    let ids: Vec<u64> = members.iter().map(|m| m.user_id).collect();
    let mut rng = rand::rngs::StdRng::from_entropy();
    let (topic, first) = {
        let (name, candidates) = TOPICS.choose(&mut rng).cloned().unwrap_or(TOPICS[0]);
        let first = candidates
            .choose(&mut rng)
            .cloned()
            .unwrap_or(candidates[0]);
        (name.to_string(), first.to_string())
    };
    let game = Arc::new(Mutex::new({
        let mut g = ShiritoriGame::new(ids.clone());
        g.topic = Some(topic.clone());
        g.last_word = Some(first.clone());
        g.used.insert(normalize(&first));
        g.phase = Phase::Playing;
        g
    }));
    ctx.data()
        .shiritori_games
        .lock()
        .unwrap()
        .insert(channel_id.get(), game.clone());

    let order = ids
        .iter()
        .map(|uid| names.get(uid).cloned().unwrap_or_default())
        .collect::<Vec<_>>()
        .join(" → ");
    channel_id
        .send_message(
            http,
            CreateMessage::new().embed(
                CreateEmbed::new().title("お題しりとり スタート！").description(format!(
                    "お題: **{topic}**\n順番: {order}\n\n最初の言葉は「**{first}**」。次の人は「**{}**」から！\n自分の番になったら{TURN_SECONDS}秒以内に、ひらがなかカタカナでチャンネルに書いてください。\n「ん」で終わる・同じ言葉・時間切れ・お題に合わない（投票）で脱落。最後の1人が勝ち！",
                    last_kana(&first)
                )),
            ),
        )
        .await?;

    let mut notice: Option<Message> = None;
    loop {
        // 手番開始
        let (uid, last_word) = {
            let mut g = game.lock().unwrap();
            save_session(
                &ctx.data().restore_ctx(),
                GAME_ID,
                channel_id.get(),
                guild_id,
                state_json(&g, host_id, &names),
            );
            let Some(uid) = g.next_player() else {
                break;
            };
            if g.alive().len() <= 1 {
                break;
            }
            g.current = Some(uid);
            g.answer = None;
            (uid, g.last_word.clone().unwrap_or_default())
        };
        notice = send_notice(
            ctx,
            notice.take(),
            &format!(
                "▶ <@{uid}> さんの番です。「**{}**」から（{TURN_SECONDS}秒）",
                last_kana(&last_word)
            ),
        )
        .await?;
        // 回答待ち（ポーリング）
        let polls = TURN_SECONDS * 1000 / POLL_MS;
        let mut answer: Option<String> = None;
        for _ in 0..polls {
            {
                let g = game.lock().unwrap();
                if g.answer.is_some() {
                    answer = g.answer.clone();
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(POLL_MS)).await;
        }
        let answer = {
            let mut g = game.lock().unwrap();
            g.current = None;
            g.answer.take().or(answer)
        };
        let Some(word) = answer else {
            let remaining = {
                let mut g = game.lock().unwrap();
                g.eliminate(uid);
                g.alive().len()
            };
            notice = send_notice(
                ctx,
                notice.take(),
                &format!("{CROCK} <@{uid}> さんは時間切れで脱落です。（残り {remaining}人）"),
            )
            .await?;
            if remaining <= 1 {
                break;
            }
            continue;
        };
        // 脱落判定（「ん」終わり・重複）
        let (result, reason, used_snapshot, prev_word) = {
            let g = game.lock().unwrap();
            let prev = g.last_word.clone();
            let (r, reason) = check_answer(prev.as_deref(), &word, &g.used);
            (r, reason, g.used.clone(), prev)
        };
        let _ = (used_snapshot, prev_word);
        if result == CheckResult::Out {
            let remaining = {
                let mut g = game.lock().unwrap();
                g.eliminate(uid);
                g.alive().len()
            };
            notice = send_notice(
                ctx,
                notice.take(),
                &format!(
                    "💥 <@{uid}> さんの「{word}」は{reason}。脱落です。（残り {remaining}人）"
                ),
            )
            .await?;
            if remaining <= 1 {
                break;
            }
            continue;
        }
        // お題投票
        if !topic_vote(ctx, &game, uid, &word).await? {
            let remaining = {
                let mut g = game.lock().unwrap();
                g.eliminate(uid);
                g.alive().len()
            };
            notice = send_notice(
                ctx,
                notice.take(),
                &format!(
                    "🙅 「{word}」はお題「{topic}」に合わないと判定されました。<@{uid}> さんは脱落です。（残り {remaining}人）"
                ),
            )
            .await?;
            if remaining <= 1 {
                break;
            }
            continue;
        }
        game.lock().unwrap().accept(uid, &word);
    }

    // 終了
    let (winners, chain, topic_final) = {
        let mut g = game.lock().unwrap();
        g.phase = Phase::Done;
        let winners = g.alive();
        let chain = if g.history.is_empty() {
            "（なし）".to_string()
        } else {
            g.history
                .iter()
                .map(|(_, w)| w.clone())
                .collect::<Vec<_>>()
                .join(" → ")
        };
        (winners, chain, g.topic.clone().unwrap_or_default())
    };
    record_wins(ctx.data(), guild_id, GAME_ID, &winners);
    if let Some(old) = notice.take() {
        let _ = old.delete(http).await;
    }
    let win_text = if winners.is_empty() {
        "なし".to_string()
    } else {
        winners
            .iter()
            .map(|uid| {
                names
                    .get(uid)
                    .cloned()
                    .unwrap_or_else(|| format!("<@{uid}>"))
            })
            .collect::<Vec<_>>()
            .join("、")
    };
    let chain: String = chain.chars().take(3900).collect();
    channel_id
        .send_message(
            http,
            CreateMessage::new().embed(CreateEmbed::new().title("お題しりとり 終了").description(
                format!("🏆 勝者: {win_text}\n\n## つながった言葉（お題: {topic_final}）\n{chain}"),
            )),
        )
        .await?;
    Ok(())
}

/// 進行表示を最新1通だけ残す（元: _notice）。
async fn send_notice(
    ctx: Context<'_>,
    old: Option<Message>,
    body: &str,
) -> Result<Option<Message>, Error> {
    let http = ctx.serenity_context();
    if let Some(old) = old {
        let _ = old.delete(http).await;
    }
    let msg = ctx
        .channel_id()
        .send_message(
            http,
            CreateMessage::new().embed(CreateEmbed::new().description(body.to_string())),
        )
        .await?;
    Ok(Some(msg))
}

/// お題投票（元: topic_vote）。OK 扱いなら true。
async fn topic_vote(
    ctx: Context<'_>,
    game: &Arc<Mutex<ShiritoriGame>>,
    answerer: u64,
    word: &str,
) -> Result<bool, Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let (topic, voters) = {
        let g = game.lock().unwrap();
        (
            g.topic.clone().unwrap_or_default(),
            g.alive()
                .iter()
                .cloned()
                .filter(|uid| *uid != answerer)
                .collect::<Vec<u64>>(),
        )
    };
    let voter_set: HashSet<u64> = voters.iter().cloned().collect();
    let mut panel = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(CreateEmbed::new().description(format!(
                    "「**{word}**」はお題「{topic}」に合っていますか？\n答えた人以外が{VOTE_SECONDS}秒以内に投票（NG が OK より多いと脱落。同数・無投票はセーフ）"
                )))
                .components(vec![CreateActionRow::Buttons(vec![
                    CreateButton::new("shiritori:ok")
                        .label("OK")
                        .style(ButtonStyle::Success),
                    CreateButton::new("shiritori:ng")
                        .label("NG")
                        .style(ButtonStyle::Danger),
                ])]),
        )
        .await?;
    let mut votes: HashMap<u64, bool> = HashMap::new();
    {
        let mut stream = Box::pin(
            panel
                .await_component_interactions(&shard)
                .timeout(Duration::from_secs(VOTE_SECONDS))
                .stream(),
        );
        while let Some(interaction) = stream.next().await {
            let uid = interaction.user.id.get();
            if !voter_set.contains(&uid) {
                respond_ephemeral(
                    http,
                    &interaction,
                    "投票できるのは答えた人以外の参加者です。",
                )
                .await?;
                continue;
            }
            votes.insert(uid, interaction.data.custom_id == "shiritori:ok");
            respond_ephemeral(http, &interaction, "投票しました（変更もできます）。").await?;
            if votes.len() >= voters.len() {
                break;
            }
        }
    }
    panel
        .edit(http, EditMessage::new().components(vec![]))
        .await?;
    let ok = votes.values().filter(|v| **v).count() as u64;
    let ng = votes.values().filter(|v| !**v).count() as u64;
    Ok(topic_verdict(ok, ng))
}

/// チャット回答の受付（元: ShiritoriCog.handle_message）。
/// main.rs の Message イベントから呼ばれる。言い直し理由は
/// チャンネルへ短い通知として出す。
pub async fn handle_message(
    ctx: &serenity::Context,
    msg: &serenity::Message,
    data: &Data,
) -> Result<(), Error> {
    let game = {
        let games = data.shiritori_games.lock().unwrap();
        games.get(&msg.channel_id.get()).cloned()
    };
    let Some(game) = game else {
        return Ok(());
    };
    let attempt = {
        let mut g = game.lock().unwrap();
        g.try_answer(msg.author.id.get(), &msg.content)
    };
    if let AnswerAttempt::Retry(reason) = attempt {
        msg.channel_id
            .send_message(
                ctx,
                CreateMessage::new().content(format!("<@{}> {reason}", msg.author.id.get())),
            )
            .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_json_shape() {
        let mut g = ShiritoriGame::new(vec![1, 2, 3]);
        g.topic = Some("食べ物".to_string());
        g.last_word = Some("りんご".to_string());
        g.used.insert(normalize("りんご"));
        g.phase = Phase::Playing;
        let names = HashMap::from([(1, "a".to_string())]);
        let value = state_json(&g, 1, &names);
        let Json::Obj(pairs) = value else {
            panic!("object expected");
        };
        assert_eq!(pairs[0].0, "host_id");
        assert_eq!(
            pairs[3],
            ("topic".to_string(), Json::Str("食べ物".to_string()))
        );
    }
}
