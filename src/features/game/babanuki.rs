//! ババ抜きの Discord 配線。
//! 元: core/game/babanuki/cog.py
//!
//! Python 版は /game ハブから `start_recruit(interaction)` が呼ばれ、
//! 募集ロビー（30秒）→ 相手の手札から1枚引く操作を繰り返す。
//! ここでは `/babanuki` スラッシュコマンドから同じ進行を行う。
//! 1人だけのときは Python 版どおり Bot（BOT_ID）が参加する。
//!
//! TODO(未移植への依存):
//! - パネルは Components V2 の代替として Embed＋セレクトで送る。
//! - 手札・背向きカードの画像（hand_file / backs_file）は未配線で、
//!   手札は本人の ephemeral テキスト、位置はセレクトで代替する。
//! - 時間切れの代打ちは Python 版どおり d1（autoplay）に委ね、
//!   オフ・不発のときはランダム引きに倒れる。

use std::collections::HashMap;
use std::time::Duration;

use poise::futures_util::{Stream, StreamExt};
use poise::serenity_prelude as serenity;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use serenity::{
    ComponentInteraction, CreateActionRow, CreateEmbed, CreateMessage, CreateSelectMenu,
    CreateSelectMenuKind, CreateSelectMenuOption, EditMessage, Message,
};

use crate::features::{Context, Error};
use crate::logic::game::babanuki::{BabanukiGame, Phase, BOT_ID, MAX_PLAYERS, MIN_PLAYERS};
use crate::logic::support::messages::recruit_join_prompt;

use super::lobby::{respond_ephemeral, run_lobby, LobbyMember};
use super::mentions;

/// 募集時間（Python 版 RECRUIT_SECONDS）。
const RECRUIT_SECONDS: u64 = 30;
/// 人の手番の制限時間（Python 版 TURN_SECONDS。過ぎたら代打ち）。
const TURN_SECONDS: u64 = 30;
/// 引く位置セレクトの1ページ件数（Discord のセレクト上限）。
const DRAW_PAGE: usize = 25;

/// party_ranking のゲーム ID（Python 版 GAME_ID）。
pub const GAME_ID: &str = "babanuki";

pub fn lobby_note(host_id: u64, members: &[LobbyMember]) -> String {
    let ids: Vec<u64> = members.iter().map(|m| m.user_id).collect();
    format!(
        "<@{host_id}> さんが募集中です。\n{}\n参加者（{}名）: {}",
        recruit_join_prompt(RECRUIT_SECONDS as i64),
        members.len(),
        mentions(&ids)
    )
}

/// 表示名（Bot は "Bot"、それ以外はメンション）。
fn name_of(uid: u64) -> String {
    if uid == BOT_ID {
        "Bot".to_string()
    } else {
        format!("<@{uid}>")
    }
}

/// 状態本文（各プレイヤーの手札枚数と手番）。
pub fn status_text(game: &BabanukiGame, note: &str) -> String {
    let mut lines: Vec<String> = game
        .players
        .iter()
        .map(|uid| {
            let count = game.hands.get(uid).map(|h| h.len()).unwrap_or(0);
            if game.finished.contains(uid) {
                format!("{}: 上がり", name_of(*uid))
            } else {
                format!("{}: {}枚", name_of(*uid), count)
            }
        })
        .collect();
    if game.phase == Phase::Playing {
        if let Some(current) = game.current() {
            lines.push(format!("\n{} さんの番です。", name_of(current)));
        }
    }
    if !note.is_empty() {
        lines.push(note.to_string());
    }
    lines.join("\n")
}

fn panel_embed(game: &BabanukiGame, note: &str) -> CreateEmbed {
    CreateEmbed::new()
        .title("ババ抜き")
        .description(status_text(game, note))
}

/// 引く位置のセレクト（相手の手札は裏向きなので位置だけを示す）。
/// 手札が25枚を超える場合はページ送りボタンで全位置を選べるようにする
/// （Python 版は位置ごとのボタンで全位置を出す）。
fn draw_components(game: &BabanukiGame) -> Vec<CreateActionRow> {
    draw_components_page(game, 0)
}

