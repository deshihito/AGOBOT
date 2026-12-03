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
//! TODO(未移植への依存):
//! - 手番の時間切れでの代打ち（core/autoplay.take_idle_turn）は未配線の
//!   ため、時間切れは「手番を飛ばす」扱いにする（Python 版で autoplay が
//!   結果を返さなかったときと同じ扱い・同じ通知文）。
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

use crate::features::{Context, Data, Error};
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
    data: &Data,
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
fn clear_snapshot(data: &Data, channel_id: u64) {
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
    let mut board = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(board_embed(&game, &format!("順番: {order}")))
                .components(board_components(&game, channel_id.get())),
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
            data,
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
                data,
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
                // 時間切れ（代打ちは未配線のため手番を飛ばす）。
                notice(
                    ctx,
                    last_notice,
                    &format!("<@{uid}> さんは時間切れのため、手番を飛ばします。"),
                )
                .await?;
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
                game.next_turn();
                refresh(http, board, game, "").await?;
            }
        }
    }
    Ok(())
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
    clear_snapshot(ctx.data(), channel_id.get());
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
