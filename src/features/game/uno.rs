//! UNO の Discord 配線。
//! 元: core/game/uno/cog.py ＋ core/game/uno/board.py
//!
//! Python 版は /game ハブから `start_recruit(interaction)` が呼ばれ、
//! 募集（60秒）→ 手札セレクトでカードを出す対戦を行う。
//! ここでは `/uno` スラッシュコマンドから同じ進行を行う。
//! 手札の選択は本人だけが見える ephemeral セレクトで行う。
//! 手番は180秒で自動で1枚引いてパス、ワイルドの色選びは30秒で
//! 自動決定する（Python 版 TURN_TIMEOUT / COLOR_TIMEOUT と同じ）。
//!
//! TODO(未移植への依存):
//! - パネルは Components V2 の代替として Embed＋ボタンで送る。
//! - 盤面画像（board.py の描画）は未配線で、場札はテキスト表示。
//! - UNO 宣言（残り1枚の宣言とペナルティ）はロジック移植の範囲外
//!   だったため未配線。
//! - 参加上限は Python 版 99 人だが、配線側で10人に絞る。

use std::time::Duration;

use poise::futures_util::{Stream, StreamExt};
use poise::serenity_prelude as serenity;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateMessage, CreateSelectMenu,
    CreateSelectMenuKind, CreateSelectMenuOption, EditMessage, Message,
};

use crate::features::{Context, Error};
use crate::logic::game::uno::{
    auto_choose_color, choose_wild_color, parse_card, play_card, PlayOutcome, UnoGame, COLORS,
};
use crate::logic::support::messages::recruit_join_prompt;

use super::lobby::{respond_ephemeral, run_lobby, start_ephemeral, LobbyMember};
use super::mentions;

/// 募集時間（Python 版の募集ポーリング 60 秒）。
const RECRUIT_SECONDS: u64 = 60;
/// 最少人数（Python 版 min_players=2）。
const MIN_PLAYERS: usize = 2;
/// 参加上限（配線側で絞る。Python 版は99）。
const MAX_PLAYERS: usize = 10;
/// 手番の制限時間（Python 版 TURN_TIMEOUT）。
const TURN_SECONDS: u64 = 180;
/// ワイルドの色選びの制限時間（Python 版 COLOR_TIMEOUT）。
const COLOR_SECONDS: u64 = 30;

pub fn lobby_note(host_id: u64, members: &[LobbyMember]) -> String {
    let ids: Vec<u64> = members.iter().map(|m| m.user_id).collect();
    format!(
        "<@{host_id}> さんが募集中です。\n{}\n参加者（{}名）: {}",
        recruit_join_prompt(RECRUIT_SECONDS as i64),
        members.len(),
        mentions(&ids)
    )
}

/// 現在の色の表示（ワイルド指定があればそれを優先）。
pub fn current_color_text(game: &UnoGame) -> String {
    if let Some(color) = &game.current_color {
        return color.clone();
    }
    game.discard_pile
        .last()
        .map(|top| parse_card(top).0.unwrap_or_else(|| "（なし）".to_string()))
        .unwrap_or_else(|| "（なし）".to_string())
}

/// 状態本文（場札・各プレイヤーの手札枚数・手番）。
pub fn status_text(game: &UnoGame, note: &str) -> String {
    let top = game
        .discard_pile
        .last()
        .cloned()
        .unwrap_or_else(|| "（なし）".to_string());
    let mut lines: Vec<String> = vec![
        format!("場札: **{top}**（現在の色: {}）", current_color_text(game)),
        format!(
            "回る方向: {}／山札: {}枚",
            if game.direction >= 0 {
                "正順"
            } else {
                "逆順"
            },
            game.deck.len()
        ),
    ];
    if game.pending_draw_count > 0 {
        lines.push(format!(
            "ドロー累積中: {}枚（対抗カードを出すか、全部引き取ってください）",
            game.pending_draw_count
        ));
    }
    for uid in &game.players {
        let count = game.hands.get(uid).map(|h| h.len()).unwrap_or(0);
        lines.push(format!("<@{uid}>: {}枚", count));
    }
    if game.is_started {
        let current = game.players[game.current_player_idx];
        lines.push(format!(
            "\n<@{current}> さんの番です（{TURN_SECONDS}秒以内）。「手札を出す／引く」から操作してください。"
        ));
    }
    if !note.is_empty() {
        lines.push(note.to_string());
    }
    lines.join("\n")
}

fn panel_embed(game: &UnoGame, note: &str) -> CreateEmbed {
    CreateEmbed::new()
        .title("UNO")
        .description(status_text(game, note))
}