fn draw_components_page(game: &BabanukiGame, page: usize) -> Vec<CreateActionRow> {
    if game.phase != Phase::Playing {
        return vec![];
    }
    let Some(current) = game.current() else {
        return vec![];
    };
    let Some(target) = game.target_of(current) else {
        return vec![];
    };
    let count = game.hands.get(&target).map(|h| h.len()).unwrap_or(0);
    let pages = count.div_ceil(DRAW_PAGE).max(1);
    let page = page.min(pages - 1);
    let start = page * DRAW_PAGE;
    let options: Vec<CreateSelectMenuOption> = (start..count.min(start + DRAW_PAGE))
        .map(|i| CreateSelectMenuOption::new(format!("{}枚目", i + 1), i.to_string()))
        .collect();
    if options.is_empty() {
        return vec![];
    }
    let mut rows = vec![CreateActionRow::SelectMenu(
        CreateSelectMenu::new("babanuki:draw", CreateSelectMenuKind::String { options })
            .placeholder(format!("{} の手札から引く位置を選ぶ", name_of(target))),
    )];
    if pages > 1 {
        rows.push(CreateActionRow::Buttons(vec![
            serenity::CreateButton::new("babanuki:draw_prev")
                .label("◀ 前の25枚")
                .style(serenity::ButtonStyle::Secondary)
                .disabled(page == 0),
            serenity::CreateButton::new("babanuki:draw_next")
                .label("次の25枚 ▶")
                .style(serenity::ButtonStyle::Secondary)
                .disabled(page + 1 >= pages),
        ]));
    }
    rows
}

/// ババ抜きの募集と対戦を進行します（元: Babanuki.start_recruit）
#[poise::command(slash_command, rename = "babanuki")]
pub async fn babanuki(ctx: Context<'_>) -> Result<(), Error> {
    start_from_hub(ctx).await
}

