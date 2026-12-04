//! ライアーダイスの Discord 配線。
//! 元: core/game/liardice/cog.py
//!
//! Python 版は /game ハブから `start_recruit(interaction)` が呼ばれ、
//! 募集ロビー（60秒）→ 宣言とチャレンジを繰り返す。ここでは
//! `/liardice` スラッシュコマンドから同じ進行を行う。
//! 自分のダイスは「自分のダイスを見る」ボタンで本人だけに表示する。
//!
//! TODO(未移植への依存):
//! - パネルは Components V2 の代替として Embed＋ボタンで送る。
//! - 手番の制限時間は Python 版に無いため、180秒で自動チャレンジ
//!   （宣言が無い場合は終了）とする配線側の差分がある。

use std::time::Duration;

use poise::futures_util::{Stream, StreamExt};
use poise::serenity_prelude as serenity;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed, CreateInputText,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateMessage, CreateModal,
    EditMessage, InputTextStyle, Message,
};

use crate::features::{Context, Error};
use crate::logic::game::liardice::{
    dice_text, status_text, LiarDiceGame, GAME_ID, MAX_PLAYERS, MIN_PLAYERS, RECRUIT_SECONDS,
};
use crate::logic::support::messages::recruit_join_prompt;

use super::lobby::{prompt_modal, respond_ephemeral, run_lobby, LobbyMember};
use super::{current_month_key, mentions};

/// 手番の制限時間（配線側の差分。Python 版には無い）。
const TURN_SECONDS: u64 = 180;

pub fn lobby_note(host_id: u64, members: &[LobbyMember]) -> String {
    let ids: Vec<u64> = members.iter().map(|m| m.user_id).collect();
    format!(
        "<@{host_id}> さんが募集中です。\n場全体の出目を読み合うブラフゲームです（{MIN_PLAYERS}〜{MAX_PLAYERS}名）。\n{}（ひとりでは遊べません）。\n参加者（{}名）: {}",
        recruit_join_prompt(RECRUIT_SECONDS as i64),
        members.len(),
        mentions(&ids)
    )
}

fn panel_embed(game: &LiarDiceGame<rand::rngs::StdRng>, note: &str) -> CreateEmbed {
    let mut body = status_text(game);
    if !game.finished() {
        body += &format!("\n\n<@{}> さんの番です。", game.current());
    }
    if !note.is_empty() {
        body += &format!("\n{note}");
    }
    CreateEmbed::new().title("ライアーダイス").description(body)
}

fn panel_components(game: &LiarDiceGame<rand::rngs::StdRng>) -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new("liardice:view")
            .label("自分のダイスを見る")
            .style(ButtonStyle::Secondary),
        CreateButton::new("liardice:bid")
            .label("宣言する")
            .style(ButtonStyle::Primary)
            .disabled(game.finished()),
        CreateButton::new("liardice:challenge")
            .label("嘘だ！")
            .style(ButtonStyle::Danger)
            .disabled(game.finished() || game.bid.is_none()),
    ])]
}

/// ライアーダイスの募集と対戦を進行します（元: LiarDice.start_recruit）
#[poise::command(slash_command, rename = "liardice")]
pub async fn liardice(ctx: Context<'_>) -> Result<(), Error> {
    start_from_hub(ctx).await
}

