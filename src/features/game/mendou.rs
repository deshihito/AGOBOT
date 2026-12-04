//! めんどう（嘘つきカード回し）の Discord 配線。
//! 元: core/game/mendou/cog.py
//!
//! Python 版は /game ハブから `start_recruit(interaction)` が呼ばれ、
//! 募集ロビー（60秒）→ チェーン開始者が用事カードを宣言つきで渡し、
//! 受け取った人が「回す」か「引き取る（真偽を当てる）」かを選ぶ。
//! ここでは `/mendou` スラッシュコマンドから同じ進行を行う。
//! 渡す/回す操作は本人だけが見える ephemeral セレクトで行う。
//!
//! TODO(未移植への依存):
//! - パネルは Components V2 の代替として Embed＋ボタンで送る。
//! - 操作が300秒止まったら対局を終了する（配線側の差分）。

use std::collections::HashMap;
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
use crate::logic::game::mendou::{labels, status_text, MendouGame, KINDS, RECRUIT_SECONDS};
use crate::logic::game::mendou::{MAX_PLAYERS, MIN_PLAYERS};
use crate::logic::support::messages::recruit_join_prompt;

use super::lobby::{respond_ephemeral, run_lobby, start_ephemeral, LobbyMember};
use super::mentions;

/// 操作全体の制限時間（配線側。過ぎたら終了）。
const ACTION_SECONDS: u64 = 300;
/// ephemeral 操作の制限時間。
const EPHEMERAL_SECONDS: u64 = 120;

pub fn lobby_note(host_id: u64, members: &[LobbyMember]) -> String {
    let ids: Vec<u64> = members.iter().map(|m| m.user_id).collect();
    format!(
        "<@{host_id}> さんが募集中です。\nめんどうな用事カードを嘘で押し付け合うゲームです（{MIN_PLAYERS}〜{MAX_PLAYERS}名）。\n{}\n参加者（{}名）: {}",
        recruit_join_prompt(RECRUIT_SECONDS as i64),
        members.len(),
        mentions(&ids)
    )
}

fn panel_embed(game: &MendouGame, note: &str) -> CreateEmbed {
    let mut body = status_text(game);
    if !note.is_empty() {
        body += &format!("\n{note}");
    }
    CreateEmbed::new().title("めんどう").description(body)
}

fn panel_components(game: &MendouGame) -> Vec<CreateActionRow> {
    if game.finished() {
        return vec![];
    }
    if game.chain_active() {
        vec![CreateActionRow::Buttons(vec![CreateButton::new(
            "mendou:judge",
        )
        .label("判断する（受け取った人）")
        .style(ButtonStyle::Primary)])]
    } else {
        vec![CreateActionRow::Buttons(vec![CreateButton::new(
            "mendou:start",
        )
        .label("カードを渡す（チェーン開始者）")
        .style(ButtonStyle::Primary)])]
    }
}

/// めんどうの募集と対戦を進行します（元: Mendou.start_recruit）
#[poise::command(slash_command, rename = "mendou")]
pub async fn mendou(ctx: Context<'_>) -> Result<(), Error> {
    start_from_hub(ctx).await
}

