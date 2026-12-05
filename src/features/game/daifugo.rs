//! 大富豪の Discord 配線。
//! 元: core/game/daifugo/cog.py
//!
//! Python 版は /game ハブから `start_recruit(interaction)` が呼ばれ、
//! 募集ロビー（30秒）→ 不足分は Bot（-1/-2）が入って対戦する。
//! ここでは `/daifugo` スラッシュコマンドから同じ進行を行う。
//! Bot の手は Python 版どおり「出せる手の先頭（なければパス）」で、
//! 人の手番が30秒過ぎた場合も Python 版どおり自動で処理する。
//! 手札の選択は本人だけが見える ephemeral セレクトで行う。
//!
//! TODO(未移植への依存):
//! - 場の画像（table_image）は未配線で、場札はテキスト表示。
//! - パネルは Components V2 の代替として Embed＋ボタンで送る。
//! - 再起動復旧（スナップショット）は未配線。

use std::time::Duration;

use poise::futures_util::{Stream, StreamExt};
use poise::serenity_prelude as serenity;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateMessage, CreateSelectMenu,
    CreateSelectMenuKind, CreateSelectMenuOption, EditMessage, Message,
};

use super::lobby::{respond_ephemeral, run_lobby, start_ephemeral, LobbyMember};
use super::mentions;
use crate::features::{Context, Error};
use crate::logic::game::daifugo::{
    card_label, play_label, DaifugoGame, Phase, BOT_IDS, MAX_PLAYERS, MIN_PLAYERS,
};

/// party_ranking のゲーム ID（Python 版 GAME_ID）。
pub const GAME_ID: &str = "daifugo";

/// 募集時間（Python 版 RECRUIT_SECONDS）。
const RECRUIT_SECONDS: u64 = 30;
/// 手番の制限時間（Python 版 TURN_SECONDS）。
const TURN_SECONDS: u64 = 30;
/// Bot の思考時間（Python 版 BOT_SECONDS）。
const BOT_SECONDS: u64 = 1;

pub fn lobby_note(host_id: u64, members: &[LobbyMember], eight_cut: bool, spade3: bool) -> String {
    let ids: Vec<u64> = members.iter().map(|m| m.user_id).collect();
    format!(
        "<@{host_id}> さんが募集中です。\n{RECRUIT_SECONDS}秒で自動開始します（1人から開始でき、{MIN_PLAYERS}人未満のときは Bot が入ります）。\nルール: 8切り {} / スペ3返し {}\n参加者（{}名）: {}",
        if eight_cut { "ON" } else { "OFF" },
        if spade3 { "ON" } else { "OFF" },
        members.len(),
        mentions(&ids)
    )
}

/// 表示名（Bot は Bot1/Bot2、それ以外はメンション）。
fn name_of(uid: i64) -> String {
    if DaifugoGame::is_bot(uid) {
        format!("Bot{}", -uid)
    } else {
        format!("<@{uid}>")
    }
}

/// 場の表示。
pub fn table_text(game: &DaifugoGame) -> String {
    match &game.table {
        Some(cards) => format!("場札: {}", play_label(cards)),
        None => "場札: なし（リード）".to_string(),
    }
}

