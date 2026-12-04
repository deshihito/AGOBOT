//! ラブレターの Discord 配線。
//! 元: core/game/loveletter/cog.py
//!
//! Python 版は /game ハブから `start_recruit` が呼ばれ、共通ロビー（30秒）
//! で集まった参加者で始める。ここでは `/loveletter` スラッシュコマンド
//! から同じ進行を行う。手番の人は手札のボタンでカードを出し、対象や
//! 推測は本人限定のボタン列で選ぶ。密偵のぞき見・騎士の対決結果などの
//! 秘匿情報は Python 版と同じく各プレイヤーの「通知」に溜め、本人が
//! 手札確認や対象選択などの ephemeral を開いたときに届ける。手番60秒で
//! 自動プレイ（Python 版の watchdog と同じくランダムな合法手）。
//! 勝者は party_ranking へ記録する。

use std::collections::HashMap;
use std::time::Duration;

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use rand::seq::SliceRandom;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, ComponentInteractionCollector, CreateActionRow, CreateButton, CreateEmbed,
    CreateInteractionResponse, CreateInteractionResponseFollowup, CreateInteractionResponseMessage,
    CreateMessage, EditMessage,
};

use crate::features::{Context, Error};
use crate::logic::game::loveletter::{card_name, LoveLetterGame, CARD_INFO};

use super::lobby::respond_ephemeral;
use super::party::{record_wins, recruit, run_guarded};

pub const GAME_ID: &str = "loveletter";
const RECRUIT_SECONDS: u64 = 30;
const TURN_SECONDS: u64 = 60;
const MIN_PLAYERS: usize = 2;
const MAX_PLAYERS: usize = 4;

/// 手札の表示名（"1 門番" 形式）。
pub fn card_label(rank: u8) -> String {
    format!("{rank} {}", card_name(rank))
}