fn panel_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![CreateButton::new(
        "uno:hand",
    )
    .label("手札を出す／引く（手番の人）")
    .style(ButtonStyle::Primary)])]
}

/// UNO の募集と対戦を進行します（元: Uno.start_recruit）
#[poise::command(slash_command, rename = "uno")]
pub async fn uno(ctx: Context<'_>) -> Result<(), Error> {
    start_from_hub(ctx).await
}

/// ハブからの開始（スラッシュコマンドと同じ進行）。
pub async fn start_from_hub(ctx: Context<'_>) -> Result<(), Error> {
    let channel_id = ctx.channel_id().get();
    let already_active = {
        let mut active = ctx.data().uno_active_channels.lock().unwrap();
        !active.insert(channel_id)
    };
    if already_active {
        ctx.send(
            poise::CreateReply::default()
                .content("このチャンネルでは既にUNOが進行中です。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let result = run_recruit(ctx).await;
    ctx.data()
        .uno_active_channels
        .lock()
        .unwrap()
        .remove(&channel_id);
    result
}

async fn run_recruit(ctx: Context<'_>) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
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
        "UNO 参加者募集",
        &note,
        RECRUIT_SECONDS,
        MAX_PLAYERS,
        &no_hook,
    )
    .await?;
    if outcome.cancelled {
        return Ok(());
    }
    let players: Vec<i64> = outcome.members.iter().map(|m| m.user_id as i64).collect();
    if players.len() < MIN_PLAYERS {
        lobby_msg
            .edit(
                http,
                EditMessage::new()
                    .embed(
                        CreateEmbed::new().title("UNO 参加者募集").description(
                            "参加人数が足りなかったため（最低2人）、募集を終了しました。",
                        ),
                    )
                    .components(vec![]),
            )
            .await?;
        return Ok(());
    }
    run_game(ctx, players, lobby_msg).await
}

async fn run_game(ctx: Context<'_>, players: Vec<i64>, lobby_msg: Message) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let mut rng = rand::rngs::StdRng::from_entropy();
    let mut game = UnoGame::new(channel_id.get() as i64, players[0]);
    game.players = players.clone();
    let first = game.start_game(&mut rng);
    let _ = lobby_msg.delete(http).await;
    let mut panel = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(panel_embed(
                    &game,
                    &format!("カードを配りました。最初の場札は {first} です。"),
                ))
                .components(panel_components()),
        )
        .await?;
    let mut stream = Box::pin(panel.await_component_interactions(&shard).stream());
    let mut winner: Option<i64> = None;
    let mut note = String::new();
    while winner.is_none() {
        panel
            .edit(
                http,
                EditMessage::new()
                    .embed(panel_embed(&game, &note))
                    .components(panel_components()),
            )
            .await?;
        let current = game.players[game.current_player_idx];
        let turn = tokio::time::timeout(
            Duration::from_secs(TURN_SECONDS),
            take_turn(ctx, &mut game, &mut stream, &mut rng),
        )
        .await;
        match turn {
            Ok((text, won)) => {
                note = text;
                if won {
                    winner = Some(current);
                }
            }
            Err(_) => {
                // 時間切れは自動で引いてパス（累積中は累積分を引き取る）。
                if game.pending_draw_count > 0 {
                    let count = game.take_pending_draw(&mut rng, current);
                    note = format!(
                        "<@{current}> さんは時間切れのため、累積していた{count}枚を引き取りました。"
                    );
                } else {
                    game.draw_and_pass(&mut rng, current);
                    note = format!("<@{current}> さんは時間切れのため、1枚引いてパスしました。");
                }
            }
        }
    }
    finish(ctx, &game, winner.unwrap_or(0), &mut panel).await
}

/// 手番の操作（ephemeral の手札セレクトまで含む）。(文面, 上がったか) を返す。
async fn take_turn(
    ctx: Context<'_>,
    game: &mut UnoGame,
    stream: &mut (impl Stream<Item = ComponentInteraction> + Unpin),
    rng: &mut rand::rngs::StdRng,
) -> (String, bool) {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    loop {
        let Some(interaction) = stream.next().await else {
            return (String::new(), false);
        };
        if interaction.data.custom_id != "uno:hand" {
            continue;
        }
        let uid = interaction.user.id.get() as i64;
        if uid != game.players[game.current_player_idx] {
            let _ = respond_ephemeral(http, &interaction, "あなたの番ではありません。").await;
            continue;
        }
        if let Some(result) = hand_flow(http, &shard, &interaction, game, rng).await {
            return result;
        }
    }
}

/// 手札セレクトの ephemeral フロー。
async fn hand_flow(
    http: &serenity::Context,
    shard: &serenity::ShardMessenger,
    interaction: &ComponentInteraction,
    game: &mut UnoGame,
    rng: &mut rand::rngs::StdRng,
) -> Option<(String, bool)> {
    let uid = interaction.user.id.get() as i64;
    let playable = game.get_playable_cards(uid);
    // 同じカードを2枚持っていてもセレクトの値は重複できないため一意化する。
    let mut unique_cards: Vec<String> = playable.clone();
    unique_cards.sort();
    unique_cards.dedup();
    let options: Vec<CreateSelectMenuOption> = unique_cards
        .iter()
        .take(24)
        .map(|c| CreateSelectMenuOption::new(c.clone(), c.clone()))
        .collect();
    let mut rows: Vec<CreateActionRow> = Vec::new();
    if !options.is_empty() {
        rows.push(CreateActionRow::SelectMenu(CreateSelectMenu::new(
            "uno:play",
            CreateSelectMenuKind::String { options },
        )));
    }
    rows.push(CreateActionRow::Buttons(vec![
        if game.pending_draw_count > 0 {
            CreateButton::new("uno:draw")
                .label(format!("累積{}枚を引き取る", game.pending_draw_count))
                .style(ButtonStyle::Danger)
        } else {
            CreateButton::new("uno:draw")
                .label("1枚引いてパス")
                .style(ButtonStyle::Secondary)
        },
    ]));
    let content = if game.pending_draw_count > 0 {
        format!(
            "ドロー累積{}枚です。対抗カードを出すか、引き取ってください。",
            game.pending_draw_count
        )
    } else {
        "出すカードを選んでください（出せるカードが無ければ引いてパス）。".to_string()
    };
    let message = start_ephemeral(http, interaction, &content, rows)
        .await
        .ok()?;
    let mut stream = Box::pin(
        message
            .await_component_interactions(shard)
            .timeout(Duration::from_secs(TURN_SECONDS))
            .stream(),
    );
    while let Some(item) = stream.next().await {
        if item.user.id.get() as i64 != uid {
            continue;
        }
        match item.data.custom_id.as_str() {
            "uno:draw" => {
                let _ = item
                    .create_response(
                        http,
                        CreateInteractionResponse::UpdateMessage(
                            CreateInteractionResponseMessage::new()
                                .content("引きました。")
                                .components(vec![]),
                        ),
                    )
                    .await;
                if game.pending_draw_count > 0 {
                    let count = game.take_pending_draw(rng, uid);
                    return Some((
                        format!("<@{uid}> は累積していた{count}枚を引き取りました。"),
                        false,
                    ));
                }
                let drawn = game.draw_and_pass(rng, uid);
                return Some((
                    match drawn {
                        Some(card) => {
                            format!("<@{uid}> は1枚引いてパスしました（引いたカード: {card}）。")
                        }
                        None => format!("<@{uid}> はパスしました。"),
                    },
                    false,
                ));
            }
            "uno:play" => {
                let serenity::ComponentInteractionDataKind::StringSelect { values } =
                    &item.data.kind
                else {
                    continue;
                };
                let Some(card) = values.first().cloned() else {
                    continue;
                };
                let outcome = play_card(game, uid, &card);
                match outcome {
                    PlayOutcome::Invalid => {
                        let _ = respond_ephemeral(http, &item, "そのカードは出せません。").await;
                        continue;
                    }
                    PlayOutcome::NeedsColor => {
                        return color_flow(http, shard, &item, game, uid, &card).await;
                    }
                    _ => {
                        let _ = item
                            .create_response(
                                http,
                                CreateInteractionResponse::UpdateMessage(
                                    CreateInteractionResponseMessage::new()
                                        .content(format!("{card} を出しました。"))
                                        .components(vec![]),
                                ),
                            )
                            .await;
                        return Some(outcome_note(game, uid, &card, outcome));
                    }
                }
            }
            _ => {}
        }
    }
    None
}

/// ワイルドの色選び（ephemeral の色ボタン、30秒で自動決定）。
async fn color_flow(
    http: &serenity::Context,
    shard: &serenity::ShardMessenger,
    interaction: &ComponentInteraction,
    game: &mut UnoGame,
    uid: i64,
    card: &str,
) -> Option<(String, bool)> {
    let buttons: Vec<CreateButton> = COLORS
        .iter()
        .enumerate()
        .map(|(i, color)| {
            CreateButton::new(format!("uno:color:{i}"))
                .label(*color)
                .style(ButtonStyle::Primary)
        })
        .collect();
    let message = start_ephemeral(
        http,
        interaction,
        &format!("{card} を出しました。次の色を選んでください（{COLOR_SECONDS}秒以内）。"),
        vec![CreateActionRow::Buttons(buttons)],
    )
    .await
    .ok()?;
    let mut stream = Box::pin(
        message
            .await_component_interactions(shard)
            .timeout(Duration::from_secs(COLOR_SECONDS))
            .stream(),
    );
    let mut chosen: Option<&'static str> = None;
    while let Some(item) = stream.next().await {
        if item.user.id.get() as i64 != uid {
            continue;
        }
        let Some(idx) = item
            .data
            .custom_id
            .strip_prefix("uno:color:")
            .and_then(|v| v.parse::<usize>().ok())
        else {
            continue;
        };
        let _ = item
            .create_response(
                http,
                CreateInteractionResponse::UpdateMessage(
                    CreateInteractionResponseMessage::new()
                        .content(format!("色は {} です。", COLORS[idx]))
                        .components(vec![]),
                ),
            )
            .await;
        chosen = Some(COLORS[idx]);
        break;
    }
    let color = match chosen {
        Some(c) => c,
        None => {
            let hand = game.hands.get(&uid).cloned().unwrap_or_default();
            auto_choose_color(&hand)
        }
    };
    let outcome = choose_wild_color(game, uid, color);
    let won = outcome == PlayOutcome::Won;
    Some((
        format!("<@{uid}> が {card} を出しました。色は {color} です。"),
        won,
    ))
}

/// カードを出した結果の文面と勝敗。
pub fn outcome_note(game: &UnoGame, uid: i64, card: &str, outcome: PlayOutcome) -> (String, bool) {
    match outcome {
        PlayOutcome::Won => (format!("<@{uid}> が {card} を出して上がりました！"), true),
        PlayOutcome::Skipped => {
            // スキップされたのは出した人の次の人（手番は既に2つ進んでいる）。
            let actor = game.players.iter().position(|p| *p == uid).unwrap_or(0) as i64;
            let n = game.players.len() as i64;
            let skipped = game.players[(actor + game.direction).rem_euclid(n) as usize];
            (
                format!("<@{uid}> が {card} を出しました。<@{skipped}> さんは1回休みです。"),
                false,
            )
        }
        PlayOutcome::Reversed => (
            format!("<@{uid}> が {card} を出しました。回る方向が逆になりました。"),
            false,
        ),
        PlayOutcome::Stacked => (
            format!(
                "<@{uid}> が {card} を出しました。ドローが{}枚累積しています。",
                game.pending_draw_count
            ),
            false,
        ),
        _ => (format!("<@{uid}> が {card} を出しました。"), false),
    }
}

async fn finish(
    ctx: Context<'_>,
    game: &UnoGame,
    winner: i64,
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
    channel_id
        .send_message(
            http,
            CreateMessage::new().embed(
                CreateEmbed::new()
                    .title("UNO 終了")
                    .description(format!("🏆 <@{winner}> さんの勝ちです！")),
            ),
        )
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    fn started_game() -> UnoGame {
        let mut rng = rand::rngs::StdRng::seed_from_u64(9);
        let mut game = UnoGame::new(1, 10);
        game.players = vec![10, 20];
        game.start_game(&mut rng);
        game
    }

    #[test]
    fn lobby_note_format() {
        let members = vec![LobbyMember {
            user_id: 1,
            name: "host".into(),
        }];
        assert!(lobby_note(1, &members).contains("参加者（1名）: <@1>"));
    }

    #[test]
    fn status_text_shape() {
        let game = started_game();
        let text = status_text(&game, "");
        assert!(text.contains("場札: **"));
        assert!(text.contains("<@10>: 7枚"));
        assert!(text.contains("<@20>: 7枚"));
        assert!(text.contains("さんの番です"));
    }

    #[test]
    fn outcome_notes() {
        let mut game = started_game();
        game.discard_pile = vec!["赤の5".to_string()];
        game.current_color = Some("赤".to_string());
        game.hands
            .insert(10, vec!["赤のSkip".to_string(), "青の1".to_string()]);
        game.hands.insert(20, vec!["青の2".to_string()]);
        let outcome = play_card(&mut game, 10, "赤のSkip");
        let (note, won) = outcome_note(&game, 10, "赤のSkip", outcome);
        assert!(!won);
        assert!(note.contains("1回休み"));
    }
}