/// ハブからの開始（スラッシュコマンドと同じ進行）。
pub async fn start_from_hub(ctx: Context<'_>) -> Result<(), Error> {
    let channel_id = ctx.channel_id().get();
    let already_active = {
        let mut active = ctx.data().liardice_active_channels.lock().unwrap();
        !active.insert(channel_id)
    };
    if already_active {
        ctx.send(
            poise::CreateReply::default()
                .content("このチャンネルでは既にライアーダイスが進行中です。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let result = run_recruit(ctx).await;
    ctx.data()
        .liardice_active_channels
        .lock()
        .unwrap()
        .remove(&channel_id);
    result
}

async fn run_recruit(ctx: Context<'_>) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let guild_id = ctx.guild_id().map(|g| g.get()).unwrap_or(0);
    let host = LobbyMember {
        user_id: ctx.author().id.get(),
        name: ctx.author().name.clone(),
    };
    let host_id = host.user_id;
    let note = move |members: &[LobbyMember]| lobby_note(host_id, members);
    let no_hook = |_: u64| None;
    let (outcome, mut lobby_msg) = run_lobby(
        http,
        &shard,
        channel_id,
        host,
        "ライアーダイス 参加者募集",
        &note,
        RECRUIT_SECONDS,
        MAX_PLAYERS,
        &no_hook,
    )
    .await?;
    if outcome.cancelled {
        return Ok(());
    }
    let players: Vec<u64> = outcome.members.iter().map(|m| m.user_id).collect();
    if players.len() < MIN_PLAYERS {
        lobby_msg
            .edit(
                http,
                EditMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .title("ライアーダイス 参加者募集")
                            .description(
                                "参加人数が足りなかったため（最低2人）、募集を終了しました。",
                            ),
                    )
                    .components(vec![]),
            )
            .await?;
        return Ok(());
    }
    run_game(ctx, guild_id, players, lobby_msg).await
}

async fn run_game(
    ctx: Context<'_>,
    guild_id: u64,
    players: Vec<u64>,
    lobby_msg: Message,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let ids: Vec<i64> = players.iter().map(|p| *p as i64).collect();
    let rng = rand::rngs::StdRng::from_entropy();
    let mut game = match LiarDiceGame::new(&ids, rng) {
        Ok(g) => g,
        Err(e) => {
            ctx.send(poise::CreateReply::default().content(e)).await?;
            return Ok(());
        }
    };
    let _ = lobby_msg.delete(http).await;
    let mut panel = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(panel_embed(&game, "ダイスを振りました。"))
                .components(panel_components(&game)),
        )
        .await?;
    let mut stream = Box::pin(panel.await_component_interactions(&shard).stream());
    let mut note = String::new();
    while !game.finished() {
        let turn = tokio::time::timeout(
            Duration::from_secs(TURN_SECONDS),
            take_turn(ctx, &mut game, &mut stream),
        )
        .await;
        match turn {
            Ok(TurnNote(text)) => note = text,
            Err(_) => {
                // 時間切れ: 宣言があれば自動でチャレンジ、無ければ終了。
                if game.bid.is_some() {
                    let current = game.current();
                    if let Some(result) = game.challenge(current) {
                        note = challenge_note(&result);
                    }
                } else {
                    note = "時間切れのため終了します。".to_string();
                    break;
                }
            }
        }
        panel
            .edit(
                http,
                EditMessage::new()
                    .embed(panel_embed(&game, &note))
                    .components(panel_components(&game)),
            )
            .await?;
    }
    if !note.is_empty() {
        panel
            .edit(
                http,
                EditMessage::new()
                    .embed(panel_embed(&game, &note))
                    .components(panel_components(&game)),
            )
            .await?;
    }
    finish(ctx, &game, guild_id, &mut panel).await
}

struct TurnNote(String);

/// 1手番ぶんの操作（宣言 or チャレンジが完了するまで）。
async fn take_turn(
    ctx: Context<'_>,
    game: &mut LiarDiceGame<rand::rngs::StdRng>,
    stream: &mut (impl Stream<Item = ComponentInteraction> + Unpin),
) -> TurnNote {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    loop {
        let Some(interaction) = stream.next().await else {
            return TurnNote(String::new());
        };
        let uid = interaction.user.id.get();
        match interaction.data.custom_id.as_str() {
            "liardice:view" => {
                let hand = game.hands.get(&(uid as i64)).cloned().unwrap_or_default();
                let text = if hand.is_empty() {
                    "あなたのダイスはありません（脱落済みか不参加です）。".to_string()
                } else {
                    format!("あなたのダイス: {}", dice_text(&hand))
                };
                let _ = respond_ephemeral(http, &interaction, &text).await;
            }
            "liardice:bid" => {
                if uid as i64 != game.current() {
                    let _ =
                        respond_ephemeral(http, &interaction, "あなたの番ではありません。").await;
                    continue;
                }
                let modal = CreateModal::new("liardice:bid_modal", "宣言する").components(vec![
                    CreateActionRow::InputText(
                        CreateInputText::new(InputTextStyle::Short, "個数", "count")
                            .placeholder("例: 3")
                            .required(true),
                    ),
                    CreateActionRow::InputText(
                        CreateInputText::new(InputTextStyle::Short, "目（1〜6）", "face")
                            .placeholder("例: 4")
                            .required(true),
                    ),
                ]);
                let Some(submit) = prompt_modal(
                    http,
                    &shard,
                    &interaction,
                    modal,
                    "liardice:bid_modal",
                    uid,
                    Duration::from_secs(120),
                )
                .await
                else {
                    continue;
                };
                let count = modal_value(&submit, "count").parse::<i64>().unwrap_or(0);
                let face = modal_value(&submit, "face").parse::<i64>().unwrap_or(0);
                let _ = submit
                    .create_response(
                        http,
                        CreateInteractionResponse::Message(
                            CreateInteractionResponseMessage::new()
                                .content("宣言を受け付けました。")
                                .ephemeral(true),
                        ),
                    )
                    .await;
                if game.place_bid(uid as i64, count, face) {
                    return TurnNote(format!(
                        "<@{uid}> が「{face}の目が{count}個」と宣言しました。"
                    ));
                }
                let _ = interaction
                    .create_followup(
                        http,
                        serenity::CreateInteractionResponseFollowup::new()
                            .content("その宣言はできません（前の宣言より大きくしてください）。")
                            .ephemeral(true),
                    )
                    .await;
            }
            "liardice:challenge" => {
                if uid as i64 != game.current() {
                    let _ =
                        respond_ephemeral(http, &interaction, "あなたの番ではありません。").await;
                    continue;
                }
                match game.challenge(uid as i64) {
                    Some(result) => {
                        let _ = respond_ephemeral(http, &interaction, "嘘だ！ 判定します。").await;
                        return TurnNote(challenge_note(&result));
                    }
                    None => {
                        let _ = respond_ephemeral(http, &interaction, "今はチャレンジできません。")
                            .await;
                    }
                }
            }
            _ => {}
        }
    }
}

/// モーダルの入力値を custom_id で取り出す。
fn modal_value(submit: &serenity::ModalInteraction, custom_id: &str) -> String {
    for row in &submit.data.components {
        for comp in &row.components {
            if let serenity::ActionRowComponent::InputText(input) = comp {
                if input.custom_id == custom_id {
                    return input.value.clone().unwrap_or_default();
                }
            }
        }
    }
    String::new()
}

/// チャレンジ結果の文面。
pub fn challenge_note(result: &crate::logic::game::liardice::ChallengeResult) -> String {
    let mut lines = vec![format!(
        "<@{}> のチャレンジ！ 宣言は「{}の目が{}個」、実際は{}個でした。",
        result.challenger, result.bid.1, result.bid.0, result.actual
    )];
    for (uid, dice) in &result.revealed {
        lines.push(format!("<@{uid}>: {}", dice_text(dice)));
    }
    lines.push(format!(
        "{} <@{}> がダイスを1つ失いました{}。",
        if result.bid_true {
            "宣言は本当でした。"
        } else {
            "宣言は嘘でした。"
        },
        result.loser,
        if result.eliminated {
            "（脱落）"
        } else {
            ""
        }
    ));
    lines.join("\n")
}

async fn finish(
    ctx: Context<'_>,
    game: &LiarDiceGame<rand::rngs::StdRng>,
    guild_id: u64,
    panel: &mut Message,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let channel_id = ctx.channel_id();
    panel
        .edit(
            http,
            EditMessage::new()
                .embed(panel_embed(game, ""))
                .components(vec![]),
        )
        .await?;
    if let Some(winner) = game.winner {
        if game.players.len() >= 2 {
            let month = current_month_key();
            let mut ranking = ctx.data().party_ranking.lock().unwrap();
            ranking.register(GAME_ID);
            ranking.record_win(guild_id as i64, winner, GAME_ID, &month);
        }
        channel_id
            .send_message(
                http,
                CreateMessage::new().embed(
                    CreateEmbed::new()
                        .title("ライアーダイス 終了")
                        .description(format!("🏆 <@{winner}> さんの勝ちです！")),
                ),
            )
            .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::game::liardice::ChallengeResult;

    #[test]
    fn lobby_note_format() {
        let members = vec![
            LobbyMember {
                user_id: 1,
                name: "host".into(),
            },
            LobbyMember {
                user_id: 2,
                name: "guest".into(),
            },
        ];
        let note = lobby_note(1, &members);
        assert!(note.contains("<@1> さんが募集中です。"));
        assert!(note.contains("参加者（2名）: <@1> <@2>"));
    }

    #[test]
    fn challenge_note_format() {
        let result = ChallengeResult {
            bid: (3, 4),
            bidder: 10,
            challenger: 20,
            actual: 2,
            bid_true: false,
            loser: 10,
            revealed: vec![(10, vec![4, 2]), (20, vec![1, 1, 3])],
            eliminated: false,
        };
        let note = challenge_note(&result);
        assert!(note.contains("<@20> のチャレンジ！"));
        assert!(note.contains("実際は2個でした"));
        assert!(note.contains("宣言は嘘でした。"));
        assert!(note.contains("<@10> がダイスを1つ失いました"));
    }
}
