//! 神経衰弱の Discord 配線。
//! 元: core/game/shinkei/cog.py
//!
//! Python 版は /game ハブから `start_recruit(interaction)` が呼ばれ、
//! 募集ロビー（30秒）→ 24 枚のカードボタン盤面で対戦する。ここでは
//! `/shinkei` スラッシュコマンドから同じ進行を行う。
//! そろえばもう一度、外れたら 2 秒見せて次の人へ。手番は 30 秒で、
//! 時間切れが続くと終了する。勝利数は party_ranking へ記録する
//! （2 人以上の勝負のときだけ）。
//!
//! 手番の時間切れは Python 版どおり代打ち（core/autoplay.take_idle_turn）
//! に委ね、オフ・不発のときは「手番を飛ばす」扱いにする（同じ通知文）。
//!
//! TODO(未移植への依存):
//! - 再起動復旧（restore_after_restart）は未配線。ただしチェックポイント
//!   の保存（_save_snapshot）と終了時の掃除は Python 版と同じ形式
//!   （data/game_restore.json の "shinkei" セクション）で行うため、
//!   復旧側は後からそのまま読める。
//! - パネルは Components V2 の代替として Embed＋ボタンで送る。

use std::collections::HashMap;
use std::time::Duration;

use poise::futures_util::{Stream, StreamExt};
use poise::serenity_prelude as serenity;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateMessage, EditMessage,
    Message,
};

use crate::features::{Context, Error, RestoreCtx};
use crate::logic::game::shinkei::{
    FlipResult, Phase, ShinkeiGame, BACK, MAX_PLAYERS, PAIRS, RECRUIT_SECONDS, REVEAL_SECONDS,
    ROW_SIZES, TURN_SECONDS,
};
use crate::logic::support::common::Json;
use crate::logic::support::messages::recruit_join_prompt;

use super::lobby::{respond_ephemeral, run_lobby, LobbyMember};
use super::{current_month_key, mentions, now_epoch};

pub const GAME_ID: &str = "shinkei";

// ---------------------------------------------------------------------------
// 純粋ヘルパー（文面組み立て）
// ---------------------------------------------------------------------------