/// ハブからの開始（スラッシュコマンドと同じ進行）。
pub async fn start_from_hub(ctx: Context<'_>) -> Result<(), Error> {
    let channel_id = ctx.channel_id().get();
    let already_active = {
        let mut active = ctx.data().mendou_active_channels.lock().unwrap();
        !active.insert(channel_id)
    };
    if already_active {
        ctx.send(
            poise::CreateReply::default()
                .content("このチャンネルでは既にめんどうが進行中です。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let result = run_recruit(ctx).await;
    ctx.data()
        .mendou_active_channels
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
        "めんどう 参加者募集",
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
                        CreateEmbed::new().title("めんどう 参加者募集").description(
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
    let mut game = match MendouGame::new(&players, &mut rng) {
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
                .embed(panel_embed(
                    &game,
                    &format!(
                        "カードを配りました（配布{}枚／除外{}枚）。<@{}> さんからチェーンを始めてください。",
                        game.dealt_total, game.excluded_total, game.starter
                    ),
                ))
                .components(panel_components(&game)),
        )
        .await?;
    let mut stream = Box::pin(panel.await_component_interactions(&shard).stream());
    let mut note = String::new();
    let mut aborted = false;
    while !game.finished() {
        if !game.chain_active() && !game.check_starter_can_play() {
            break;
        }
        panel
            .edit(
                http,
                EditMessage::new()
                    .embed(panel_embed(&game, &note))
                    .components(panel_components(&game)),
            )
            .await?;
        let action = tokio::time::timeout(
            Duration::from_secs(ACTION_SECONDS),
            take_action(ctx, &mut game, &mut stream),
        )
        .await;
        match action {
            Ok(text) => note = text,
            Err(_) => {
                aborted = true;
                break;
            }
        }
    }
    finish(ctx, &game, &mut panel, aborted).await
}

/// パネルのボタンから始まる1アクション（開始 or 判断）。
async fn take_action(
    ctx: Context<'_>,
    game: &mut MendouGame,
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
            "mendou:start" => {
                if game.chain_active() || uid != game.starter {
                    let _ = respond_ephemeral(
                        http,
                        &interaction,
                        "チェーンを始められるのは開始者だけです。",
                    )
                    .await;
                    continue;
                }
                if let Some(note) = start_flow(http, &shard, &interaction, game).await {
                    return note;
                }
            }
            "mendou:judge" => {
                if game.holder != Some(uid) {
                    let _ = respond_ephemeral(
                        http,
                        &interaction,
                        "カードを受け取った人だけが判断できます。",
                    )
                    .await;
                    continue;
                }
                if let Some(note) = judge_flow(http, &shard, &interaction, game).await {
                    return note;
                }
            }
            _ => {}
        }
    }
}

/// セレクト群＋確定ボタンの ephemeral セッション。
/// 戻り値は custom_id → 選択値（確定された場合のみ）。
async fn select_session(
    http: &serenity::Context,
    shard: &serenity::ShardMessenger,
    interaction: &ComponentInteraction,
    content: &str,
    selects: Vec<CreateActionRow>,
    confirm_label: &str,
) -> Option<HashMap<String, String>> {
    let mut rows = selects;
    rows.push(CreateActionRow::Buttons(vec![
        CreateButton::new("mendou:confirm")
            .label(confirm_label)
            .style(ButtonStyle::Success),
        CreateButton::new("mendou:abort")
            .label("やめる")
            .style(ButtonStyle::Secondary),
    ]));
    let message = start_ephemeral(http, interaction, content, rows)
        .await
        .ok()?;
    let uid = interaction.user.id.get();
    let mut chosen: HashMap<String, String> = HashMap::new();
    let mut stream = Box::pin(
        message
            .await_component_interactions(shard)
            .timeout(Duration::from_secs(EPHEMERAL_SECONDS))
            .stream(),
    );
    while let Some(item) = stream.next().await {
        if item.user.id.get() != uid {
            continue;
        }
        match item.data.custom_id.as_str() {
            "mendou:confirm" => {
                let _ = item
                    .create_response(
                        http,
                        CreateInteractionResponse::UpdateMessage(
                            CreateInteractionResponseMessage::new()
                                .content("確定しました。")
                                .components(vec![]),
                        ),
                    )
                    .await;
                return Some(chosen);
            }
            "mendou:abort" => {
                let _ = item
                    .create_response(
                        http,
                        CreateInteractionResponse::UpdateMessage(
                            CreateInteractionResponseMessage::new()
                                .content("やめました。")
                                .components(vec![]),
                        ),
                    )
                    .await;
                return None;
            }
            _ => {
                if let serenity::ComponentInteractionDataKind::StringSelect { values } =
                    &item.data.kind
                {
                    if let Some(v) = values.first() {
                        chosen.insert(item.data.custom_id.clone(), v.clone());
                    }
                    let _ = item
                        .create_response(
                            http,
                            CreateInteractionResponse::Defer(
                                CreateInteractionResponseMessage::new(),
                            ),
                        )
                        .await;
                }
            }
        }
    }
    None
}

fn kind_select(id: &str, kinds: &[String]) -> CreateActionRow {
    let options: Vec<CreateSelectMenuOption> = kinds
        .iter()
        .map(|k| CreateSelectMenuOption::new(k.clone(), k.clone()))
        .collect();
    CreateActionRow::SelectMenu(CreateSelectMenu::new(
        id,
        CreateSelectMenuKind::String { options },
    ))
}

fn target_select(id: &str, targets: &[i64], names: &HashMap<i64, String>) -> CreateActionRow {
    // セレクトのラベルにはメンションが使えないため「プレイヤーN（ID）」で示す。
    let options: Vec<CreateSelectMenuOption> = targets
        .iter()
        .map(|t| {
            let label = names
                .get(t)
                .cloned()
                .unwrap_or_else(|| format!("プレイヤー（{t}）"));
            CreateSelectMenuOption::new(label, t.to_string())
        })
        .collect();
    CreateActionRow::SelectMenu(CreateSelectMenu::new(
        id,
        CreateSelectMenuKind::String { options },
    ))
}

/// セレクト用ラベル（プレイヤーN＋ID）。
fn select_names(game: &MendouGame) -> HashMap<i64, String> {
    labels(game)
        .into_iter()
        .map(|(uid, label)| (uid, format!("{label}（{uid}）")))
        .collect()
}

/// チェーン開始の ephemeral フロー（種類・渡す相手・宣言を選ぶ）。
async fn start_flow(
    http: &serenity::Context,
    shard: &serenity::ShardMessenger,
    interaction: &ComponentInteraction,
    game: &mut MendouGame,
) -> Option<String> {
    let uid = interaction.user.id.get() as i64;
    let names = select_names(game);
    let hand_kinds: Vec<String> = game
        .hands
        .get(&uid)
        .map(|h| {
            let mut kinds: Vec<String> = h.keys().cloned().collect();
            kinds.sort();
            kinds
        })
        .unwrap_or_default();
    if hand_kinds.is_empty() {
        let _ = respond_ephemeral(http, interaction, "手札がありません。").await;
        return None;
    }
    let targets: Vec<i64> = game.players.iter().copied().filter(|p| *p != uid).collect();
    let chosen = select_session(
        http,
        shard,
        interaction,
        "渡すカードの種類・相手・宣言を選んで「渡す」を押してください（宣言は嘘でも構いません）。",
        vec![
            kind_select("mendou:kind", &hand_kinds),
            target_select("mendou:target", &targets, &names),
            kind_select(
                "mendou:decl",
                &KINDS.iter().map(|k| k.to_string()).collect::<Vec<_>>(),
            ),
        ],
        "渡す",
    )
    .await?;
    let kind = chosen.get("mendou:kind")?;
    let target: i64 = chosen.get("mendou:target")?.parse().ok()?;
    let decl = chosen.get("mendou:decl")?;
    if game.start_chain(uid, kind, target, decl) {
        Some(format!(
            "<@{uid}> が <@{target}> に「{decl}」と宣言してカードを渡しました。"
        ))
    } else {
        None
    }
}

/// 判断の ephemeral フロー（見る／回す／引き取る）。
async fn judge_flow(
    http: &serenity::Context,
    shard: &serenity::ShardMessenger,
    interaction: &ComponentInteraction,
    game: &mut MendouGame,
) -> Option<String> {
    let uid = interaction.user.id.get() as i64;
    let names = select_names(game);
    let declaration = game.declaration.clone().unwrap_or_default();
    let passer = game.passer.unwrap_or(0);
    let message = start_ephemeral(
        http,
        interaction,
        &format!(
            "<@{passer}> から「{declaration}」と宣言されたカードを受け取っています。どうしますか？"
        ),
        vec![CreateActionRow::Buttons(vec![
            CreateButton::new("mendou:peek")
                .label("中身を見る")
                .style(ButtonStyle::Secondary),
            CreateButton::new("mendou:passon")
                .label("別の人に回す")
                .style(ButtonStyle::Primary),
            CreateButton::new("mendou:accept_true")
                .label("引き取る（宣言は本当）")
                .style(ButtonStyle::Success),
            CreateButton::new("mendou:accept_false")
                .label("引き取る（宣言は嘘）")
                .style(ButtonStyle::Danger),
        ])],
    )
    .await
    .ok()?;
    let mut stream = Box::pin(
        message
            .await_component_interactions(shard)
            .timeout(Duration::from_secs(EPHEMERAL_SECONDS))
            .stream(),
    );
    while let Some(item) = stream.next().await {
        if item.user.id.get() as i64 != uid {
            continue;
        }
        match item.data.custom_id.as_str() {
            "mendou:peek" => {
                let card = game.peek(uid).unwrap_or("？").to_string();
                let _ = item
                    .create_response(
                        http,
                        CreateInteractionResponse::UpdateMessage(
                            CreateInteractionResponseMessage::new()
                                .content(format!(
                                    "中身は「{card}」でした（宣言は「{declaration}」）。どうしますか？"
                                ))
                                .components(vec![CreateActionRow::Buttons(vec![
                                    CreateButton::new("mendou:passon")
                                        .label("別の人に回す")
                                        .style(ButtonStyle::Primary),
                                    CreateButton::new("mendou:accept_true")
                                        .label("引き取る（宣言は本当）")
                                        .style(ButtonStyle::Success),
                                    CreateButton::new("mendou:accept_false")
                                        .label("引き取る（宣言は嘘）")
                                        .style(ButtonStyle::Danger),
                                ])]),
                        ),
                    )
                    .await;
            }
            "mendou:passon" => {
                if game.must_accept() {
                    let _ = respond_ephemeral(
                        http,
                        &item,
                        "回せる相手が残っていないので、引き取るしかありません。",
                    )
                    .await;
                    continue;
                }
                let targets = game.pass_targets(uid);
                let Some(chosen) = select_session(
                    http,
                    shard,
                    &item,
                    "回す相手と宣言を選んで「回す」を押してください。",
                    vec![
                        target_select("mendou:target", &targets, &names),
                        kind_select(
                            "mendou:decl",
                            &KINDS.iter().map(|k| k.to_string()).collect::<Vec<_>>(),
                        ),
                    ],
                    "回す",
                )
                .await
                else {
                    continue;
                };
                let target: i64 = match chosen.get("mendou:target").and_then(|v| v.parse().ok()) {
                    Some(t) => t,
                    None => continue,
                };
                let Some(decl) = chosen.get("mendou:decl") else {
                    continue;
                };
                if game.pass_on(uid, target, decl) {
                    return Some(format!(
                        "<@{uid}> が <@{target}> に「{decl}」と宣言してカードを回しました。"
                    ));
                }
            }
            "mendou:accept_true" | "mendou:accept_false" => {
                let guess_true = item.data.custom_id == "mendou:accept_true";
                let _ = item
                    .create_response(
                        http,
                        CreateInteractionResponse::UpdateMessage(
                            CreateInteractionResponseMessage::new()
                                .content("引き取りました。")
                                .components(vec![]),
                        ),
                    )
                    .await;
                if let Some(result) = game.accept(uid, guess_true) {
                    return Some(accept_note(game, &result));
                }
                return None;
            }
            _ => {}
        }
    }
    None
}

/// accept 結果の文面。
pub fn accept_note(game: &MendouGame, result: &crate::logic::game::mendou::AcceptResult) -> String {
    let front = game.front_total(result.taker);
    format!(
        "カードは「{}」（宣言「{}」は{}）。{}当てて、<@{}> が引き取りました（場に{}枚）。",
        result.card,
        result.declaration,
        if result.truth { "本当" } else { "嘘" },
        if result.guessed_right {
            "見事"
        } else {
            "外して"
        },
        result.taker,
        front
    )
}

async fn finish(
    ctx: Context<'_>,
    game: &MendouGame,
    panel: &mut Message,
    aborted: bool,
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
    let body = if aborted {
        "操作が止まったため、対局を終了しました。".to_string()
    } else if let Some(loser) = game.loser {
        let winners: Vec<String> = game.winners().iter().map(|u| format!("<@{u}>")).collect();
        format!(
            "<@{loser}> さんが同じ用事を4枚集めてしまいました。\n🏆 勝者: {}",
            winners.join("、")
        )
    } else {
        "対局が終了しました。".to_string()
    };
    channel_id
        .send_message(
            http,
            CreateMessage::new().embed(CreateEmbed::new().title("めんどう 終了").description(body)),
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
        assert!(note.contains("嘘で押し付け合うゲームです（2〜6名）"));
        assert!(note.contains("参加者（1名）: <@1>"));
    }

    #[test]
    fn accept_note_format() {
        let mut rng = rand::rngs::StdRng::seed_from_u64(3);
        let mut game = MendouGame::new(&[10, 20], &mut rng).unwrap();
        // 開始者が持っている種類でチェーンを始める。
        let kind = game.hands[&10].keys().next().unwrap().clone();
        assert!(game.start_chain(10, &kind, 20, &kind));
        let result = game.accept(20, true).unwrap();
        let note = accept_note(&game, &result);
        assert!(note.contains("本当"));
        assert!(note.contains("見事"));
        assert!(note.contains("<@10> が引き取りました"));
    }

    #[test]
    fn panel_components_switch_by_chain() {
        let mut rng = rand::rngs::StdRng::seed_from_u64(3);
        let game = MendouGame::new(&[10, 20], &mut rng).unwrap();
        assert_eq!(panel_components(&game).len(), 1);
    }
}