/// カード一覧の説明文（Python 版 cards_text 相当）。
pub fn cards_text() -> String {
    CARD_INFO
        .iter()
        .map(|(rank, name, count, desc)| format!("**{rank} {name}**（{count}枚）: {desc}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// 現在の公開状態（手番・生存・トークン・捨て札）。
pub fn state_text(game: &LoveLetterGame, names: &HashMap<u64, String>) -> String {
    let mut lines = Vec::new();
    for uid in &game.players {
        let name = names.get(uid).cloned().unwrap_or_default();
        let status = if !game.alive.contains(uid) {
            "脱落"
        } else if game.protected.contains(uid) {
            "生存（修道女で保護中）"
        } else {
            "生存"
        };
        lines.push(format!(
            "・{name}: {status} / トークン {}",
            game.tokens.get(uid).copied().unwrap_or(0)
        ));
    }
    let all_discards: Vec<u8> = game
        .players
        .iter()
        .flat_map(|uid| game.discards.get(uid).cloned().unwrap_or_default())
        .collect();
    lines.push(format!(
        "捨て札: {}",
        if all_discards.is_empty() {
            "なし".to_string()
        } else {
            all_discards
                .iter()
                .map(|r| card_label(*r))
                .collect::<Vec<_>>()
                .join(" / ")
        }
    ));
    lines.join("\n")
}

/// ラブレターを始めます（元: LoveLetter.start_recruit）
#[poise::command(slash_command, rename = "loveletter")]
pub async fn loveletter(ctx: Context<'_>) -> Result<(), Error> {
    run_guarded(ctx, GAME_ID, run_session(ctx)).await
}

/// ハブからの開始（元: LoveLetter.start_recruit）
pub async fn start_from_hub(ctx: Context<'_>) -> Result<(), Error> {
    run_guarded(ctx, GAME_ID, run_session(ctx)).await
}

fn hand_components(game: &LoveLetterGame, uid: u64) -> Vec<CreateActionRow> {
    let legal = game.legal_cards();
    let buttons: Vec<CreateButton> = game
        .current_cards(Some(uid))
        .iter()
        .map(|rank| {
            CreateButton::new(format!("loveletter:play:{rank}"))
                .label(format!("{} を出す", card_label(*rank)))
                .style(ButtonStyle::Primary)
                .disabled(!legal.contains(rank))
        })
        .collect();
    vec![CreateActionRow::Buttons(buttons)]
}

/// 溜まった通知を取り出して本文に付ける（Python 版 inbox 相当）。
fn drain_inbox(inbox: &mut HashMap<u64, Vec<String>>, uid: u64) -> String {
    match inbox.remove(&uid) {
        Some(notes) if !notes.is_empty() => {
            format!("\n\n📩 通知:\n{}", notes.join("\n"))
        }
        _ => String::new(),
    }
}

/// ボタン付き ephemeral をフォローアップで出し、押されたボタンの末尾数値を返す。
async fn pick_via_followup(
    http: &serenity::Context,
    shard: &serenity::ShardMessenger,
    interaction: &serenity::ComponentInteraction,
    content: &str,
    buttons: Vec<CreateButton>,
    prefix: &str,
    user_id: u64,
) -> Option<u64> {
    interaction
        .create_followup(
            http,
            CreateInteractionResponseFollowup::new()
                .content(content)
                .components(vec![CreateActionRow::Buttons(buttons)])
                .ephemeral(true),
        )
        .await
        .ok()?;
    await_pick(http, shard, prefix, user_id).await
}

async fn await_pick(
    http: &serenity::Context,
    shard: &serenity::ShardMessenger,
    prefix: &str,
    user_id: u64,
) -> Option<u64> {
    let prefix_owned = prefix.to_string();
    let pick = ComponentInteractionCollector::new(shard)
        .filter(move |i| i.data.custom_id.starts_with(&prefix_owned) && i.user.id.get() == user_id)
        .timeout(Duration::from_secs(30))
        .await?;
    super::board::defer_update(http, &pick).await.ok()?;
    pick.data
        .custom_id
        .rsplit(':')
        .next()
        .and_then(|s| s.parse::<u64>().ok())
}

/// 自動プレイ用の合法手（Python 版 _auto_move 相当）。
fn auto_move(game: &LoveLetterGame, rng: &mut rand::rngs::StdRng) -> (u8, Option<u64>, Option<u8>) {
    let legal = game.legal_cards();
    let rank = *legal.choose(rng).expect("legal cards exist");
    let targets = game.valid_targets(rank);
    let target = if targets.is_empty() {
        None
    } else {
        Some(*targets.choose(rng).expect("targets exist"))
    };
    let guess = if rank == 1 && target.is_some() {
        let pool: Vec<u8> = (2..=8).collect();
        Some(*pool.choose(rng).expect("guess pool"))
    } else {
        None
    };
    (rank, target, guess)
}

async fn run_session(ctx: Context<'_>) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let guild_id = ctx.guild_id().map(|g| g.get()).unwrap_or(0);
    let Some(members) = recruit(
        ctx,
        "💌 ラブレター 参加者募集",
        &format!(
            "カードの効果で相手を脱落させる推理ゲームです（2〜4名）。\n\n{}",
            cards_text()
        ),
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
    let mut game = match LoveLetterGame::new_default(&ids) {
        Ok(g) => g,
        Err(e) => {
            channel_id
                .send_message(http, CreateMessage::new().content(e))
                .await?;
            return Ok(());
        }
    };
    // ThreadRng は Send でないため StdRng を使う。
    let mut rng =
        rand::rngs::StdRng::from_rng(&mut rand::thread_rng()).expect("StdRng seed from thread_rng");
    let mut inbox: HashMap<u64, Vec<String>> = HashMap::new();
    let mut log_lines: Vec<String> = vec!["ゲーム開始！".to_string()];

    let mut panel = channel_id
        .send_message(
            http,
            CreateMessage::new().embed(
                CreateEmbed::new()
                    .title("💌 ラブレター")
                    .description("準備中…"),
            ),
        )
        .await?;

    'game: while game.game_winner.is_none() {
        if game.round_over {
            let winners: Vec<String> = game
                .round_winners
                .iter()
                .map(|w| format!("<@{w}>"))
                .collect();
            log_lines.push(format!("ラウンド終了。勝者は {} です。", winners.join(" ")));
            panel
                .edit(
                    http,
                    EditMessage::new()
                        .embed(
                            CreateEmbed::new()
                                .title("💌 ラブレター")
                                .description(format!(
                                    "{}\n\n{}",
                                    log_lines.join("\n"),
                                    state_text(&game, &names)
                                )),
                        )
                        .components(vec![]),
                )
                .await?;
            tokio::time::sleep(Duration::from_secs(3)).await;
            game.start_round(false);
            continue 'game;
        }
        let Some(current) = game.begin_turn() else {
            continue 'game;
        };
        panel
            .edit(
                http,
                EditMessage::new()
                    .embed(CreateEmbed::new().title("💌 ラブレター").description(format!(
                        "{}\n\n{}\n\n手番: <@{current}>（自分のカードのボタンを押すと出せます。手番でない人が押すと自分の手札と通知が見られます。{TURN_SECONDS}秒で自動プレイ）",
                        log_lines.join("\n"),
                        state_text(&game, &names)
                    )))
                    .components(hand_components(&game, current)),
            )
            .await?;

        // ---- 手番の操作 ----
        let mut played: Option<(u8, Option<u64>, Option<u8>)> = None;
        {
            let mut stream = Box::pin(
                panel
                    .await_component_interactions(&shard)
                    .timeout(Duration::from_secs(TURN_SECONDS))
                    .stream(),
            );
            while let Some(interaction) = stream.next().await {
                let cid = interaction.data.custom_id.clone();
                let Some(rank_str) = cid.strip_prefix("loveletter:play:") else {
                    continue;
                };
                let Ok(rank) = rank_str.parse::<u8>() else {
                    continue;
                };
                let uid = interaction.user.id.get();
                if uid != current {
                    // 手番でない人には自分の手札と溜まった通知だけ見せる。
                    let cards = game.current_cards(Some(uid));
                    if cards.is_empty() {
                        respond_ephemeral(http, &interaction, "今はあなたの手番ではありません。")
                            .await?;
                    } else {
                        let notes = drain_inbox(&mut inbox, uid);
                        respond_ephemeral(
                            http,
                            &interaction,
                            &format!(
                                "あなたの手札: {}{}",
                                cards
                                    .iter()
                                    .map(|r| card_label(*r))
                                    .collect::<Vec<_>>()
                                    .join(" / "),
                                notes
                            ),
                        )
                        .await?;
                    }
                    continue;
                }
                if !game.legal_cards().contains(&rank) {
                    respond_ephemeral(http, &interaction, "そのカードは今出せません。").await?;
                    continue;
                }
                let targets = game.valid_targets(rank);
                // 道化(5)は自分しか対象にできない場合は自動で自分を対象にする。
                let self_only = rank == 5 && targets.len() == 1 && targets[0] == current;
                let notes = drain_inbox(&mut inbox, uid);
                let mut target: Option<u64> = None;
                // 推測（門番）は対象選択のあとに続けて聞くため、対象選択に
                // 使ったインタラクションを保持する。
                let mut last_interaction: Option<serenity::ComponentInteraction> = None;
                if self_only {
                    super::board::defer_update(http, &interaction).await?;
                    target = Some(targets[0]);
                } else if matches!(rank, 1 | 2 | 3 | 5 | 6) && !targets.is_empty() {
                    let buttons: Vec<CreateButton> = targets
                        .iter()
                        .map(|t| {
                            CreateButton::new(format!("loveletter:target:{t}"))
                                .label(format!(
                                    "{} を対象に",
                                    names.get(t).cloned().unwrap_or_default()
                                ))
                                .style(ButtonStyle::Primary)
                        })
                        .collect();
                    // 対象選択は pick のためにインタラクションを複製できない
                    // ので、応答→収集を自前で行い pick 側を保持する。
                    let content = format!("{} の対象を選んでください。{}", card_label(rank), notes);
                    interaction
                        .create_response(
                            http,
                            CreateInteractionResponse::Message(
                                CreateInteractionResponseMessage::new()
                                    .content(content)
                                    .components(vec![CreateActionRow::Buttons(buttons)])
                                    .ephemeral(true),
                            ),
                        )
                        .await?;
                    let prefix = "loveletter:target:".to_string();
                    let pick = ComponentInteractionCollector::new(&shard)
                        .filter(move |i| {
                            i.data.custom_id.starts_with(&prefix) && i.user.id.get() == uid
                        })
                        .timeout(Duration::from_secs(30))
                        .await;
                    let Some(pick) = pick else {
                        continue;
                    };
                    super::board::defer_update(http, &pick).await?;
                    target = pick
                        .data
                        .custom_id
                        .rsplit(':')
                        .next()
                        .and_then(|s| s.parse::<u64>().ok());
                    last_interaction = Some(pick);
                    if target.is_none() {
                        continue;
                    }
                } else {
                    super::board::defer_update(http, &interaction).await?;
                }
                // 門番の推測（対象がいる場合のみ）。
                let mut guess: Option<u8> = None;
                if rank == 1 {
                    if target.is_none() {
                        // 対象がいない＝効果なし。そのまま出す。
                        played = Some((rank, None, None));
                        break;
                    }
                    let buttons: Vec<CreateButton> = (2..=8u8)
                        .map(|g| {
                            CreateButton::new(format!("loveletter:guess:{g}"))
                                .label(card_label(g))
                                .style(ButtonStyle::Secondary)
                        })
                        .collect();
                    let picked = match &last_interaction {
                        Some(prev) => {
                            pick_via_followup(
                                http,
                                &shard,
                                prev,
                                "門番の推測: 対象の手札だと思うカードを選んでください。",
                                buttons,
                                "loveletter:guess:",
                                uid,
                            )
                            .await
                        }
                        None => None,
                    };
                    let Some(g) = picked else {
                        continue;
                    };
                    guess = Some(g as u8);
                }
                played = Some((rank, target, guess));
                break;
            }
        }
        let (rank, target, guess) = match played {
            Some(p) => p,
            None => {
                log_lines.push(format!("<@{current}> は時間切れで自動プレイしました。"));
                auto_move(&game, &mut rng)
            }
        };
        match game.play(rank, target, guess) {
            Ok(event) => {
                let mut line = format!(
                    "<@{}> が **{}** を出しました。",
                    event.actor,
                    card_label(event.rank)
                );
                if let Some(t) = event.target {
                    line.push_str(&format!(" 対象: <@{t}>。"));
                }
                if let Some(g) = event.guessed {
                    line.push_str(&format!(" 推測: {}。", card_label(g)));
                }
                if let Some(dropped) = event.dropped {
                    line.push_str(&format!(" 捨てたカード: {}。", card_label(dropped)));
                }
                if event.note == "no_target" {
                    line.push_str("（対象がいなかったため効果なし）");
                }
                // のぞき見・対決の詳細は関係者の「通知」へ（公開しない）。
                for (uid, seen) in &event.peek {
                    let other = if *uid == event.actor {
                        event.target.unwrap_or(event.actor)
                    } else {
                        event.actor
                    };
                    let note = if event.rank == 3 {
                        format!(
                            "騎士: {} の手札は **{}** でした。",
                            names.get(&other).cloned().unwrap_or_default(),
                            card_label(*seen)
                        )
                    } else {
                        format!(
                            "密偵: {} の手札は **{}** でした。",
                            names
                                .get(&event.target.unwrap_or_default())
                                .cloned()
                                .unwrap_or_default(),
                            card_label(*seen)
                        )
                    };
                    inbox.entry(*uid).or_default().push(note);
                }
                if !event.peek.is_empty() {
                    line.push_str("（結果は関係者の「通知」に届いています）");
                }
                for out in &event.eliminated {
                    line.push_str(&format!(" <@{out}> が脱落しました！"));
                }
                log_lines.push(line);
            }
            Err(e) => {
                log_lines.push(format!("プレイに失敗しました: {e}"));
            }
        }
        if log_lines.len() > 12 {
            let keep = log_lines.split_off(log_lines.len() - 12);
            log_lines = keep;
        }
    }

    let winner = game.game_winner.expect("game finished");
    record_wins(ctx.data(), guild_id, GAME_ID, &[winner]);
    panel
        .edit(
            http,
            EditMessage::new()
                .embed(
                    CreateEmbed::new()
                        .title("💌 ラブレター 終了")
                        .description(format!(
                            "{}\n\n{}\n\n🏆 勝者: <@{winner}>",
                            log_lines.join("\n"),
                            state_text(&game, &names)
                        )),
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
    fn card_label_and_cards_text() {
        assert_eq!(card_label(1), "1 門番");
        assert_eq!(card_label(8), "8 アゴ姫");
        let text = cards_text();
        assert!(text.contains("**5 道化**（2枚）"));
        assert_eq!(text.lines().count(), 8);
    }

    #[test]
    fn state_text_lists_players() {
        let mut names = HashMap::new();
        names.insert(1u64, "A".to_string());
        names.insert(2u64, "B".to_string());
        let game = LoveLetterGame::new_default(&[1, 2]).unwrap();
        let text = state_text(&game, &names);
        assert!(text.contains("・A: 生存 / トークン 0"));
        assert!(text.contains("捨て札: なし"));
    }

    #[test]
    fn inbox_drains_once() {
        let mut inbox: HashMap<u64, Vec<String>> = HashMap::new();
        inbox.entry(1).or_default().push("通知1".to_string());
        let text = drain_inbox(&mut inbox, 1);
        assert!(text.contains("通知1"));
        assert_eq!(drain_inbox(&mut inbox, 1), "");
    }
}
