//! 花火大会（Hanabi 系協力ゲーム）の Discord 配線。
//! 元: core/game/hanabi/cog.py ＋ core/game/hanabi/hanabi.py
//!
//! Python 版は /game ハブから `start_recruit(interaction)` が呼ばれ、
//! 募集ロビー（60秒・2〜5人）→ 出す／捨てる／ヒントを繰り返す。
//! ここでは `/hanabi` スラッシュコマンドから同じ進行を行う。
//! パネルでは手番の人だけ自分の手札を知識（ヒントで分かった情報）
//! 表示にし、他の人の手札は実物を見せる（Python 版の見え方と同じ）。
//! 手番が180秒進まなければ Python 版どおり自動で1枚捨てる
//! （ヒント満タンのときは出す）。
//!
//! TODO(未移植への依存):
//! - パネルは Components V2 の代替として Embed＋ボタンで送る。
//! - カードの画像描画は未配線で、テキスト表示。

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
use crate::logic::game::hanabi::{Card, Color, HanabiGame, Hint, Knowledge, MAX_HINTS};
use crate::logic::support::messages::recruit_join_prompt;

use super::lobby::{respond_ephemeral, run_lobby, start_ephemeral, LobbyMember};
use super::mentions;

/// 募集時間（Python 版 RECRUIT_SECONDS）。
const RECRUIT_SECONDS: u64 = 60;
/// 最少人数（Python 版 MIN_PLAYERS）。
const MIN_PLAYERS: usize = 2;
/// 最大人数（Python 版 MAX_PLAYERS）。
const MAX_PLAYERS: usize = 5;
/// 手番の制限時間（Python 版 TURN_SECONDS）。
const TURN_SECONDS: u64 = 180;
/// ephemeral 操作の制限時間。
const EPHEMERAL_SECONDS: u64 = 120;

pub fn lobby_note(host_id: u64, members: &[LobbyMember]) -> String {
    let ids: Vec<u64> = members.iter().map(|m| m.user_id).collect();
    format!(
        "<@{host_id}> さんが募集中です。\n自分の手札だけ見えない協力カードゲームです（{MIN_PLAYERS}〜{MAX_PLAYERS}名）。\n{}\n参加者（{}名）: {}",
        recruit_join_prompt(RECRUIT_SECONDS as i64),
        members.len(),
        mentions(&ids)
    )
}

/// カードの実物表示。
fn card_text(card: &Card) -> String {
    format!("{} {}", card.color.emoji(), card.number)
}

/// 知識表示（ヒントで判明した部分だけを見せる）。
pub fn knowledge_text(knowledge: &Knowledge) -> String {
    let color = knowledge
        .color
        .map(|c| format!("{} {}", c.emoji(), c.label()))
        .unwrap_or_else(|| "？色".to_string());
    let number = knowledge
        .number
        .map(|n| n.to_string())
        .unwrap_or_else(|| "？".to_string());
    format!("{color} {number}")
}

/// 状態本文。
pub fn status_text(game: &HanabiGame, note: &str) -> String {
    let piles: Vec<String> = Color::ALL
        .iter()
        .enumerate()
        .map(|(i, color)| format!("{}:{}", color.emoji(), game.piles[i]))
        .collect();
    let mut lines = vec![
        format!("花火: {}", piles.join(" ")),
        format!(
            "ヒント: {}／ 導火線: {}／ 山札: {}枚／ スコア: {}",
            game.hints,
            game.fuse,
            game.deck.len(),
            game.score()
        ),
    ];
    if let Some(left) = game.final_turns_left {
        lines.push(format!("山札が尽きました（残り{left}手で終了）"));
    }
    let current = game.current();
    for (i, uid) in game.players.iter().enumerate() {
        if *uid == current && !game.finished {
            let hand: Vec<String> = game.knowledge[i].iter().map(knowledge_text).collect();
            lines.push(format!("<@{uid}>（手番）: {}", hand.join(" ／ ")));
        } else {
            let hand: Vec<String> = game.hands[i].iter().map(card_text).collect();
            lines.push(format!("<@{uid}>: {}", hand.join(" ")));
        }
    }
    if !game.finished {
        lines.push(format!(
            "\n<@{current}> さんの番です（{TURN_SECONDS}秒）。出す／捨てる／ヒントから選んでください。"
        ));
    }
    if !note.is_empty() {
        lines.push(note.to_string());
    }
    lines.join("\n")
}

