//! ダウトの Discord 配線。
//! 元: core/game/doubt/cog.py
//!
//! Python 版は /game ハブから `start_recruit(interaction)` が呼ばれ、
//! 募集（60秒）→ 宣言してカードを出す → 5秒のダウト受付、を繰り返す。
//! ここでは `/doubt` スラッシュコマンドから同じ進行を行う。
//! 手札の選択は本人だけが見える ephemeral セレクトで行う。
//!
//! TODO(未移植への依存):
//! - パネルは Components V2 の代替として Embed＋ボタンで送る。
//! - 場の山の画像（doubt_field.png）は未配線で、場の枚数はテキスト表示。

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
use crate::logic::game::doubt::{DoubtEngine, DoubtOutcome};
use crate::logic::support::messages::recruit_join_prompt;

use super::lobby::{respond_ephemeral, run_lobby, start_ephemeral, LobbyMember};
use super::mentions;
use super::party::record_wins;

/// party_ranking のゲーム ID（Python 版 party_ranking.register("doubt")）。
pub const GAME_ID: &str = "doubt";

/// 募集時間（Python 版の募集ポーリング 60 秒）。
const RECRUIT_SECONDS: u64 = 60;
/// 最少人数（Python 版 min_players=3）。
const MIN_PLAYERS: usize = 3;
/// 参加上限（Python 版 max_players=99）。
const MAX_PLAYERS: usize = 99;
/// ダウト受付時間（Python 版 5 秒）。
const DOUBT_WINDOW_SECONDS: u64 = 5;
/// 手札セレクト1行あたりの件数（Python 版 SELECT_LIMIT=25）。
const SELECT_LIMIT: usize = 25;
/// 手札セレクトの行数上限（Python 版は最大5行=125枚まで）。
const SELECT_ROWS: usize = 5;
/// 手札セレクトの表示期限（Python 版 CardSelectView の timeout=180 秒）。
const CARD_SELECT_SECONDS: u64 = 180;

pub fn lobby_note(host_id: u64, members: &[LobbyMember]) -> String {
    let ids: Vec<u64> = members.iter().map(|m| m.user_id).collect();
    format!(
        "<@{host_id}> さんが募集中です。\n{}\n参加者（{}名）: {}",
        recruit_join_prompt(RECRUIT_SECONDS as i64),
        members.len(),
        mentions(&ids)
    )
}

/// 状態本文（場の枚数・各プレイヤーの手札枚数・手番）。
pub fn status_text(engine: &DoubtEngine, note: &str) -> String {
    let mut lines: Vec<String> = engine
        .players
        .iter()
        .map(|uid| {
            let count = engine.hands.get(uid).map(|h| h.len()).unwrap_or(0);
            format!("<@{uid}>: {}枚", count)
        })
        .collect();
    lines.push(format!("\n場のカード: {}枚", engine.field.len()));
    if engine.is_accepting_doubt {
        lines.push(format!(
            "<@{}> が「**{}**」を宣言してカードを置きました。{}秒間ダウト受付中。",
            engine.last_player_id.unwrap_or(0),
            engine.last_claimed_num.unwrap_or(0),
            DOUBT_WINDOW_SECONDS
        ));
    } else {
        lines.push(format!(
            "<@{}> さんの番です。「**{}**」のカードを出してください（パスもできます）。",
            engine.current_player_id(),
            engine.next_required_num
        ));
    }
    if !note.is_empty() {
        lines.push(note.to_string());
    }
    lines.join("\n")
}

fn panel_embed(engine: &DoubtEngine, note: &str) -> CreateEmbed {
    CreateEmbed::new()
        .title("ダウト")
        .description(status_text(engine, note))
}

fn panel_components(engine: &DoubtEngine) -> Vec<CreateActionRow> {
    if engine.is_accepting_doubt {
        vec![CreateActionRow::Buttons(vec![CreateButton::new(
            "doubt:doubt",
        )
        .label("ダウト！")
        .style(ButtonStyle::Danger)])]
    } else {
        vec![CreateActionRow::Buttons(vec![
            CreateButton::new("doubt:play")
                .label("カードを出す")
                .style(ButtonStyle::Primary),
            CreateButton::new("doubt:pass")
                .label("パス")
                .style(ButtonStyle::Secondary),
        ])]
    }
}

/// ダウトの募集と対戦を進行します（元: Doubt.start_recruit）
#[poise::command(slash_command, rename = "doubt")]
pub async fn doubt(ctx: Context<'_>) -> Result<(), Error> {
    start_from_hub(ctx).await
}