/// スコア表示（Python 版 ShinkeiGame.score_text）。
pub fn score_text(game: &ShinkeiGame) -> String {
    let current = game.current();
    game.players
        .iter()
        .map(|uid| {
            let mark = if game.phase == Phase::Playing && current == Some(*uid) {
                "> "
            } else {
                ""
            };
            format!(
                "{mark}<@{uid}>: {}ペア",
                game.scores.get(uid).copied().unwrap_or(0)
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// 末尾ではなく先頭から n 文字まで（Python 版 `text[:n]`）。
fn truncate_chars(text: &str, n: usize) -> String {
    text.chars().take(n).collect()
}

/// 盤面本文（Python 版 Shinkei.board_text）。
pub fn board_text(game: &ShinkeiGame, note: &str) -> String {
    let head = if game.phase == Phase::Playing {
        match game.current() {
            Some(uid) => format!(
                "<@{uid}> さんの番です（{TURN_SECONDS}秒）。? のカードを2枚めくってください。"
            ),
            None => "ゲーム終了".to_string(),
        }
    } else {
        "ゲーム終了".to_string()
    };
    let mut body = if note.is_empty() {
        head
    } else {
        format!("{head}\n{note}")
    };
    let remaining_pairs = PAIRS - game.matched.len() / 2;
    body += &format!(
        "\n\n## ペア（残り {remaining_pairs}）\n{}",
        truncate_chars(&score_text(game), 1024)
    );
    body
}

/// 終了時に開示する全カードの並び（Python 版 finish の grid_lines）。
pub fn grid_text(game: &ShinkeiGame) -> String {
    let mut lines = Vec::new();
    let mut index = 0;
    for size in ROW_SIZES {
        let row: Vec<String> = game.cards[index..index + size]
            .iter()
            .map(|c| c.to_string())
            .collect();
        lines.push(row.join(" "));
        index += size;
    }
    lines.join("\n")
}

/// ロビー本文（Python 版 JoinView の note ＋ 参加者列）。
pub fn lobby_note(host_id: u64, members: &[LobbyMember]) -> String {
    let ids: Vec<u64> = members.iter().map(|m| m.user_id).collect();
    format!(
        "<@{host_id}> さんが募集中です。\n{}（ひとりでも遊べます）。\n参加者（{}名）: {}",
        recruit_join_prompt(RECRUIT_SECONDS as i64),
        members.len(),
        mentions(&ids)
    )
}

fn board_embed(game: &ShinkeiGame, note: &str) -> CreateEmbed {
    CreateEmbed::new()
        .title("神経衰弱")
        .description(board_text(game, note))
}

/// カードボタン（Python 版 CardButton: 状態でラベル/色/無効が変わる）。
fn card_button(game: &ShinkeiGame, channel_id: u64, index: usize) -> CreateButton {
    let (label, style, disabled) = if game.matched.contains_key(&index) {
        (game.cards[index].to_string(), ButtonStyle::Success, true)
    } else if game.face_up.contains(&index) {
        (game.cards[index].to_string(), ButtonStyle::Primary, true)
    } else {
        (
            BACK.to_string(),
            ButtonStyle::Secondary,
            game.phase != Phase::Playing,
        )
    };
    CreateButton::new(format!("shinkei:{channel_id}:{index}"))
        .label(label)
        .style(style)
        .disabled(disabled)
}

/// 盤面のボタン列（ROW_SIZES の行分け、Python 版 BoardView）。
fn board_components(game: &ShinkeiGame, channel_id: u64) -> Vec<CreateActionRow> {
    let mut rows = Vec::new();
    let mut index = 0;
    for size in ROW_SIZES {
        let mut buttons = Vec::new();
        for _ in 0..size {
            buttons.push(card_button(game, channel_id, index));
            index += 1;
        }
        rows.push(CreateActionRow::Buttons(buttons));
    }
    rows
}

/// custom_id からカード番号を取り出す（形式は Python 版どおり）。
fn parse_card_index(custom_id: &str, channel_id: u64) -> Option<usize> {
    custom_id
        .strip_prefix(&format!("shinkei:{channel_id}:"))?
        .parse::<usize>()
        .ok()
}

// ---------------------------------------------------------------------------
// 再起動復旧スナップショット（元: game_restore への _save_snapshot）
// ---------------------------------------------------------------------------

/// 手番開始時点とめくった結果をチェックポイントとして保存する。
/// TODO: 復旧（restore_after_restart）自体は未配線。
fn save_snapshot(
    data: &RestoreCtx,
    game: &ShinkeiGame,
    guild_id: u64,
    channel_id: u64,
    host_id: u64,
    names: &HashMap<u64, String>,
    message_id: Option<u64>,
) {
    if game.phase != Phase::Playing {
        return;
    }
    let players: Vec<Json> = game
        .players
        .iter()
        .map(|uid| {
            Json::Arr(vec![
                Json::Int(*uid as i64),
                Json::Obj(vec![
                    ("id".to_string(), Json::Int(*uid as i64)),
                    (
                        "name".to_string(),
                        Json::Str(names.get(uid).cloned().unwrap_or_default()),
                    ),
                ]),
            ])
        })
        .collect();
    let mut matched: Vec<(&usize, &u64)> = game.matched.iter().collect();
    matched.sort_by_key(|(index, _)| **index);
    let state = Json::Obj(vec![
        ("host_id".to_string(), Json::Int(host_id as i64)),
        ("players".to_string(), Json::Arr(players)),
        (
            "cards".to_string(),
            Json::Arr(
                game.cards
                    .iter()
                    .map(|c| Json::Str(c.to_string()))
                    .collect(),
            ),
        ),
        (
            "matched".to_string(),
            Json::Arr(
                matched
                    .into_iter()
                    .map(|(index, uid)| {
                        Json::Arr(vec![Json::Int(*index as i64), Json::Int(*uid as i64)])
                    })
                    .collect(),
            ),
        ),
        (
            "scores".to_string(),
            Json::Arr(
                game.players
                    .iter()
                    .map(|uid| {
                        Json::Arr(vec![
                            Json::Int(*uid as i64),
                            Json::Int(game.scores.get(uid).copied().unwrap_or(0)),
                        ])
                    })
                    .collect(),
            ),
        ),
        ("turn_index".to_string(), Json::Int(game.turn_index as i64)),
        (
            "message_id".to_string(),
            message_id
                .map(|id| Json::Int(id as i64))
                .unwrap_or(Json::Null),
        ),
    ]);
    let entry = Json::Obj(vec![
        ("game".to_string(), Json::Str(GAME_ID.to_string())),
        ("channel_id".to_string(), Json::Int(channel_id as i64)),
        ("guild_id".to_string(), Json::Int(guild_id as i64)),
        ("saved_at".to_string(), Json::Num(now_epoch())),
        ("state".to_string(), state),
    ]);
    let mut store = data.game_restore.lock().unwrap();
    store.update(|root| {
        if !matches!(root, Json::Obj(_)) {
            *root = Json::Obj(Vec::new());
        }
        let Json::Obj(sections) = root else { return };
        let pos = match sections.iter().position(|(k, _)| k == GAME_ID) {
            Some(i) => i,
            None => {
                sections.push((GAME_ID.to_string(), Json::Obj(Vec::new())));
                sections.len() - 1
            }
        };
        if let Json::Obj(entries) = &mut sections[pos].1 {
            let key = channel_id.to_string();
            if let Some((_, v)) = entries.iter_mut().find(|(k, _)| *k == key) {
                *v = entry;
            } else {
                entries.push((key, entry));
            }
        }
    });
}

/// 終了時のスナップショット掃除（元: _clear_snapshot）。
fn clear_snapshot(data: &RestoreCtx, channel_id: u64) {
    let mut store = data.game_restore.lock().unwrap();
    store.update(|root| {
        if let Json::Obj(sections) = root {
            if let Some((_, Json::Obj(entries))) = sections.iter_mut().find(|(k, _)| k == GAME_ID) {
                entries.retain(|(k, _)| *k != channel_id.to_string());
            }
        }
    });
}

// ---------------------------------------------------------------------------
// 進行
// ---------------------------------------------------------------------------

/// 神経衰弱の募集と対戦を進行します（元: Shinkei.start_recruit）
#[poise::command(slash_command, rename = "shinkei")]
pub async fn shinkei(ctx: Context<'_>) -> Result<(), Error> {
    start_from_hub(ctx).await
}

/// ハブからの開始（スラッシュコマンドと同じ進行）。
pub async fn start_from_hub(ctx: Context<'_>) -> Result<(), Error> {
    let channel_id = ctx.channel_id().get();
    let already_active = {
        let mut active = ctx.data().shinkei_active_channels.lock().unwrap();
        !active.insert(channel_id)
    };
    if already_active {
        ctx.send(
            poise::CreateReply::default()
                .content("このチャンネルでは既に神経衰弱が進行中です。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let result = run_recruit(ctx).await;
    ctx.data()
        .shinkei_active_channels
        .lock()
        .unwrap()
        .remove(&channel_id);
    result
}

/// 募集 → 対戦の流れ。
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
    let (outcome, lobby_msg) = run_lobby(
        http,
        &shard,
        channel_id,
        host,
        "神経衰弱 参加者募集",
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
    let names: HashMap<u64, String> = outcome
        .members
        .iter()
        .map(|m| (m.user_id, m.name.clone()))
        .collect();
    run_game(ctx, guild_id, players, names, lobby_msg).await
}

/// 対戦の進行（元: Shinkei.run_game）。
async fn run_game(
    ctx: Context<'_>,
    guild_id: u64,
    players: Vec<u64>,
    names: HashMap<u64, String>,
    lobby_msg: Message,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let channel_id = ctx.channel_id();
    let host_id = players.first().copied().unwrap_or(0);
    let mut game = {
        let mut rng = rand::rngs::StdRng::from_entropy();
        ShinkeiGame::new(players.clone(), None, &mut rng)
    };
    game.phase = Phase::Playing;
    let _ = lobby_msg.delete(http).await;
    let order = players
        .iter()
        .map(|u| names.get(u).cloned().unwrap_or_default())
        .collect::<Vec<_>>()
        .join(" → ");
    let mut board = crate::shared::cv2::send_message(
        &http.http,
        channel_id,
        &crate::shared::cv2::game_data(
            &board_embed(&game, &format!("順番: {order}")),
            &board_components(&game, channel_id.get()),
        ),
    )
    .await?;
    let mut last_notice: Option<Message> = None;
    play_loop(
        ctx,
        &mut game,
        guild_id,
        host_id,
        &names,
        &mut board,
        &mut last_notice,
    )
    .await?;
    finish(ctx, &mut game, guild_id, &mut board, &mut last_notice).await
}

/// 手番の繰り返し（元: Shinkei._play_loop）。
#[allow(clippy::too_many_arguments)]
async fn play_loop(
    ctx: Context<'_>,
    game: &mut ShinkeiGame,
    guild_id: u64,
    host_id: u64,
    names: &HashMap<u64, String>,
    board: &mut Message,
    last_notice: &mut Option<Message>,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = board.channel_id;
    let data = ctx.data();
    let mut idle_streak = 0usize;
    let mut stream = Box::pin(board.await_component_interactions(&shard).stream());
    while !game.finished() {
        save_snapshot(
            &data.restore_ctx(),
            game,
            guild_id,
            channel_id.get(),
            host_id,
            names,
            Some(board.id.get()),
        );
        game.turn_done = false;
        let uid = game.current().unwrap_or(0);
        let save = |g: &ShinkeiGame| {
            save_snapshot(
                &data.restore_ctx(),
                g,
                guild_id,
                channel_id.get(),
                host_id,
                names,
                Some(board.id.get()),
            );
        };
        let turn = tokio::time::timeout(
            Duration::from_secs(TURN_SECONDS),
            take_turn(http, game, &mut stream, channel_id.get(), &save),
        )
        .await;
        match turn {
            Ok(TurnEnd::Miss) => {
                idle_streak = 0;
                // 外れた 2 枚を少し見せてから裏に戻して次の人へ。
                tokio::time::sleep(Duration::from_secs(REVEAL_SECONDS)).await;
                game.next_turn();
                refresh(http, board, game, "").await?;
            }
            Ok(TurnEnd::Done) => break,
            Err(_) => {
                // 時間切れは代打ち（Python 版 idle_turn）。代打ちが
                // オフ・不発なら手番を飛ばす。結果はどちらも "timeout"
                // として連続時間切れに数える（Python 版 _play_loop どおり）。
                idle_turn(ctx, game, guild_id, uid, names, board, last_notice).await?;
                idle_streak += 1;
                if idle_streak >= 2 * game.players.len().max(1) {
                    notice(
                        ctx,
                        last_notice,
                        "だれもめくらない状態が続いたので終了します。",
                    )
                    .await?;
                    break;
                }
            }
        }
    }
    Ok(())
}

/// 時間切れの代打ち（Python 版 idle_turn）。代打ちが有効なら
/// めくるカードを選ばせて通知文とともにめくり、そろえば同じ手番で
/// 続けてめくる。オフ・不発なら手番を飛ばして通知する。
#[allow(clippy::too_many_arguments)]
async fn idle_turn(
    ctx: Context<'_>,
    game: &mut ShinkeiGame,
    guild_id: u64,
    uid: u64,
    names: &HashMap<u64, String>,
    board: &mut Message,
    last_notice: &mut Option<Message>,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let display = names.get(&uid).cloned().unwrap_or_else(|| uid.to_string());
    loop {
        if game.finished() || game.current() != Some(uid) {
            return Ok(());
        }
        let legal: Vec<String> = game.hidden().iter().map(|i| (i + 1).to_string()).collect();
        if legal.is_empty() {
            game.next_turn();
            refresh(http, board, game, "").await?;
            return Ok(());
        }
        let mut face_up = serde_json::Map::new();
        for i in &game.face_up {
            face_up.insert(
                (i + 1).to_string(),
                serde_json::Value::String(game.cards[*i].to_string()),
            );
        }
        let mut matched: Vec<usize> = game.matched.keys().map(|i| i + 1).collect();
        matched.sort_unstable();
        let state = serde_json::json!({
            "game": "神経衰弱",
            "cards": game.cards.len(),
            "face_up": face_up,
            "matched": matched,
        });
        let describe = |a: &str| format!("{a}番のカードをめく");
        let picked = crate::features::game::jinrou::autoplay::take_idle_turn(
            ctx.data(),
            guild_id,
            &display,
            &state,
            &legal,
            "神経衰弱で、めくるカードの番号を 1 つ選んでください",
            &describe,
            None,
        )
        .await;
        let Some((action, notice_text)) = picked else {
            // 代打ちオフ・不発: 手番を飛ばす（Python 版どおり）。
            notice(
                ctx,
                last_notice,
                &format!("<@{uid}> さんは時間切れのため、手番を飛ばします。"),
            )
            .await?;
            game.next_turn();
            refresh(http, board, game, "").await?;
            return Ok(());
        };
        let index = match action.parse::<usize>() {
            Ok(n) if n >= 1 => n - 1,
            _ => {
                game.next_turn();
                refresh(http, board, game, "").await?;
                return Ok(());
            }
        };
        notice(ctx, last_notice, &notice_text).await?;
        match game.flip(uid, index) {
            FlipResult::Miss => {
                // 外れた 2 枚を少し見せてから裏に戻して次の人へ。
                refresh(http, board, game, "").await?;
                tokio::time::sleep(Duration::from_secs(REVEAL_SECONDS)).await;
                game.next_turn();
                refresh(http, board, game, "").await?;
                return Ok(());
            }
            FlipResult::Invalid => {
                game.next_turn();
                refresh(http, board, game, "").await?;
                return Ok(());
            }
            FlipResult::First | FlipResult::Match => {
                refresh(http, board, game, "").await?;
                // 1枚目・そろった場合は同じ手番で続けてめくる。
            }
        }
    }
}

/// 1 人の手番（元: Shinkei.play_turn の対話側＋ on_flip）。
enum TurnEnd {
    Miss,
    Done,
}

async fn take_turn(
    http: &serenity::Context,
    game: &mut ShinkeiGame,
    stream: &mut (impl Stream<Item = ComponentInteraction> + Unpin),
    channel_id: u64,
    save: &(dyn Fn(&ShinkeiGame) + Send + Sync),
) -> TurnEnd {
    loop {
        let Some(interaction) = stream.next().await else {
            return TurnEnd::Done;
        };
        if game.phase != Phase::Playing {
            let _ = respond_ephemeral(http, &interaction, "このゲームは終わりました。").await;
            continue;
        }
        let uid = game.current().unwrap_or(0);
        if interaction.user.id.get() != uid {
            let _ = respond_ephemeral(http, &interaction, "あなたの番ではありません。").await;
            continue;
        }
        if game.turn_done || game.face_up.len() >= 2 {
            let _ = respond_ephemeral(
                http,
                &interaction,
                "カードを戻しています。少し待ってください。",
            )
            .await;
            continue;
        }
        let Some(index) = parse_card_index(&interaction.data.custom_id, channel_id) else {
            continue;
        };
        match game.flip(uid, index) {
            FlipResult::Invalid => {
                let _ = respond_ephemeral(http, &interaction, "そのカードはめくれません。").await;
            }
            FlipResult::First => {
                let _ = update_board(&interaction, http, game, channel_id, "").await;
            }
            FlipResult::Match => {
                save(game);
                let _ = update_board(
                    &interaction,
                    http,
                    game,
                    channel_id,
                    "そろいました！ もう一度めくれます。",
                )
                .await;
                if game.finished() {
                    game.turn_done = true;
                    return TurnEnd::Done;
                }
            }
            FlipResult::Miss => {
                game.turn_done = true;
                save(game);
                let _ = update_board(
                    &interaction,
                    http,
                    game,
                    channel_id,
                    "残念、そろいませんでした。",
                )
                .await;
                return TurnEnd::Miss;
            }
        }
    }
}

/// ボタン応答で盤面を差し替える。
async fn update_board(
    interaction: &ComponentInteraction,
    http: &serenity::Context,
    game: &ShinkeiGame,
    channel_id: u64,
    note: &str,
) -> Result<(), Error> {
    interaction
        .create_response(
            http,
            CreateInteractionResponse::UpdateMessage(
                CreateInteractionResponseMessage::new()
                    .embed(board_embed(game, note))
                    .components(board_components(game, channel_id)),
            ),
        )
        .await?;
    Ok(())
}

/// 盤面メッセージを編集する（元: Shinkei.refresh）。
async fn refresh(
    http: &serenity::Context,
    board: &mut Message,
    game: &ShinkeiGame,
    note: &str,
) -> Result<(), Error> {
    board
        .edit(
            http,
            EditMessage::new()
                .embed(board_embed(game, note))
                .components(board_components(game, board.channel_id.get())),
        )
        .await?;
    Ok(())
}

/// 進行通知は常に最新 1 通だけ残す（元: Shinkei._notice）。
async fn notice(
    ctx: Context<'_>,
    last_notice: &mut Option<Message>,
    body: &str,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    if let Some(old) = last_notice.take() {
        let _ = old.delete(http).await;
    }
    let message = ctx
        .channel_id()
        .send_message(
            http,
            CreateMessage::new().embed(CreateEmbed::new().description(body)),
        )
        .await?;
    *last_notice = Some(message);
    Ok(())
}

/// 終了処理（元: Shinkei.finish）。
async fn finish(
    ctx: Context<'_>,
    game: &mut ShinkeiGame,
    guild_id: u64,
    board: &mut Message,
    last_notice: &mut Option<Message>,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let channel_id = ctx.channel_id();
    game.phase = Phase::Done;
    game.face_up.clear();
    let winners = if game.finished() {
        game.winners()
    } else {
        Vec::new()
    };
    if game.players.len() >= 2 {
        let month = current_month_key();
        let mut ranking = ctx.data().party_ranking.lock().unwrap();
        for &winner in &winners {
            ranking.record_win(guild_id as i64, winner as i64, GAME_ID, &month);
        }
    }
    // 盤面パネルは全カードを開示した表示専用にして残す。
    board
        .edit(
            http,
            EditMessage::new()
                .embed(CreateEmbed::new().title("神経衰弱").description(format!(
                    "{}\n\n{}",
                    board_text(game, ""),
                    grid_text(game)
                )))
                .components(vec![]),
        )
        .await?;
    let winner_text = if !winners.is_empty() {
        if game.players.len() < 2 {
            "全部そろいました！（ひとり遊びはランキングに数えません）".to_string()
        } else {
            format!(
                "勝者: {}",
                winners
                    .iter()
                    .map(|u| format!("<@{u}>"))
                    .collect::<Vec<_>>()
                    .join("、")
            )
        }
    } else {
        "勝者なし".to_string()
    };
    if let Some(old) = last_notice.take() {
        let _ = old.delete(http).await;
    }
    let scores = truncate_chars(&score_text(game), 1024);
    channel_id
        .send_message(
            http,
            CreateMessage::new().embed(CreateEmbed::new().title("神経衰弱 終了").description(
                format!(
                    "{winner_text}\n\n## 結果\n{}",
                    if scores.is_empty() {
                        "（なし）".to_string()
                    } else {
                        scores
                    }
                ),
            )),
        )
        .await?;
    clear_snapshot(&ctx.data().restore_ctx(), channel_id.get());
    Ok(())
}

// ---------------------------------------------------------------------------
// 再起動復旧（元: game_restore.restore_after_restart の shinkei 分）
// ---------------------------------------------------------------------------

/// 復旧した神経衰弱セッション。対話は hub のステップ駆動で進める
/// （再起動前のコレクタループは残っていないため）。
pub struct RestoredShinkei {
    pub game: ShinkeiGame,
    pub guild_id: u64,
    pub host_id: u64,
    pub names: HashMap<u64, String>,
    pub panel: Message,
    /// 外した 2 枚を見せている最中（裏返し待ち）。
    pub miss_pending: bool,
    /// 連続時間切れ回数（run_game の idle_streak 相当）。
    pub idle_streak: usize,
}

/// 復旧ステップの結果。
pub enum RestoredStep {
    /// 継続（手番の途中）。
    Active,
    /// 外して 2 枚を見せている。呼び出し側が遅延タスクで
    /// [`restored_miss_refresh`] を呼ぶ。
    MissPending,
    /// 終了した（記録と片付けまで済み）。
    Finished,
}

/// 保存 state から対局を組み直す（元: restore の state 検証）。
/// 形式は [`save_snapshot`] が書く state そのもの。
pub fn session_from_state(state: &Json) -> Option<(ShinkeiGame, u64, HashMap<u64, String>)> {
    let host_id = j_int(state.get("host_id"))? as u64;
    let mut players = Vec::new();
    let mut names = HashMap::new();
    for entry in j_arr(state.get("players"))? {
        let pair = j_arr(Some(entry))?;
        let uid = j_int(pair.first())? as u64;
        let name = pair
            .get(1)
            .and_then(|m| j_str(m.get("name")))
            .unwrap_or("")
            .to_string();
        players.push(uid);
        names.insert(uid, name);
    }
    if players.len() < 2 || players.len() > MAX_PLAYERS {
        return None;
    }
    let cards: Vec<char> = j_arr(state.get("cards"))?
        .iter()
        .map(|c| j_str(Some(c)).and_then(|s| s.chars().next()))
        .collect::<Option<Vec<_>>>()?;
    if cards.len() != PAIRS * 2 {
        return None;
    }
    let pair_list = |key: &str| -> Option<Vec<(i64, i64)>> {
        j_arr(state.get(key))?
            .iter()
            .map(|pair| {
                let a = j_arr(Some(pair))?;
                Some((j_int(a.first())?, j_int(a.get(1))?))
            })
            .collect()
    };
    let matched: HashMap<usize, u64> = pair_list("matched")?
        .into_iter()
        .map(|(i, u)| (i as usize, u as u64))
        .collect();
    let scores: HashMap<u64, i64> = pair_list("scores")?
        .into_iter()
        .map(|(u, s)| (u as u64, s))
        .collect();
    let turn_index = j_int(state.get("turn_index"))? as usize;
    let game = ShinkeiGame {
        players,
        cards,
        matched,
        face_up: Vec::new(),
        scores,
        turn_index,
        phase: Phase::Playing,
        turn_done: false,
    };
    Some((game, host_id, names))
}

fn j_int(v: Option<&Json>) -> Option<i64> {
    match v {
        Some(Json::Int(n)) => Some(*n),
        Some(Json::Num(n)) => Some(*n as i64),
        _ => None,
    }
}

fn j_str(v: Option<&Json>) -> Option<&str> {
    match v {
        Some(Json::Str(s)) => Some(s.as_str()),
        _ => None,
    }
}

fn j_arr(v: Option<&Json>) -> Option<&Vec<Json>> {
    match v {
        Some(Json::Arr(items)) => Some(items),
        _ => None,
    }
}

/// 復旧開始: 盤面パネルを出し直す（元: restore_session の shinkei 分）。
pub async fn restore_start(
    http: &serenity::Context,
    data: &RestoreCtx,
    guild_id: u64,
    channel_id: u64,
    state: &Json,
) -> Result<Option<RestoredShinkei>, Error> {
    let Some((game, host_id, names)) = session_from_state(state) else {
        return Ok(None);
    };
    let order = mentions(game.order());
    let panel = serenity::ChannelId::new(channel_id)
        .send_message(
            http,
            CreateMessage::new()
                .embed(board_embed(&game, &format!("順番: {order}")))
                .components(board_components(&game, channel_id)),
        )
        .await?;
    save_snapshot(
        data,
        &game,
        guild_id,
        channel_id,
        host_id,
        &names,
        Some(panel.id.get()),
    );
    Ok(Some(RestoredShinkei {
        game,
        guild_id,
        host_id,
        names,
        panel,
        miss_pending: false,
        idle_streak: 0,
    }))
}

/// 復旧セッションへの1インタラクション（元: play_turn の対話側）。
pub async fn restore_step(
    http: &serenity::Context,
    data: &RestoreCtx,
    session: &mut RestoredShinkei,
    interaction: &ComponentInteraction,
) -> Result<RestoredStep, Error> {
    let channel_id = session.panel.channel_id.get();
    let game = &mut session.game;
    if game.phase != Phase::Playing {
        respond_ephemeral(http, interaction, "このゲームは終わりました。").await?;
        return Ok(RestoredStep::Active);
    }
    if session.miss_pending || game.turn_done || game.face_up.len() >= 2 {
        respond_ephemeral(
            http,
            interaction,
            "カードを戻しています。少し待ってください。",
        )
        .await?;
        return Ok(RestoredStep::Active);
    }
    let uid = game.current().unwrap_or(0);
    if interaction.user.id.get() != uid {
        respond_ephemeral(http, interaction, "あなたの番ではありません。").await?;
        return Ok(RestoredStep::Active);
    }
    let Some(index) = parse_card_index(&interaction.data.custom_id, channel_id) else {
        return Ok(RestoredStep::Active);
    };
    match game.flip(uid, index) {
        FlipResult::Invalid => {
            respond_ephemeral(http, interaction, "そのカードはめくれません。").await?;
            Ok(RestoredStep::Active)
        }
        FlipResult::First => {
            update_board(interaction, http, game, channel_id, "").await?;
            session.idle_streak = 0;
            Ok(RestoredStep::Active)
        }
        FlipResult::Match => {
            save_snapshot(
                data,
                game,
                session.guild_id,
                channel_id,
                session.host_id,
                &session.names,
                Some(session.panel.id.get()),
            );
            update_board(
                interaction,
                http,
                game,
                channel_id,
                "そろいました！ もう一度めくれます。",
            )
            .await?;
            if game.finished() {
                game.turn_done = true;
                finish_restored(http, data, session).await?;
                return Ok(RestoredStep::Finished);
            }
            session.idle_streak = 0;
            Ok(RestoredStep::Active)
        }
        FlipResult::Miss => {
            game.turn_done = true;
            save_snapshot(
                data,
                game,
                session.guild_id,
                channel_id,
                session.host_id,
                &session.names,
                Some(session.panel.id.get()),
            );
            session.miss_pending = true;
            update_board(
                interaction,
                http,
                game,
                channel_id,
                "残念、そろいませんでした。",
            )
            .await?;
            Ok(RestoredStep::MissPending)
        }
    }
}

/// 外した 2 枚を裏返して次の手番へ（呼び出し側が遅延実行する）。
pub async fn restored_miss_refresh(
    http: &serenity::Context,
    session: &mut RestoredShinkei,
) -> Result<(), Error> {
    if !session.miss_pending {
        return Ok(());
    }
    session.miss_pending = false;
    session.idle_streak = 0;
    session.game.next_turn();
    session.game.turn_done = false;
    refresh(http, &mut session.panel, &session.game, "").await
}

/// 復旧セッションでの代打ち結果。
enum RestoreIdle {
    /// 代打ちオフ・不発（呼び出し側が手番を飛ばす）。
    Skipped,
    /// 代打ちで手を進めた（そろった・無効手で手番交代・終了）。
    Played,
    /// 代打ちで外した（2枚を見せたまま MissPending として返す）。
    MissPending,
}

/// 復旧セッションの代打ち（Python 版 idle_turn のステップ版）。
/// 通常対局の idle_turn と同じ作法で、d1 にめくるカードを選ばせる。
async fn restore_idle_turn(
    http: &serenity::Context,
    data: &RestoreCtx,
    session: &mut RestoredShinkei,
    uid: u64,
) -> Result<RestoreIdle, Error> {
    let channel_id = session.panel.channel_id;
    let display = session
        .names
        .get(&uid)
        .cloned()
        .unwrap_or_else(|| uid.to_string());
    let enabled = crate::features::game::jinrou::autoplay::autoplay_enabled_in(
        &data.guild_settings,
        session.guild_id,
    );
    if !enabled {
        return Ok(RestoreIdle::Skipped);
    }
    loop {
        if session.game.finished() || session.game.current() != Some(uid) {
            return Ok(RestoreIdle::Played);
        }
        let legal: Vec<String> = session
            .game
            .hidden()
            .iter()
            .map(|i| (i + 1).to_string())
            .collect();
        if legal.is_empty() {
            session.game.next_turn();
            return Ok(RestoreIdle::Played);
        }
        let mut face_up = serde_json::Map::new();
        for i in &session.game.face_up {
            face_up.insert(
                (i + 1).to_string(),
                serde_json::Value::String(session.game.cards[*i].to_string()),
            );
        }
        let mut matched: Vec<usize> = session.game.matched.keys().map(|i| i + 1).collect();
        matched.sort_unstable();
        let state = serde_json::json!({
            "game": "神経衰弱",
            "cards": session.game.cards.len(),
            "face_up": face_up,
            "matched": matched,
        });
        let describe = |a: &str| format!("{a}番のカードをめく");
        let picked = crate::features::game::jinrou::autoplay::take_idle_turn_enabled(
            true,
            &display,
            &state,
            &legal,
            "神経衰弱で、めくるカードの番号を 1 つ選んでください",
            &describe,
            None,
        )
        .await;
        let Some((action, notice_text)) = picked else {
            return Ok(RestoreIdle::Skipped);
        };
        let index = match action.parse::<usize>() {
            Ok(n) if n >= 1 => n - 1,
            _ => {
                session.game.next_turn();
                return Ok(RestoreIdle::Played);
            }
        };
        channel_id
            .send_message(http, CreateMessage::new().content(&notice_text))
            .await?;
        match session.game.flip(uid, index) {
            FlipResult::Miss => {
                session.game.turn_done = true;
                save_snapshot(
                    data,
                    &session.game,
                    session.guild_id,
                    channel_id.get(),
                    session.host_id,
                    &session.names,
                    Some(session.panel.id.get()),
                );
                session.miss_pending = true;
                refresh(http, &mut session.panel, &session.game, "").await?;
                return Ok(RestoreIdle::MissPending);
            }
            FlipResult::Invalid => {
                session.game.next_turn();
                return Ok(RestoreIdle::Played);
            }
            FlipResult::First | FlipResult::Match => {
                save_snapshot(
                    data,
                    &session.game,
                    session.guild_id,
                    channel_id.get(),
                    session.host_id,
                    &session.names,
                    Some(session.panel.id.get()),
                );
                refresh(http, &mut session.panel, &session.game, "").await?;
                // 1枚目・そろった場合は同じ手番で続けてめくる。
            }
        }
    }
}

/// 復旧セッションの手番時間切れ（run_game の時間切れ処理のステップ版）。
/// 代打ちが有効なら d1 にめくらせ、オフ・不発なら手番を飛ばす。
/// 連続時間切れが全員の2周分に達したら終了する。
pub async fn restore_timeout_step(
    http: &serenity::Context,
    data: &RestoreCtx,
    session: &mut RestoredShinkei,
) -> Result<RestoredStep, Error> {
    if session.miss_pending
        || session.game.turn_done
        || session.game.face_up.len() >= 2
        || session.game.phase != Phase::Playing
    {
        return Ok(RestoredStep::Active);
    }
    let channel_id = session.panel.channel_id;
    let uid = session.game.current().unwrap_or(0);
    match restore_idle_turn(http, data, session, uid).await? {
        RestoreIdle::MissPending => return Ok(RestoredStep::MissPending),
        RestoreIdle::Played => {
            // 代打ちで進めた場合も時間切れ1回として数える
            // （Python 版 _play_loop の "timeout" 集計どおり）。
            session.idle_streak += 1;
            if session.game.finished() {
                finish_restored(http, data, session).await?;
                return Ok(RestoredStep::Finished);
            }
            if session.idle_streak >= 2 * session.game.players.len().max(1) {
                channel_id
                    .send_message(
                        http,
                        CreateMessage::new()
                            .content("だれもめくらない状態が続いたので終了します。"),
                    )
                    .await?;
                finish_restored(http, data, session).await?;
                return Ok(RestoredStep::Finished);
            }
            save_snapshot(
                data,
                &session.game,
                session.guild_id,
                channel_id.get(),
                session.host_id,
                &session.names,
                Some(session.panel.id.get()),
            );
            refresh(http, &mut session.panel, &session.game, "").await?;
            return Ok(RestoredStep::Active);
        }
        RestoreIdle::Skipped => {}
    }
    channel_id
        .send_message(
            http,
            CreateMessage::new()
                .content(format!("<@{uid}> さんは時間切れのため、手番を飛ばします。")),
        )
        .await?;
    session.idle_streak += 1;
    if session.idle_streak >= 2 * session.game.players.len().max(1) {
        channel_id
            .send_message(
                http,
                CreateMessage::new().content("だれもめくらない状態が続いたので終了します。"),
            )
            .await?;
        finish_restored(http, data, session).await?;
        return Ok(RestoredStep::Finished);
    }
    session.game.next_turn();
    save_snapshot(
        data,
        &session.game,
        session.guild_id,
        channel_id.get(),
        session.host_id,
        &session.names,
        Some(session.panel.id.get()),
    );
    refresh(http, &mut session.panel, &session.game, "").await?;
    Ok(RestoredStep::Active)
}

/// 復旧セッションの終了処理（[`finish`] の Data 駆動版）。
async fn finish_restored(
    http: &serenity::Context,
    data: &RestoreCtx,
    session: &mut RestoredShinkei,
) -> Result<(), Error> {
    let channel_id = session.panel.channel_id;
    let game = &mut session.game;
    game.phase = Phase::Done;
    game.face_up.clear();
    let winners = game.winners();
    if game.players.len() >= 2 {
        let month = current_month_key();
        let mut ranking = data.party_ranking.lock().unwrap();
        for &winner in &winners {
            ranking.record_win(session.guild_id as i64, winner as i64, GAME_ID, &month);
        }
    }
    session
        .panel
        .edit(
            http,
            EditMessage::new()
                .embed(CreateEmbed::new().title("神経衰弱").description(format!(
                    "{}\n\n{}",
                    board_text(game, ""),
                    grid_text(game)
                )))
                .components(vec![]),
        )
        .await?;
    let winner_text = if !winners.is_empty() {
        if game.players.len() < 2 {
            "全部そろいました！（ひとり遊びはランキングに数えません）".to_string()
        } else {
            format!(
                "勝者: {}",
                winners
                    .iter()
                    .map(|u| format!("<@{u}>"))
                    .collect::<Vec<_>>()
                    .join("、")
            )
        }
    } else {
        "勝者なし".to_string()
    };
    let scores = truncate_chars(&score_text(game), 1024);
    channel_id
        .send_message(
            http,
            CreateMessage::new().embed(CreateEmbed::new().title("神経衰弱 終了").description(
                format!(
                    "{winner_text}\n\n## 結果\n{}",
                    if scores.is_empty() {
                        "（なし）".to_string()
                    } else {
                        scores
                    }
                ),
            )),
        )
        .await?;
    clear_snapshot(data, channel_id.get());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn paired_cards() -> Vec<char> {
        "AABBCCDDEEFFGGHHIIJJKKLL".chars().collect()
    }

    fn game() -> ShinkeiGame {
        let mut rng = StdRng::seed_from_u64(0);
        let mut g = ShinkeiGame::new(vec![100, 101], Some(paired_cards()), &mut rng);
        g.phase = Phase::Playing;
        g
    }

    #[test]
    fn score_and_board_text() {
        let mut g = game();
        g.scores.insert(100, 2);
        assert_eq!(score_text(&g), "> <@100>: 2ペア\n<@101>: 0ペア");
        let body = board_text(&g, "");
        assert!(body.starts_with("<@100> さんの番です（30秒）。? のカードを2枚めくってください。"));
        assert!(body.contains("## ペア（残り 12）"));
        let body = board_text(&g, "そろいました！ もう一度めくれます。");
        assert!(body.contains("めくってください。\nそろいました！"));
        g.phase = Phase::Done;
        assert!(board_text(&g, "").starts_with("ゲーム終了"));
        assert!(!score_text(&g).starts_with('>'));
    }

    #[test]
    fn grid_text_rows() {
        let g = game();
        assert_eq!(
            grid_text(&g),
            "A A B B C\nC D D E E\nF F G G H\nH I I J J\nK K L L"
        );
    }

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
        assert!(note.contains("募集時間: 30秒（ひとりでも遊べます）。"));
        assert!(note.contains("参加者（2名）: <@1> <@2>"));
    }

    #[test]
    fn card_index_parsing() {
        assert_eq!(parse_card_index("shinkei:555:7", 555), Some(7));
        assert_eq!(parse_card_index("shinkei:556:7", 555), None);
        assert_eq!(parse_card_index("shinkei:555:x", 555), None);
        assert_eq!(parse_card_index("other:555:7", 555), None);
    }

    #[test]
    fn board_components_shape() {
        let g = game();
        let rows = board_components(&g, 42);
        assert_eq!(rows.len(), 5);
        // ボタンの custom_id は Python 版の形式を維持する。
        let json = format!("{:?}", rows[0]);
        assert!(json.contains("shinkei:42:0"));
    }
}