/// ハブからの開始（スラッシュコマンドと同じ進行）。
pub async fn start_from_hub(ctx: Context<'_>) -> Result<(), Error> {
    let channel_id = ctx.channel_id().get();
    let already_active = {
        let mut active = ctx.data().babanuki_active_channels.lock().unwrap();
        !active.insert(channel_id)
    };
    if already_active {
        ctx.send(
            poise::CreateReply::default()
                .content("このチャンネルでは既にババ抜きが進行中です。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let result = run_recruit(ctx).await;
    ctx.data()
        .babanuki_active_channels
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
    let (outcome, lobby_msg) = run_lobby(
        http,
        &shard,
        channel_id,
        host,
        "ババ抜き 参加者募集",
        &note,
        RECRUIT_SECONDS,
        MAX_PLAYERS,
        &no_hook,
    )
    .await?;
    if outcome.cancelled {
        return Ok(());
    }
    let mut players: Vec<u64> = outcome.members.iter().map(|m| m.user_id).collect();
    // 代打ちの通知は表示名で出すため、参加者の表示名を控える。
    let mut names: HashMap<u64, String> = outcome
        .members
        .iter()
        .map(|m| (m.user_id, m.name.clone()))
        .collect();
    if players.len() < MIN_PLAYERS {
        // Python 版どおり、1人なら Bot が入る。
        players.push(BOT_ID);
        names.insert(BOT_ID, "Bot".to_string());
    }
    run_game(ctx, guild_id, players, names, lobby_msg).await
}

async fn run_game(
    ctx: Context<'_>,
    guild_id: u64,
    players: Vec<u64>,
    names: HashMap<u64, String>,
    lobby_msg: Message,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let mut rng = StdRng::from_entropy();
    let mut game = BabanukiGame::new(channel_id.get(), guild_id, players[0]);
    for p in &players {
        game.add_player(*p);
    }
    game.start(&mut rng);
    let _ = lobby_msg.delete(http).await;
    let mut panel = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(panel_embed(
                    &game,
                    "カードを配り、そろったペアを捨てました。",
                ))
                .components(draw_components(&game)),
        )
        .await?;
    let mut stream = Box::pin(panel.await_component_interactions(&shard).stream());
    let mut note: String;
    while game.phase == Phase::Playing {
        let Some(current) = game.current() else { break };
        if current == BOT_ID {
            tokio::time::sleep(Duration::from_secs(1)).await;
            note = bot_draw(&mut game, &mut rng);
        } else {
            let turn = tokio::time::timeout(
                Duration::from_secs(TURN_SECONDS),
                take_turn(ctx, &mut game, &mut stream, &mut rng),
            )
            .await;
            match turn {
                Ok(text) => note = text,
                Err(_) => {
                    // 時間切れは代打ち（Python 版 idle_turn: autoplay に
                    // 委ね、オフ・不発ならランダムな位置を引く）。
                    note = idle_turn(ctx, &mut game, &mut rng, current, &names).await;
                }
            }
        }
        panel
            .edit(
                http,
                EditMessage::new()
                    .embed(panel_embed(&game, &note))
                    .components(draw_components(&game)),
            )
            .await?;
    }
    finish(ctx, &game, &mut panel).await
}

/// Bot の手番（ランダムな位置を引く）。
fn bot_draw(game: &mut BabanukiGame, rng: &mut StdRng) -> String {
    let current = game.current().unwrap_or(BOT_ID);
    random_draw(game, rng, current, "")
}

/// 時間切れの代打ち（Python 版 idle_turn）。d1（autoplay）が有効なら
/// 引く位置を選ばせ、その通知文で引く。オフ・不発・不正な手なら
/// ランダムな位置を引く（Python 版のフォールバック文面どおり）。
async fn idle_turn(
    ctx: Context<'_>,
    game: &mut BabanukiGame,
    rng: &mut StdRng,
    uid: u64,
    names: &HashMap<u64, String>,
) -> String {
    let Some(target) = game.target_of(uid) else {
        return String::new();
    };
    let count = game.hands.get(&target).map(|h| h.len()).unwrap_or(0);
    if count == 0 {
        return String::new();
    }
    let display = names.get(&uid).cloned().unwrap_or_else(|| name_of(uid));
    let mut chosen: Option<usize> = None;
    let mut prefix = String::new();
    {
        let hand: Vec<String> = game.hands.get(&uid).cloned().unwrap_or_default();
        let state = serde_json::json!({
            "game": "ババ抜き",
            "my_hand": hand,
            "target_cards": count,
        });
        let legal: Vec<String> = (1..=count).map(|i| i.to_string()).collect();
        let describe = |a: &str| format!("{a}番目のカードを引きま");
        if let Some((action, notice)) = crate::features::game::jinrou::autoplay::take_idle_turn(
            ctx.data(),
            game.guild_id,
            &display,
            &state,
            &legal,
            "ババ抜きで、相手の手札から引く位置の番号を 1 つ選んでください",
            &describe,
            None,
        )
        .await
        {
            if let Ok(pos) = action.parse::<usize>() {
                if (1..=count).contains(&pos) {
                    chosen = Some(pos - 1);
                    prefix = format!("{notice}\n");
                }
            }
        }
    }
    let pos = match chosen {
        Some(pos) => pos,
        None => {
            let pos = rng.gen_range(0..count);
            prefix = format!(
                "{display}さんが時間切れのため、ランダムに{}番目のカードを引きました\n",
                pos + 1
            );
            pos
        }
    };
    let (card, pairs) = game.draw(uid, pos, rng);
    draw_note(game, uid, target, &card, &pairs, &prefix, uid == BOT_ID)
}

/// ランダムな位置を引いて結果文を返す。
fn random_draw(game: &mut BabanukiGame, rng: &mut StdRng, uid: u64, prefix: &str) -> String {
    let Some(target) = game.target_of(uid) else {
        return prefix.to_string();
    };
    let count = game.hands.get(&target).map(|h| h.len()).unwrap_or(0);
    if count == 0 {
        return prefix.to_string();
    }
    let pos = rng.gen_range(0..count);
    let (card, pairs) = game.draw(uid, pos, rng);
    draw_note(game, uid, target, &card, &pairs, prefix, uid == BOT_ID)
}

/// 引いた結果の文面（引いたカード自体は本人にだけ見せるため、ここには出さない）。
pub fn draw_note(
    game: &BabanukiGame,
    uid: u64,
    target: u64,
    _card: &str,
    pairs: &[(String, String)],
    prefix: &str,
    is_bot: bool,
) -> String {
    let mut text = format!(
        "{}{} が {} の手札から1枚引きました。",
        prefix,
        name_of(uid),
        name_of(target)
    );
    if !pairs.is_empty() {
        text += &format!(" ペアがそろって{}組捨てました。", pairs.len());
    }
    if game.finished.contains(&uid) && !is_bot {
        text += " 上がりです！";
    }
    if game.finished.contains(&target) {
        text += &format!(" {} さんは上がりです！", name_of(target));
    }
    text
}

/// 人の手番（セレクトで位置を選ぶまで）。
async fn take_turn(
    ctx: Context<'_>,
    game: &mut BabanukiGame,
    stream: &mut (impl Stream<Item = ComponentInteraction> + Unpin),
    rng: &mut StdRng,
) -> String {
    let http = ctx.serenity_context();
    let mut page = 0usize;
    loop {
        let Some(interaction) = stream.next().await else {
            return String::new();
        };
        let uid = interaction.user.id.get();
        if interaction.data.custom_id == "babanuki:draw_prev"
            || interaction.data.custom_id == "babanuki:draw_next"
        {
            if Some(uid) != game.current() {
                let _ = respond_ephemeral(http, &interaction, "あなたの番ではありません。").await;
                continue;
            }
            if interaction.data.custom_id == "babanuki:draw_prev" {
                page = page.saturating_sub(1);
            } else {
                page += 1;
            }
            let _ = interaction
                .create_response(
                    http,
                    serenity::CreateInteractionResponse::UpdateMessage(
                        serenity::CreateInteractionResponseMessage::new()
                            .embed(panel_embed(game, ""))
                            .components(draw_components_page(game, page)),
                    ),
                )
                .await;
            continue;
        }
        if interaction.data.custom_id != "babanuki:draw" {
            continue;
        }
        if Some(uid) != game.current() {
            let _ = respond_ephemeral(http, &interaction, "あなたの番ではありません。").await;
            continue;
        }
        let serenity::ComponentInteractionDataKind::StringSelect { values } =
            &interaction.data.kind
        else {
            continue;
        };
        let Some(pos) = values.first().and_then(|v| v.parse::<usize>().ok()) else {
            continue;
        };
        let target = game.target_of(uid).unwrap_or(0);
        let (card, pairs) = game.draw(uid, pos, rng);
        let _ = interaction
            .create_response(
                http,
                serenity::CreateInteractionResponse::UpdateMessage(
                    serenity::CreateInteractionResponseMessage::new()
                        .embed(panel_embed(game, ""))
                        .components(draw_components(game)),
                ),
            )
            .await;
        let _ = interaction
            .create_followup(
                http,
                serenity::CreateInteractionResponseFollowup::new()
                    .content(format!("引いたカード: {card}"))
                    .ephemeral(true),
            )
            .await;
        return draw_note(game, uid, target, &card, &pairs, "", false);
    }
}

async fn finish(ctx: Context<'_>, game: &BabanukiGame, panel: &mut Message) -> Result<(), Error> {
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
    // Python 版 finish の文面: 勝者行＋ジョーカー行＋Bot 注記＋上がった順。
    let winner = game.finished.first().copied();
    let mut text = match winner {
        Some(w) => format!("勝者: {}", name_of(w)),
        None => "勝者なし".to_string(),
    };
    if let Some(loser) = game.loser {
        text += &format!(
            "\n最後にジョーカーを持っていたのは {} さんでした。",
            name_of(loser)
        );
    }
    if game.players.contains(&BOT_ID) {
        text += "\n（Bot戦はランキングに数えません）";
    }
    let order: Vec<String> = game
        .finished
        .iter()
        .enumerate()
        .map(|(i, uid)| format!("{}. {}", i + 1, name_of(*uid)))
        .collect();
    let order_text = if order.is_empty() {
        "（なし）".to_string()
    } else {
        order.join("\n")
    };
    text += &format!("\n\n## 上がった順\n{order_text}");
    channel_id
        .send_message(
            http,
            CreateMessage::new().embed(CreateEmbed::new().title("ババ抜き 終了").description(text)),
        )
        .await?;
    // Python 版 finish と同じく、人間2人以上のときだけ勝者を記録する。
    let humans = game.players.iter().filter(|p| **p != BOT_ID).count();
    if humans >= 2 {
        if let Some(w) = winner {
            if w != BOT_ID {
                super::party::record_wins(ctx.data(), game.guild_id, GAME_ID, &[w]);
            }
        }
    }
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
        assert!(note.contains("<@1> さんが募集中です。"));
        assert!(note.contains("参加者（1名）: <@1>"));
    }

    #[test]
    fn status_and_draw_note() {
        let mut rng = StdRng::seed_from_u64(5);
        let mut game = BabanukiGame::new(1, 2, 10);
        game.add_player(10);
        game.add_player(20);
        game.start(&mut rng);
        let text = status_text(&game, "");
        assert!(text.contains("<@10>: "));
        assert!(text.contains("さんの番です"));
        let note = draw_note(&game, 10, 20, "S5", &[], "", false);
        assert!(note.contains("<@10> が <@20> の手札から1枚引きました"));
        let note = draw_note(
            &game,
            10,
            20,
            "S5",
            &[("S5".to_string(), "D5".to_string())],
            "",
            false,
        );
        assert!(note.contains("ペアがそろって1組捨てました"));
    }

    #[test]
    fn bot_name() {
        assert_eq!(name_of(BOT_ID), "Bot");
        assert_eq!(name_of(42), "<@42>");
    }
}