/// 各プレイヤーの手札枚数。
pub fn counts_text(game: &DaifugoGame) -> String {
    game.players
        .iter()
        .map(|uid| {
            let count = game.hands.get(uid).map(|h| h.len()).unwrap_or(0);
            format!(
                "{}: {}枚{}",
                name_of(*uid),
                count,
                if game.finished.contains(uid) {
                    "（上がり）"
                } else {
                    ""
                }
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// 状態本文。
pub fn status_text(game: &DaifugoGame, note: &str) -> String {
    let mut lines = vec![table_text(game)];
    if game.revolution {
        lines.push("革命中（数字の強さが逆）".to_string());
    }
    lines.push(counts_text(game));
    if game.phase == Phase::Playing {
        if let Some(turn) = game.turn {
            lines.push(format!(
                "\n{} さんの番です（{TURN_SECONDS}秒）。",
                name_of(turn)
            ));
        }
    }
    if !note.is_empty() {
        lines.push(note.to_string());
    }
    lines.join("\n")
}

fn panel_embed(game: &DaifugoGame, note: &str) -> CreateEmbed {
    CreateEmbed::new()
        .title("大富豪")
        .description(status_text(game, note))
}

fn panel_components(game: &DaifugoGame) -> Vec<CreateActionRow> {
    if game.phase != Phase::Playing {
        return vec![];
    }
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new("daifugo:play")
            .label("手札から出す")
            .style(ButtonStyle::Primary),
        CreateButton::new("daifugo:pass")
            .label("パス")
            .style(ButtonStyle::Secondary)
            .disabled(game.table.is_none()),
    ])]
}

/// 大富豪の募集と対戦を進行します（元: Daifugo.start_recruit）
#[poise::command(slash_command, rename = "daifugo")]
pub async fn daifugo(ctx: Context<'_>) -> Result<(), Error> {
    // スラッシュコマンドは Python 版 start_recruit の既定ルールで始める。
    start_from_hub(ctx, true, false).await
}

/// ハブからの開始。ルール選択（8切り／スペ3返し）はハブの詳細画面で
/// 選んだ値がそのまま募集・対局へ反映される（Python 版 start_game の
/// 引数渡しどおり）。
pub async fn start_from_hub(ctx: Context<'_>, eight_cut: bool, spade3: bool) -> Result<(), Error> {
    let channel_id = ctx.channel_id().get();
    let already_active = {
        let mut active = ctx.data().daifugo_active_channels.lock().unwrap();
        !active.insert(channel_id)
    };
    if already_active {
        ctx.send(
            poise::CreateReply::default()
                .content("このチャンネルでは既に大富豪が進行中です。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let result = run_recruit(ctx, eight_cut, spade3).await;
    ctx.data()
        .daifugo_active_channels
        .lock()
        .unwrap()
        .remove(&channel_id);
    result
}

async fn run_recruit(ctx: Context<'_>, eight_cut: bool, spade3: bool) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let guild_id = ctx.guild_id().map(|g| g.get() as i64);
    let host = LobbyMember {
        user_id: ctx.author().id.get(),
        name: ctx.author().name.clone(),
    };
    let host_id = host.user_id;
    let note = move |members: &[LobbyMember]| lobby_note(host_id, members, eight_cut, spade3);
    let no_hook = |_: u64| None;
    let (outcome, lobby_msg) = run_lobby(
        http,
        &shard,
        channel_id,
        host,
        "大富豪 参加者募集",
        &note,
        RECRUIT_SECONDS,
        MAX_PLAYERS,
        &no_hook,
    )
    .await?;
    if outcome.cancelled {
        return Ok(());
    }
    let mut game = DaifugoGame::new(channel_id.get() as i64, guild_id, host_id as i64);
    // ハブで選んだルールを対局へ反映する（Python 版 start_recruit の代入どおり）。
    game.rule_eight_cut = eight_cut;
    game.rule_spade3 = spade3;
    for m in &outcome.members {
        game.players.push(m.user_id as i64);
    }
    // Python 版どおり、MIN_PLAYERS に足りない分は Bot が入る。
    for bot_id in BOT_IDS {
        if game.players.len() >= MIN_PLAYERS {
            break;
        }
        game.players.push(bot_id);
    }
    run_game(ctx, game, lobby_msg).await
}

async fn run_game(
    ctx: Context<'_>,
    mut game: DaifugoGame,
    lobby_msg: Message,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let mut rng = rand::rngs::StdRng::from_entropy();
    game.start(&mut rng);
    let _ = lobby_msg.delete(http).await;
    let mut panel = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(panel_embed(
                    &game,
                    "カードを配りました。ダイヤの3を持っている人からです。",
                ))
                .components(panel_components(&game)),
        )
        .await?;
    let mut stream = Box::pin(panel.await_component_interactions(&shard).stream());
    let mut note = String::new();
    while game.phase == Phase::Playing {
        panel
            .edit(
                http,
                EditMessage::new()
                    .embed(panel_embed(&game, &note))
                    .components(panel_components(&game)),
            )
            .await?;
        let Some(uid) = game.turn else { break };
        if DaifugoGame::is_bot(uid) {
            tokio::time::sleep(Duration::from_secs(BOT_SECONDS)).await;
            note = apply_auto(&mut game, uid, false);
            continue;
        }
        let turn = tokio::time::timeout(
            Duration::from_secs(TURN_SECONDS),
            take_turn(ctx, &mut game, &mut stream),
        )
        .await;
        match turn {
            Ok(text) => note = text,
            Err(_) => {
                // Python 版どおり: 場があればパス、無ければ出せる手の先頭。
                note = apply_auto(&mut game, uid, true);
            }
        }
    }
    finish(ctx, &game, &mut panel).await
}

/// Bot／時間切れの自動手（出せる手の先頭、場があって時間切れなら パス）。
fn apply_auto(game: &mut DaifugoGame, uid: i64, timed_out: bool) -> String {
    let plays = game.legal(uid);
    if timed_out && game.table.is_some() {
        game.pass_turn(uid);
        return format!("{} さんは時間切れのため自動でパス。", name_of(uid));
    }
    match plays.first() {
        Some(play) => {
            let play = play.clone();
            let label = play_label(&play);
            let result = game.play(uid, &play);
            let mut text = if timed_out {
                format!(
                    "{} さんは時間切れのため自動で {label} を出しました。",
                    name_of(uid)
                )
            } else {
                format!("{} が {label} を出しました。", name_of(uid))
            };
            if result == "revolution" {
                text += if game.revolution {
                    " 革命！ 数字の強さが逆になります。"
                } else {
                    " 革命返し！ 強さが元に戻ります。"
                };
            }
            if game.eight_cut {
                text += " 8切り！ 場を流します。";
            }
            text
        }
        None => {
            game.pass_turn(uid);
            format!("{} はパス。", name_of(uid))
        }
    }
}

/// 人の手番（出す or パス）。
async fn take_turn(
    ctx: Context<'_>,
    game: &mut DaifugoGame,
    stream: &mut (impl Stream<Item = ComponentInteraction> + Unpin),
) -> String {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    loop {
        let Some(interaction) = stream.next().await else {
            return String::new();
        };
        let uid = interaction.user.id.get() as i64;
        match interaction.data.custom_id.as_str() {
            "daifugo:pass" => {
                if Some(uid) != game.turn {
                    let _ =
                        respond_ephemeral(http, &interaction, "あなたの番ではありません。").await;
                    continue;
                }
                if game.pass_turn(uid) {
                    let _ = respond_ephemeral(http, &interaction, "パスしました。").await;
                    let mut text = format!("{} さんはパス。", name_of(uid));
                    if game.cleared && game.phase == Phase::Playing {
                        if let Some(turn) = game.turn {
                            text += &format!(
                                " 全員パスしたので場を流します。次は {} さんから。",
                                name_of(turn)
                            );
                        }
                    }
                    return text;
                }
                let _ = respond_ephemeral(http, &interaction, "今はパスできません。").await;
            }
            "daifugo:play" => {
                if Some(uid) != game.turn {
                    let _ =
                        respond_ephemeral(http, &interaction, "あなたの番ではありません。").await;
                    continue;
                }
                if let Some(text) = play_flow(http, &shard, &interaction, game).await {
                    return text;
                }
            }
            _ => {}
        }
    }
}

/// 手札セレクト（ephemeral）で出せる手から選ぶ。
async fn play_flow(
    http: &serenity::Context,
    shard: &serenity::ShardMessenger,
    interaction: &ComponentInteraction,
    game: &mut DaifugoGame,
) -> Option<String> {
    let uid = interaction.user.id.get() as i64;
    let plays = game.legal(uid);
    if plays.is_empty() {
        let _ = respond_ephemeral(
            http,
            interaction,
            "出せる手がありません（パスしてください）。",
        )
        .await;
        return None;
    }
    let options: Vec<CreateSelectMenuOption> = plays
        .iter()
        .take(25)
        .enumerate()
        .map(|(i, play)| CreateSelectMenuOption::new(play_label(play), i.to_string()))
        .collect();
    let hand = game
        .hands
        .get(&uid)
        .map(|h| {
            h.iter()
                .map(|c| card_label(c))
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_default();
    let message = start_ephemeral(
        http,
        interaction,
        &format!("あなたの手札: {hand}\n出す手を選んでください。"),
        vec![CreateActionRow::SelectMenu(CreateSelectMenu::new(
            "daifugo:choice",
            CreateSelectMenuKind::String { options },
        ))],
    )
    .await
    .ok()?;
    let mut stream = Box::pin(
        message
            .await_component_interactions(shard)
            .timeout(Duration::from_secs(TURN_SECONDS))
            .stream(),
    );
    while let Some(select) = stream.next().await {
        if select.user.id.get() as i64 != uid {
            continue;
        }
        let serenity::ComponentInteractionDataKind::StringSelect { values } = &select.data.kind
        else {
            continue;
        };
        let Some(index) = values.first().and_then(|v| v.parse::<usize>().ok()) else {
            continue;
        };
        let Some(play) = plays.get(index).cloned() else {
            continue;
        };
        let label = play_label(&play);
        let _ = select
            .create_response(
                http,
                CreateInteractionResponse::UpdateMessage(
                    CreateInteractionResponseMessage::new()
                        .content(format!("{label} を出しました。"))
                        .components(vec![]),
                ),
            )
            .await;
        let result = game.play(uid, &play);
        let mut text = format!("{} さんが {label} を出しました。", name_of(uid));
        if result == "revolution" {
            text += if game.revolution {
                " 革命！ 数字の強さが逆になります。"
            } else {
                " 革命返し！ 強さが元に戻ります。"
            };
        }
        if game.eight_cut {
            text += &format!(
                " 8切り！ 場を流します。続けて {} さんから出せます。",
                name_of(uid)
            );
        }
        if game.finished.contains(&uid) {
            let pos = game.finished.iter().position(|u| *u == uid).unwrap_or(0) + 1;
            text += &format!(" {} さんが上がりました（{pos}番目）。", name_of(uid));
        }
        return Some(text);
    }
    None
}

async fn finish(ctx: Context<'_>, game: &DaifugoGame, panel: &mut Message) -> Result<(), Error> {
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
    let results = game.results();
    let lines: Vec<String> = results
        .iter()
        .map(|(uid, title)| format!("{title}: {}", name_of(*uid)))
        .collect();
    let mut text = if lines.is_empty() {
        "（なし）".to_string()
    } else {
        lines.join("\n")
    };
    if game.auto_ended {
        text = format!(
            "Bot を除く全員が2回連続でパスしたため、対局を自動終了しました。残り手札の少ない順に順位を付けています。\n{text}"
        );
    }
    // Python 版 finish と同じく、人間2人以上のときだけ大富豪を記録する。
    let humans = game
        .players
        .iter()
        .filter(|p| !DaifugoGame::is_bot(**p))
        .count();
    if humans < 2 {
        text += "\n（人間が2人以上いないゲームはランキングに数えません）";
    } else if let Some((top, _)) = results.first() {
        if !DaifugoGame::is_bot(*top) && *top > 0 {
            let guild_id = ctx.guild_id().map(|g| g.get()).unwrap_or(0);
            super::party::record_wins(ctx.data(), guild_id, GAME_ID, &[*top as u64]);
        }
    }
    channel_id
        .send_message(
            http,
            CreateMessage::new().embed(CreateEmbed::new().title("大富豪 終了").description(text)),
        )
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    fn started_game() -> DaifugoGame {
        let mut rng = rand::rngs::StdRng::seed_from_u64(11);
        let mut game = DaifugoGame::new(1, Some(2), 10);
        game.players = vec![10, 20, -1];
        game.start(&mut rng);
        game
    }

    #[test]
    fn lobby_note_format() {
        let members = vec![LobbyMember {
            user_id: 1,
            name: "host".into(),
        }];
        let note = lobby_note(1, &members, true, false);
        assert!(note.contains("Bot が入ります"));
        assert!(note.contains("ルール: 8切り ON / スペ3返し OFF"));
        assert!(note.contains("参加者（1名）: <@1>"));
        let note = lobby_note(1, &members, false, true);
        assert!(note.contains("ルール: 8切り OFF / スペ3返し ON"));
    }

    #[test]
    fn names_and_counts() {
        let game = started_game();
        assert_eq!(name_of(-1), "Bot1");
        assert_eq!(name_of(-2), "Bot2");
        assert_eq!(name_of(10), "<@10>");
        let counts = counts_text(&game);
        assert!(counts.contains("<@10>: "));
        assert!(counts.contains("Bot1: "));
        // 53枚を3人で配るので合計は53。
        let total: usize = game.hands.values().map(|h| h.len()).sum();
        assert_eq!(total, 53);
    }

    #[test]
    fn status_text_has_table_and_turn() {
        let game = started_game();
        let text = status_text(&game, "");
        assert!(text.contains("場札: なし（リード）"));
        assert!(text.contains("さんの番です（30秒）"));
    }

    #[test]
    fn auto_play_advances() {
        let mut game = started_game();
        let uid = game.turn.unwrap();
        let before = game.hands[&uid].len();
        let text = apply_auto(&mut game, uid, false);
        assert!(text.contains("を出しました"));
        assert!(game.hands[&uid].len() < before || game.finished.contains(&uid));
    }
}