/// ハブからの開始（スラッシュコマンドと同じ進行）。
pub async fn start_from_hub(ctx: Context<'_>) -> Result<(), Error> {
    let channel_id = ctx.channel_id().get();
    let already_active = {
        let mut active = ctx.data().doubt_active_channels.lock().unwrap();
        !active.insert(channel_id)
    };
    if already_active {
        ctx.send(
            poise::CreateReply::default()
                .content("このチャンネルでは既にダウトが進行中です。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let result = run_recruit(ctx).await;
    ctx.data()
        .doubt_active_channels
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
        "ダウト参加者募集",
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
                        CreateEmbed::new().title("ダウト参加者募集").description(
                            "参加人数が足りなかったため（最低3人）、募集を終了しました。",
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
    let mut engine = DoubtEngine::new(&players, &mut rng);
    let _ = lobby_msg.delete(http).await;
    let mut panel = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(panel_embed(&engine, "カードを配りました。"))
                .components(panel_components(&engine)),
        )
        .await?;
    let mut stream = Box::pin(panel.await_component_interactions(&shard).stream());
    let mut winner: Option<u64> = None;
    let mut note = String::new();
    while winner.is_none() {
        panel
            .edit(
                http,
                EditMessage::new()
                    .embed(panel_embed(&engine, &note))
                    .components(panel_components(&engine)),
            )
            .await?;
        note = String::new();
        if engine.is_accepting_doubt {
            // ダウト受付（5秒）。押されなければ窓を閉じる。
            let doubted = tokio::time::timeout(
                Duration::from_secs(DOUBT_WINDOW_SECONDS),
                wait_doubt(ctx, &mut engine, &mut stream),
            )
            .await;
            match doubted {
                Ok(Some((outcome, _))) => {
                    note = outcome_note(&outcome);
                    winner = outcome.winner;
                }
                _ => {
                    if let Some(w) = engine.close_doubt_window() {
                        winner = Some(w);
                        note = format!("<@{w}> さんが手札を出し切りました！");
                    }
                }
            }
            continue;
        }
        // 通常の手番（出す or パス）。Python 版に手番の制限時間は無く、
        // 本人が操作するまで待つ。
        note = take_turn(ctx, &mut engine, &mut stream).await;
    }
    finish(ctx, &engine, winner.unwrap_or(0), &mut panel).await
}

/// ダウト受付中の操作（最初にダウトした人で確定する）。
async fn wait_doubt(
    ctx: Context<'_>,
    engine: &mut DoubtEngine,
    stream: &mut (impl Stream<Item = ComponentInteraction> + Unpin),
) -> Option<(DoubtOutcome, u64)> {
    let http = ctx.serenity_context();
    while let Some(interaction) = stream.next().await {
        if interaction.data.custom_id != "doubt:doubt" {
            let _ = respond_ephemeral(http, &interaction, "ダウト受付中です。").await;
            continue;
        }
        let uid = interaction.user.id.get();
        if !engine.players.contains(&uid) {
            let _ = respond_ephemeral(http, &interaction, "参加者だけがダウトできます。").await;
            continue;
        }
        let _ = respond_ephemeral(http, &interaction, "ダウト！ 判定します。").await;
        if let Some(outcome) = engine.apply_doubt(uid) {
            return Some((outcome, uid));
        }
    }
    None
}

/// ダウト結果の文面。
pub fn outcome_note(outcome: &DoubtOutcome) -> String {
    if outcome.is_lie {
        format!(
            "宣言は嘘でした（実際は {}）。<@{}> が場のカードを全部引き取ります。",
            outcome.actual_card, outcome.penalty_user
        )
    } else {
        format!(
            "宣言は本当でした（{}）。ダウトした <@{}> が場のカードを全部引き取ります。",
            outcome.actual_card, outcome.penalty_user
        )
    }
}

/// 通常の手番（カードを出す or パス）。
async fn take_turn(
    ctx: Context<'_>,
    engine: &mut DoubtEngine,
    stream: &mut (impl Stream<Item = ComponentInteraction> + Unpin),
) -> String {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    loop {
        let Some(interaction) = stream.next().await else {
            return String::new();
        };
        let uid = interaction.user.id.get();
        match interaction.data.custom_id.as_str() {
            "doubt:pass" => {
                if uid != engine.current_player_id() {
                    let _ =
                        respond_ephemeral(http, &interaction, "あなたの番ではありません。").await;
                    continue;
                }
                let _ = respond_ephemeral(http, &interaction, "パスしました。").await;
                return match engine.apply_pass(uid) {
                    Some(true) => {
                        format!("<@{uid}> さんはパス。全員パスしたので数字は1に戻ります。")
                    }
                    _ => format!("<@{uid}> さんはパスしました。"),
                };
            }
            "doubt:play" => {
                if uid != engine.current_player_id() {
                    let _ =
                        respond_ephemeral(http, &interaction, "あなたの番ではありません。").await;
                    continue;
                }
                if let Some(note) = play_flow(http, &shard, &interaction, engine).await {
                    return note;
                }
            }
            _ => {}
        }
    }
}

/// 手札セレクト（ephemeral）でカードを選んで出す。
async fn play_flow(
    http: &serenity::Context,
    shard: &serenity::ShardMessenger,
    interaction: &ComponentInteraction,
    engine: &mut DoubtEngine,
) -> Option<String> {
    let uid = interaction.user.id.get();
    let hand = engine.hands.get(&uid).cloned().unwrap_or_default();
    if hand.is_empty() {
        let _ = respond_ephemeral(http, interaction, "手札がありません。").await;
        return None;
    }
    // Python 版 CardSelectView と同じく、手札を25枚ずつのセレクトに
    // 分けて最大5行（125枚）まで全てのカードを選べるようにする。
    let rows: Vec<CreateActionRow> = hand
        .chunks(SELECT_LIMIT)
        .take(SELECT_ROWS)
        .map(|chunk| {
            let options: Vec<CreateSelectMenuOption> = chunk
                .iter()
                .map(|c| CreateSelectMenuOption::new(c.clone(), c.clone()))
                .collect();
            CreateActionRow::SelectMenu(CreateSelectMenu::new(
                "doubt:card",
                CreateSelectMenuKind::String { options },
            ))
        })
        .collect();
    let message = start_ephemeral(
        http,
        interaction,
        &format!(
            "「{}」として出すカードを選んでください（中身は宣言と違っても構いません）。",
            engine.next_required_num
        ),
        rows,
    )
    .await
    .ok()?;
    let mut stream = Box::pin(
        message
            .await_component_interactions(shard)
            .timeout(Duration::from_secs(CARD_SELECT_SECONDS))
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
        let Some(card) = values.first().cloned() else {
            continue;
        };
        let _ = select
            .create_response(
                http,
                CreateInteractionResponse::UpdateMessage(
                    CreateInteractionResponseMessage::new()
                        .content(format!("{card} を出しました。"))
                        .components(vec![]),
                ),
            )
            .await;
        if let Some(claimed) = engine.play_card(uid, &card) {
            return Some(format!(
                "<@{uid}> が「**{claimed}**」を宣言してカードを置きました。"
            ));
        }
        return None;
    }
    None
}

async fn finish(
    ctx: Context<'_>,
    engine: &DoubtEngine,
    winner: u64,
    panel: &mut Message,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let channel_id = ctx.channel_id();
    panel
        .edit(
            http,
            EditMessage::new()
                .embed(panel_embed(engine, ""))
                .components(vec![]),
        )
        .await?;
    channel_id
        .send_message(
            http,
            CreateMessage::new().embed(
                CreateEmbed::new()
                    .title("ダウト 終了")
                    .description(format!("🏆 <@{winner}> さんの勝ちです！")),
            ),
        )
        .await?;
    // Python 版 declare_winner と同じく勝者を party_ranking へ記録する。
    let guild_id = ctx.guild_id().map(|g| g.get()).unwrap_or(0);
    record_wins(ctx.data(), guild_id, GAME_ID, &[winner]);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    fn engine() -> DoubtEngine {
        let mut rng = rand::rngs::StdRng::seed_from_u64(7);
        DoubtEngine::new(&[11, 22, 33], &mut rng)
    }

    #[test]
    fn lobby_note_format() {
        let members = vec![LobbyMember {
            user_id: 1,
            name: "host".into(),
        }];
        let note = lobby_note(1, &members);
        assert!(note.contains("参加者（1名）: <@1>"));
    }

    #[test]
    fn status_text_initial() {
        let e = engine();
        let text = status_text(&e, "");
        assert!(text.contains("<@11>: 18枚"));
        assert!(text.contains("場のカード: 0枚"));
        assert!(text.contains("「**1**」のカードを出してください"));
    }

    #[test]
    fn outcome_note_wording() {
        let lie = DoubtOutcome {
            is_lie: true,
            penalty_user: 11,
            actual_card: "[S-5]".to_string(),
            claimed_num: 3,
            winner: None,
        };
        assert!(outcome_note(&lie).contains("宣言は嘘でした"));
        let truth = DoubtOutcome {
            is_lie: false,
            ..lie
        };
        assert!(outcome_note(&truth).contains("宣言は本当でした"));
    }
}