fn panel_embed(game: &HanabiGame, note: &str) -> CreateEmbed {
    CreateEmbed::new()
        .title("花火大会")
        .description(status_text(game, note))
}

fn panel_components(game: &HanabiGame) -> Vec<CreateActionRow> {
    if game.finished {
        return vec![];
    }
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new("hanabi:play")
            .label("カードを出す")
            .style(ButtonStyle::Primary),
        CreateButton::new("hanabi:discard")
            .label("カードを捨てる")
            .style(ButtonStyle::Secondary),
        CreateButton::new("hanabi:hint")
            .label("ヒントを出す")
            .style(ButtonStyle::Success)
            .disabled(game.hints == 0),
    ])]
}

/// 花火大会の募集と対戦を進行します（元: Hanabi.start_recruit）
#[poise::command(slash_command, rename = "hanabi")]
pub async fn hanabi(ctx: Context<'_>) -> Result<(), Error> {
    start_from_hub(ctx).await
}

/// ハブからの開始（スラッシュコマンドと同じ進行）。
pub async fn start_from_hub(ctx: Context<'_>) -> Result<(), Error> {
    let channel_id = ctx.channel_id().get();
    let already_active = {
        let mut active = ctx.data().hanabi_active_channels.lock().unwrap();
        !active.insert(channel_id)
    };
    if already_active {
        ctx.send(
            poise::CreateReply::default()
                .content("このチャンネルでは既に花火大会が進行中です。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let result = run_recruit(ctx).await;
    ctx.data()
        .hanabi_active_channels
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
        "花火大会 参加者募集",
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
                        CreateEmbed::new().title("花火大会 参加者募集").description(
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

async fn run_game(ctx: Context<'_>, players: Vec<u64>, lobby_msg: Message) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let mut rng = rand::rngs::StdRng::from_entropy();
    let mut game = match HanabiGame::new(&players, &mut rng) {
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
                .embed(panel_embed(&game, "カードを配りました。"))
                .components(panel_components(&game)),
        )
        .await?;
    let mut stream = Box::pin(panel.await_component_interactions(&shard).stream());
    let mut note = String::new();
    while !game.finished {
        panel
            .edit(
                http,
                EditMessage::new()
                    .embed(panel_embed(&game, &note))
                    .components(panel_components(&game)),
            )
            .await?;
        let turn = tokio::time::timeout(
            Duration::from_secs(TURN_SECONDS),
            take_turn(ctx, &mut game, &mut stream),
        )
        .await;
        match turn {
            Ok(text) => note = text,
            Err(_) => {
                note = auto_action(&mut game);
            }
        }
    }
    finish(ctx, &game, &mut panel).await
}

/// 時間切れの自動手（Python 版どおり: 捨てる。ヒント満タン時は出す）。
fn auto_action(game: &mut HanabiGame) -> String {
    let current = game.current();
    if game.hints >= MAX_HINTS {
        let result = game.play(current, 0);
        match result.card {
            Some(card) => format!(
                "<@{current}> さんは時間切れのため自動で {} を出しました（{}）。",
                card_text(&card),
                if result.success { "成功" } else { "失敗" }
            ),
            None => String::new(),
        }
    } else {
        let result = game.discard(current, 0);
        match result.card {
            Some(card) => format!(
                "<@{current}> さんは時間切れのため自動で {} を捨てました。",
                card_text(&card)
            ),
            None => String::new(),
        }
    }
}

/// 手番の操作（出す／捨てる／ヒントのいずれかが完了するまで）。
async fn take_turn(
    ctx: Context<'_>,
    game: &mut HanabiGame,
    stream: &mut (impl Stream<Item = ComponentInteraction> + Unpin),
) -> String {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    loop {
        let Some(interaction) = stream.next().await else {
            return String::new();
        };
        let uid = interaction.user.id.get();
        if uid != game.current() {
            let _ = respond_ephemeral(http, &interaction, "あなたの番ではありません。").await;
            continue;
        }
        match interaction.data.custom_id.as_str() {
            "hanabi:play" | "hanabi:discard" => {
                let play = interaction.data.custom_id == "hanabi:play";
                if let Some(text) = card_flow(http, &shard, &interaction, game, play).await {
                    return text;
                }
            }
            "hanabi:hint" => {
                if let Some(text) = hint_flow(http, &shard, &interaction, game).await {
                    return text;
                }
            }
            _ => {}
        }
    }
}

/// 自分の手札（知識表示）から1枚選ぶ ephemeral フロー。
async fn card_flow(
    http: &serenity::Context,
    shard: &serenity::ShardMessenger,
    interaction: &ComponentInteraction,
    game: &mut HanabiGame,
    play: bool,
) -> Option<String> {
    let uid = interaction.user.id.get();
    let p = game.players.iter().position(|u| *u == uid)?;
    let options: Vec<CreateSelectMenuOption> = game.knowledge[p]
        .iter()
        .enumerate()
        .map(|(i, k)| {
            CreateSelectMenuOption::new(
                format!("{}枚目: {}", i + 1, knowledge_text(k)),
                i.to_string(),
            )
        })
        .collect();
    let message = start_ephemeral(
        http,
        interaction,
        if play {
            "出すカードを選んでください（自分の手札はヒントで分かった情報だけ見えます）。"
        } else {
            "捨てるカードを選んでください（ヒントが1つ増えます）。"
        },
        vec![CreateActionRow::SelectMenu(CreateSelectMenu::new(
            "hanabi:card",
            CreateSelectMenuKind::String { options },
        ))],
    )
    .await
    .ok()?;
    let mut stream = Box::pin(
        message
            .await_component_interactions(shard)
            .timeout(Duration::from_secs(EPHEMERAL_SECONDS))
            .stream(),
    );
    while let Some(select) = stream.next().await {
        if select.user.id.get() != uid {
            continue;
        }
        let serenity::ComponentInteractionDataKind::StringSelect { values } = &select.data.kind
        else {
            continue;
        };
        let Some(index) = values.first().and_then(|v| v.parse::<usize>().ok()) else {
            continue;
        };
        let _ = select
            .create_response(
                http,
                CreateInteractionResponse::UpdateMessage(
                    CreateInteractionResponseMessage::new()
                        .content("受け付けました。")
                        .components(vec![]),
                ),
            )
            .await;
        if play {
            let result = game.play(uid, index);
            let card = result.card?;
            return Some(format!(
                "<@{uid}> が {} を出しました（{}）。",
                card_text(&card),
                if result.success {
                    "成功！"
                } else {
                    "失敗… 導火線が減ります"
                }
            ));
        }
        let result = game.discard(uid, index);
        if !result.ok {
            if let Some(reason) = &result.reason {
                let _ = respond_ephemeral(http, &select, reason).await;
            }
            return None;
        }
        let card = result.card?;
        return Some(format!(
            "<@{uid}> が {} を捨てました（ヒント+1）。",
            card_text(&card)
        ));
    }
    None
}

/// ヒントの ephemeral フロー（対象と内容を選んで確定）。
async fn hint_flow(
    http: &serenity::Context,
    shard: &serenity::ShardMessenger,
    interaction: &ComponentInteraction,
    game: &mut HanabiGame,
) -> Option<String> {
    let uid = interaction.user.id.get();
    let targets: Vec<CreateSelectMenuOption> = game
        .players
        .iter()
        .filter(|u| **u != uid)
        .map(|u| CreateSelectMenuOption::new(format!("プレイヤー（{u}）"), u.to_string()))
        .collect();
    let mut hint_options: Vec<CreateSelectMenuOption> = Color::ALL
        .iter()
        .enumerate()
        .map(|(i, c)| CreateSelectMenuOption::new(format!("色: {}", c.label()), format!("c:{i}")))
        .collect();
    hint_options.extend(
        (1..=5).map(|n| CreateSelectMenuOption::new(format!("数字: {n}"), format!("n:{n}"))),
    );
    let message = start_ephemeral(
        http,
        interaction,
        "ヒントの相手と内容を選んで「ヒントを出す」を押してください。",
        vec![
            CreateActionRow::SelectMenu(CreateSelectMenu::new(
                "hanabi:target",
                CreateSelectMenuKind::String { options: targets },
            )),
            CreateActionRow::SelectMenu(CreateSelectMenu::new(
                "hanabi:kind",
                CreateSelectMenuKind::String {
                    options: hint_options,
                },
            )),
            CreateActionRow::Buttons(vec![CreateButton::new("hanabi:confirm")
                .label("ヒントを出す")
                .style(ButtonStyle::Success)]),
        ],
    )
    .await
    .ok()?;
    let mut stream = Box::pin(
        message
            .await_component_interactions(shard)
            .timeout(Duration::from_secs(EPHEMERAL_SECONDS))
            .stream(),
    );
    let mut target: Option<u64> = None;
    let mut hint: Option<Hint> = None;
    while let Some(item) = stream.next().await {
        if item.user.id.get() != uid {
            continue;
        }
        match item.data.custom_id.as_str() {
            "hanabi:target" | "hanabi:kind" => {
                let serenity::ComponentInteractionDataKind::StringSelect { values } =
                    &item.data.kind
                else {
                    continue;
                };
                let Some(value) = values.first() else {
                    continue;
                };
                if item.data.custom_id == "hanabi:target" {
                    target = value.parse::<u64>().ok();
                } else if let Some(idx) = value.strip_prefix("c:") {
                    hint = idx
                        .parse::<usize>()
                        .ok()
                        .map(|i| Hint::Color(Color::ALL[i]));
                } else if let Some(n) = value.strip_prefix("n:") {
                    hint = n.parse::<u8>().ok().map(Hint::Number);
                }
                let _ = item
                    .create_response(
                        http,
                        CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                    )
                    .await;
            }
            "hanabi:confirm" => {
                let (Some(t), Some(h)) = (target, hint.clone()) else {
                    let _ =
                        respond_ephemeral(http, &item, "相手と内容の両方を選んでください。").await;
                    continue;
                };
                let _ = item
                    .create_response(
                        http,
                        CreateInteractionResponse::UpdateMessage(
                            CreateInteractionResponseMessage::new()
                                .content("ヒントを出しました。")
                                .components(vec![]),
                        ),
                    )
                    .await;
                let what = match &h {
                    Hint::Color(c) => format!("色「{}」", c.label()),
                    Hint::Number(n) => format!("数字「{n}」"),
                };
                let result = game.hint(uid, t, h);
                if !result.ok {
                    return None;
                }
                return Some(format!(
                    "<@{uid}> が <@{t}> に {what} のヒントを出しました（{}枚該当）。",
                    result.matched.len()
                ));
            }
            _ => {}
        }
    }
    None
}

async fn finish(ctx: Context<'_>, game: &HanabiGame, panel: &mut Message) -> Result<(), Error> {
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
    let body = match &game.fail_reason {
        Some(reason) => format!("{reason}\n最終スコア: {}点", game.score()),
        None => format!(
            "花火が完成しました！\n最終スコア: {}点{}",
            game.score(),
            if game.score() >= 25 {
                "（満点！）"
            } else {
                ""
            }
        ),
    };
    channel_id
        .send_message(
            http,
            CreateMessage::new().embed(CreateEmbed::new().title("花火大会 終了").description(body)),
        )
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    #[test]
    fn lobby_note_format() {
        let members = vec![LobbyMember {
            user_id: 1,
            name: "host".into(),
        }];
        let note = lobby_note(1, &members);
        assert!(note.contains("協力カードゲームです（2〜5名）"));
    }

    #[test]
    fn knowledge_text_format() {
        let k = Knowledge {
            color: Some(Color::Red),
            number: None,
        };
        assert_eq!(knowledge_text(&k), "🟥 赤 ？");
        let k = Knowledge::default();
        assert_eq!(knowledge_text(&k), "？色 ？");
    }

    #[test]
    fn status_masks_current_hand() {
        let mut rng = rand::rngs::StdRng::seed_from_u64(13);
        let game = HanabiGame::new(&[10, 20], &mut rng).unwrap();
        let text = status_text(&game, "");
        // 手番（10）の手札は知識表示、相手（20）は実物表示になる。
        assert!(text.contains("<@10>（手番）: ？色 ？"));
        assert!(text.contains("<@20>: "));
        assert!(text.contains("ヒント: 8"));
    }

    #[test]
    fn auto_action_plays_when_hints_full() {
        // 初期状態はヒント満タンのため、Python 版どおり自動で「出す」。
        let mut rng = rand::rngs::StdRng::seed_from_u64(13);
        let mut game = HanabiGame::new(&[10, 20], &mut rng).unwrap();
        assert_eq!(game.hints, MAX_HINTS);
        let note = auto_action(&mut game);
        assert!(note.contains("自動で"));
        assert!(note.contains("出しました"));
        assert_eq!(game.current(), 20);
    }
}
