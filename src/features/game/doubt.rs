//! ダウトの Discord 配線。
//! 元: core/game/doubt/cog.py
//!
//! Python 版は /game ハブから `start_recruit(interaction)` が呼ばれ、
//! 募集（60秒）→ 宣言してカードを出す → 5秒のダウト受付、を繰り返す。
//! ここでは `/doubt` スラッシュコマンドから同じ進行を行う。
//! 手札の選択は本人だけが見える ephemeral セレクトで行う。
//!
//! メイン画面は Python 版 GameControlView と同じく Components V2
//! （GamePanelView 形）で、場の山は doubt_field.png の画像で表示し、
//! ボタンは ダウト！／パス／手札確認／カードを置く の4つを常時出す。
//! 手札確認は doubt_hand.png、ダウトの審議結果は doubt_reveal.png の
//! 画像付きパネルで返す（board_image の共通トランプ描画基盤を使用）。

use std::time::Duration;

use poise::futures_util::{Stream, StreamExt};
use poise::serenity_prelude as serenity;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateSelectMenu,
    CreateSelectMenuKind, CreateSelectMenuOption, EditMessage, Message,
};

use crate::features::{Context, Error};
use crate::logic::game::doubt::{DoubtEngine, DoubtOutcome};
use crate::logic::support::messages::recruit_join_prompt;
use crate::shared::image::TextFont;

use super::board::{board_attachment, edit_board_panel, load_board_font, send_board_panel};
use super::card_image::{self, CardSpec};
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
/// 場の山の画像ファイル名（Python 版 field_file）。
pub const FIELD_FILENAME: &str = "doubt_field.png";
/// 手札確認の画像ファイル名（Python 版 hand_file）。
pub const HAND_FILENAME: &str = "doubt_hand.png";
/// ダウト審議結果の開示カード画像ファイル名（Python 版 apply_doubt）。
pub const REVEAL_FILENAME: &str = "doubt_reveal.png";

pub fn lobby_note(host_id: u64, members: &[LobbyMember]) -> String {
    let ids: Vec<u64> = members.iter().map(|m| m.user_id).collect();
    format!(
        "<@{host_id}> さんが募集中です。\n{}\n参加者（{}名）: {}",
        recruit_join_prompt(RECRUIT_SECONDS as i64),
        members.len(),
        mentions(&ids)
    )
}

/// 内部表記（"[S-10]" / "[JK-1]"）を描画基盤の正規形へ変換する
/// （元: card_spec_of）。
pub fn card_spec_of(card: &str) -> Option<CardSpec> {
    let stripped = card.trim_matches(['[', ']']);
    let (suit, rank) = stripped.split_once('-')?;
    if suit == "JK" {
        return Some(card_image::card_joker());
    }
    let n: i64 = rank.parse().ok()?;
    let label = match n {
        1 => "A".to_string(),
        11 => "J".to_string(),
        12 => "Q".to_string(),
        13 => "K".to_string(),
        _ => n.to_string(),
    };
    card_image::card_spec(&label, suit)
}

/// 手札の描画用 spec 列。
fn hand_specs(hand: &[String]) -> Vec<Option<CardSpec>> {
    hand.iter().map(|card| card_spec_of(card)).collect()
}

/// 場の山の画像（元: field_file）。受けるのは枚数だけで、中身は
/// 構造的に渡らない。
pub fn field_png(count: usize, font: Option<&TextFont>) -> Vec<u8> {
    card_image::render_card_pile(count, Some("場のカード"), font)
}

/// 手札確認の画像（元: hand_file）。
pub fn hand_png(hand: &[String], font: Option<&TextFont>) -> Vec<u8> {
    card_image::render_card_hand(&hand_specs(hand), Some("あなたの手札"), font)
}

/// ダウト審議結果の開示カード画像（元: apply_doubt の render_card）。
pub fn reveal_png(card: &str, font: Option<&TextFont>) -> Option<Vec<u8>> {
    let spec = card_spec_of(card)?;
    Some(card_image::render_card(&spec, font))
}

/// メイン画面の本文（元: send_main_screen の lines 組み立て）。
/// note があれば先頭に置き、手番・出すべき数字・場の状況・
/// プレイヤー別の残り枚数を続ける。
pub fn status_text(engine: &DoubtEngine, note: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    if !note.is_empty() {
        lines.push(note.to_string());
    }
    lines.push(format!("現在の手番: <@{}>", engine.current_player_id()));
    lines.push(format!("出すべき数字: **{}**", engine.next_required_num));
    lines.push(format!("場の状況: 合計 {}枚", engine.field.len()));
    lines.push("プレイヤー:".to_string());
    for uid in &engine.players {
        let count = engine.hands.get(uid).map(|h| h.len()).unwrap_or(0);
        lines.push(format!("<@{uid}>: 残り {count}枚"));
    }
    lines.join("\n")
}

fn panel_embed(engine: &DoubtEngine, note: &str) -> CreateEmbed {
    CreateEmbed::new()
        .title("Doubt Game")
        .description(status_text(engine, note))
        .image(format!("attachment://{FIELD_FILENAME}"))
}

/// メイン画面のボタン列（元: GameControlView.add_row）。
/// ダウト！／パス／手札確認／カードを置く の4つを常時表示し、
/// タイミングの正否は各ボタンの処理側で判定する（Python 版どおり）。
fn panel_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new("doubt:doubt")
            .label("ダウト！")
            .style(ButtonStyle::Danger),
        CreateButton::new("doubt:pass")
            .label("パス")
            .style(ButtonStyle::Secondary),
        CreateButton::new("doubt:check")
            .label("手札確認")
            .style(ButtonStyle::Secondary),
        CreateButton::new("doubt:play")
            .label("カードを置く")
            .style(ButtonStyle::Danger),
    ])]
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

/// メイン画面を現在の状態で描き直す（元: send_main_screen）。
/// 前の宣言アナウンスは呼び出し側で片付ける。
async fn refresh_panel(
    http: &serenity::Context,
    panel: &mut Message,
    engine: &DoubtEngine,
    note: &str,
    font: Option<&TextFont>,
) -> Result<(), Error> {
    edit_board_panel(
        http,
        panel,
        panel_embed(engine, note),
        panel_components(),
        Some(board_attachment(
            field_png(engine.field.len(), font),
            FIELD_FILENAME,
        )),
    )
    .await
}

/// 宣言アナウンスを別メッセージで送る（元: CardSelect.callback の
/// text_panel 投稿）。次のメイン画面表示で削除される。
async fn send_announce(
    http: &serenity::Context,
    channel_id: serenity::ChannelId,
    user_id: u64,
    claimed: i64,
) -> Option<Message> {
    let embed = CreateEmbed::new().description(format!(
        "<@{user_id}> が「**{claimed}**」を宣言してカードを置きました。5秒間ダウト受付中。"
    ));
    crate::shared::cv2::send_message(
        &http.http,
        channel_id,
        &crate::shared::cv2::display_data(&embed),
    )
    .await
    .ok()
}

/// ダウトの審議結果パネルを開示カード画像付きで送る
/// （元: apply_doubt の GamePanelView「審議結果」）。
async fn send_reveal(
    http: &serenity::Context,
    channel_id: serenity::ChannelId,
    outcome: &DoubtOutcome,
    font: Option<&TextFont>,
) {
    let body = format!(
        "{}\n宣言された数字: {}\n実際のカード: {}",
        outcome_note(outcome),
        outcome.claimed_num,
        outcome.actual_card
    );
    let embed = CreateEmbed::new()
        .title("審議結果")
        .description(body)
        .image(format!("attachment://{REVEAL_FILENAME}"));
    let data = crate::shared::cv2::game_data(&embed, &[]);
    match reveal_png(&outcome.actual_card, font) {
        Some(png) => {
            let _ = crate::shared::cv2::send_message_with_files(
                &http.http,
                channel_id,
                &data,
                vec![board_attachment(png, REVEAL_FILENAME)],
            )
            .await;
        }
        None => {
            let _ = crate::shared::cv2::send_message(&http.http, channel_id, &data).await;
        }
    }
}

/// 手札確認ボタンへの応答（元: GameControlView._check_hand）。
/// 手札の文字列と doubt_hand.png を ephemeral で本人だけに返す。
async fn check_hand(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
    engine: &DoubtEngine,
    font: Option<&TextFont>,
) {
    let uid = interaction.user.id.get();
    let Some(hand) = engine.hands.get(&uid) else {
        let _ = respond_ephemeral(http, interaction, "このゲームに参加していません。").await;
        return;
    };
    let hand_str = if hand.is_empty() {
        "手札がありません".to_string()
    } else {
        hand.join(" ")
    };
    let embed = CreateEmbed::new()
        .title("あなたの手札")
        .description(hand_str);
    let data = crate::shared::cv2::display_data(&embed);
    if hand.is_empty() {
        let _ = crate::shared::cv2::respond_message(&http.http, interaction, &data, true).await;
    } else {
        let _ = crate::shared::cv2::respond_message_with_files(
            &http.http,
            interaction,
            &data,
            true,
            vec![board_attachment(hand_png(hand, font), HAND_FILENAME)],
        )
        .await;
    }
}

async fn run_game(ctx: Context<'_>, players: Vec<u64>, lobby_msg: Message) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let font = load_board_font();
    let mut rng = rand::rngs::StdRng::from_entropy();
    let mut engine = DoubtEngine::new(&players, &mut rng);
    let _ = lobby_msg.delete(http).await;
    let mut panel = send_board_panel(
        http,
        channel_id,
        panel_embed(&engine, ""),
        panel_components(),
        board_attachment(field_png(engine.field.len(), font.as_ref()), FIELD_FILENAME),
    )
    .await?;
    let mut stream = Box::pin(panel.await_component_interactions(&shard).stream());
    let mut winner: Option<u64> = None;
    let mut announce: Option<Message> = None;
    while winner.is_none() {
        if engine.is_accepting_doubt {
            // ダウト受付（5秒）。押されなければ窓を閉じる。
            let doubted = tokio::time::timeout(
                Duration::from_secs(DOUBT_WINDOW_SECONDS),
                wait_doubt(ctx, &mut engine, &mut stream, font.as_ref()),
            )
            .await;
            // 次のメイン画面表示で宣言アナウンスを片付ける（Python 版
            // send_main_screen と同じ）。
            if let Some(message) = announce.take() {
                let _ = message.delete(http).await;
            }
            match doubted {
                Ok(Some(outcome)) => {
                    send_reveal(http, channel_id, &outcome, font.as_ref()).await;
                    winner = outcome.winner;
                    if winner.is_none() {
                        refresh_panel(http, &mut panel, &engine, "", font.as_ref()).await?;
                    }
                }
                _ => {
                    if let Some(w) = engine.close_doubt_window() {
                        winner = Some(w);
                    } else {
                        refresh_panel(http, &mut panel, &engine, "", font.as_ref()).await?;
                    }
                }
            }
            continue;
        }
        // 通常の手番（出す or パス）。Python 版に手番の制限時間は無く、
        // 本人が操作するまで待つ。
        match take_turn(ctx, &mut engine, &mut stream, font.as_ref()).await {
            TurnEvent::Played { user_id, claimed } => {
                // 宣言アナウンスを出し、メイン画面はダウト受付が終わる
                // まで差し替えない（Python 版と同じ）。
                announce = send_announce(http, channel_id, user_id, claimed).await;
            }
            TurnEvent::Passed(note) => {
                refresh_panel(http, &mut panel, &engine, &note, font.as_ref()).await?;
            }
            TurnEvent::None => {}
        }
    }
    if let Some(message) = announce.take() {
        let _ = message.delete(http).await;
    }
    finish(ctx, winner.unwrap_or(0), &mut panel).await
}

/// ダウト受付中の操作（最初にダウトした人で確定する）。
/// パス／カードを置くは受付中として弾き、手札確認は Python 版と
/// 同じく受付中でも応答する。
async fn wait_doubt(
    ctx: Context<'_>,
    engine: &mut DoubtEngine,
    stream: &mut (impl Stream<Item = ComponentInteraction> + Unpin),
    font: Option<&TextFont>,
) -> Option<DoubtOutcome> {
    let http = ctx.serenity_context();
    while let Some(interaction) = stream.next().await {
        let uid = interaction.user.id.get();
        match interaction.data.custom_id.as_str() {
            "doubt:doubt" => {
                if !engine.hands.contains_key(&uid) {
                    let _ = respond_ephemeral(http, &interaction, "このゲームに参加していません。")
                        .await;
                    continue;
                }
                let _ = respond_ephemeral(http, &interaction, "ダウトを宣言しました。").await;
                if let Some(outcome) = engine.apply_doubt(uid) {
                    return Some(outcome);
                }
            }
            "doubt:pass" => {
                let _ = respond_ephemeral(
                    http,
                    &interaction,
                    "ダウト受付中です。受付が終わってからにしてください。",
                )
                .await;
            }
            "doubt:play" => {
                let _ = respond_ephemeral(
                    http,
                    &interaction,
                    "ダウト受付中です。受付が終わってから出してください。",
                )
                .await;
            }
            "doubt:check" => {
                check_hand(http, &interaction, engine, font).await;
            }
            _ => {}
        }
    }
    None
}

/// ダウト結果の判定文（元: apply_doubt の verdict）。
/// 嘘なら penalty_user は出した人、本当ならダウトした人。
pub fn outcome_note(outcome: &DoubtOutcome) -> String {
    if outcome.is_lie {
        format!(
            "**嘘でした！**（ダウト成功）\n出した人 <@{}> は場のカードをすべて回収します。",
            outcome.penalty_user
        )
    } else {
        format!(
            "**本当でした！**（ダウト失敗）\nダウトと言った <@{}> がすべて回収します。",
            outcome.penalty_user
        )
    }
}

/// 手番側の操作結果。
enum TurnEvent {
    /// カードを出した（宣言アナウンスを出し、ダウト受付へ移る）。
    Played { user_id: u64, claimed: i64 },
    /// パスした（メイン画面の note。空なら note なし）。
    Passed(String),
    /// 手札確認など、メイン画面を差し替えない操作だけだった。
    None,
}

/// 通常の手番（カードを出す or パス or 手札確認）。
/// ボタンの正否判定は Python 版 GameControlView の各 callback と同じ
/// 順序（参加→手番→受付中）で行う。
async fn take_turn(
    ctx: Context<'_>,
    engine: &mut DoubtEngine,
    stream: &mut (impl Stream<Item = ComponentInteraction> + Unpin),
    font: Option<&TextFont>,
) -> TurnEvent {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    loop {
        let Some(interaction) = stream.next().await else {
            return TurnEvent::None;
        };
        let uid = interaction.user.id.get();
        match interaction.data.custom_id.as_str() {
            "doubt:doubt" => {
                if !engine.hands.contains_key(&uid) {
                    let _ = respond_ephemeral(http, &interaction, "このゲームに参加していません。")
                        .await;
                } else {
                    let _ = respond_ephemeral(
                        http,
                        &interaction,
                        "今はダウトできるタイミングではありません（カードが出てから5秒間だけです）。",
                    )
                    .await;
                }
            }
            "doubt:check" => {
                check_hand(http, &interaction, engine, font).await;
            }
            "doubt:pass" => {
                if !engine.hands.contains_key(&uid) {
                    let _ = respond_ephemeral(http, &interaction, "このゲームに参加していません。")
                        .await;
                    continue;
                }
                if uid != engine.current_player_id() {
                    let _ =
                        respond_ephemeral(http, &interaction, "あなたの番ではありません。").await;
                    continue;
                }
                let _ = respond_ephemeral(http, &interaction, "パスしました。").await;
                return match engine.apply_pass(uid) {
                    Some(true) => {
                        TurnEvent::Passed("全員がパスしたため、数字が1に戻ります。".to_string())
                    }
                    Some(false) => TurnEvent::Passed(String::new()),
                    None => TurnEvent::None,
                };
            }
            "doubt:play" => {
                if !engine.hands.contains_key(&uid) {
                    let _ = respond_ephemeral(http, &interaction, "このゲームに参加していません。")
                        .await;
                    continue;
                }
                if uid != engine.current_player_id() {
                    let _ =
                        respond_ephemeral(http, &interaction, "あなたの番ではありません。").await;
                    continue;
                }
                if let Some(claimed) = play_flow(http, &shard, &interaction, engine).await {
                    return TurnEvent::Played {
                        user_id: uid,
                        claimed,
                    };
                }
            }
            _ => {}
        }
    }
}

/// 手札セレクト（ephemeral）でカードを選んで出す。
/// 出せたら宣言した数字を返す（元: CardSelectView / CardSelect）。
async fn play_flow(
    http: &serenity::Context,
    shard: &serenity::ShardMessenger,
    interaction: &ComponentInteraction,
    engine: &mut DoubtEngine,
) -> Option<i64> {
    let uid = interaction.user.id.get();
    let hand = engine.hands.get(&uid).cloned().unwrap_or_default();
    if hand.is_empty() {
        let _ = respond_ephemeral(http, interaction, "手札がありません。").await;
        return None;
    }
    // Python 版 CardSelectView と同じく、手札を25枚ずつのセレクトに
    // 分けて最大5行（125枚）まで全てのカードを選べるようにする。
    let pages = hand.len().div_ceil(SELECT_LIMIT);
    let rows: Vec<CreateActionRow> = hand
        .chunks(SELECT_LIMIT)
        .take(SELECT_ROWS)
        .enumerate()
        .map(|(index, chunk)| {
            let options: Vec<CreateSelectMenuOption> = chunk
                .iter()
                .map(|c| CreateSelectMenuOption::new(c.clone(), c.clone()))
                .collect();
            let mut placeholder = "出すカードを1枚選んでください".to_string();
            if pages > 1 {
                placeholder += &format!("（{}/{}）", index + 1, pages);
            }
            CreateActionRow::SelectMenu(
                CreateSelectMenu::new("doubt:card", CreateSelectMenuKind::String { options })
                    .placeholder(placeholder),
            )
        })
        .collect();
    let message = start_ephemeral(
        http,
        interaction,
        &format!(
            "どのカードを「{}」として出しますか？",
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
        match engine.play_card(uid, &card) {
            Some(claimed) => {
                let _ = select
                    .create_response(
                        http,
                        CreateInteractionResponse::UpdateMessage(
                            CreateInteractionResponseMessage::new()
                                .content(format!(
                                    "**{card}** を「**{claimed}**」として出しました。"
                                ))
                                .components(vec![]),
                        ),
                    )
                    .await;
                return Some(claimed);
            }
            None => {
                let _ = select
                    .create_response(
                        http,
                        CreateInteractionResponse::UpdateMessage(
                            CreateInteractionResponseMessage::new()
                                .content("そのカードはもう手札にありません。")
                                .components(vec![]),
                        ),
                    )
                    .await;
                return None;
            }
        }
    }
    None
}

async fn finish(ctx: Context<'_>, winner: u64, panel: &mut Message) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let channel_id = ctx.channel_id();
    // Python 版 declare_winner と同じくメインパネルを片付け、
    // 結果だけを残す。
    let _ = panel.delete(http).await;
    let winner_name = crate::logic::general::user_names::fallback_name(&winner.to_string());
    let embed = CreateEmbed::new()
        .title("ダウト 終了")
        .description(format!("勝者: {winner_name}"));
    crate::shared::cv2::send_message(
        &http.http,
        channel_id,
        &crate::shared::cv2::display_data(&embed),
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
        assert!(text.contains("現在の手番: <@11>"));
        assert!(text.contains("出すべき数字: **1**"));
        assert!(text.contains("場の状況: 合計 0枚"));
        assert!(text.contains("<@11>: 残り 18枚"));
        assert!(text.contains("プレイヤー:"));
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
        assert!(outcome_note(&lie).contains("**嘘でした！**（ダウト成功）"));
        assert!(outcome_note(&lie).contains("場のカードをすべて回収します"));
        let truth = DoubtOutcome {
            is_lie: false,
            ..lie
        };
        assert!(outcome_note(&truth).contains("**本当でした！**（ダウト失敗）"));
    }

    #[test]
    fn card_spec_conversion() {
        assert_eq!(
            card_spec_of("[S-10]"),
            Some(("10".to_string(), "S".to_string()))
        );
        assert_eq!(
            card_spec_of("[H-1]"),
            Some(("A".to_string(), "H".to_string()))
        );
        assert_eq!(
            card_spec_of("[D-13]"),
            Some(("K".to_string(), "D".to_string()))
        );
        assert_eq!(card_spec_of("[JK-1]"), Some(card_image::card_joker()));
        assert_eq!(card_spec_of("[X-9]"), None);
    }

    #[test]
    fn panel_components_always_four_buttons() {
        let rows = panel_components();
        assert_eq!(rows.len(), 1);
        let serenity::CreateActionRow::Buttons(buttons) = &rows[0] else {
            panic!("buttons row expected");
        };
        assert_eq!(buttons.len(), 4);
    }

    #[test]
    fn field_and_hand_png_dimensions() {
        let pile = field_png(5, None);
        let img = image::load_from_memory(&pile).unwrap();
        assert_eq!((img.width(), img.height()), (346, 184));
        let e = engine();
        let hand = e.hands.get(&11).unwrap();
        let png = hand_png(hand, None);
        let img = image::load_from_memory(&png).unwrap();
        assert_eq!((img.width(), img.height()), (1024, 200));
        let reveal = reveal_png("[S-5]", None).unwrap();
        let img = image::load_from_memory(&reveal).unwrap();
        assert_eq!((img.width(), img.height()), (192, 259));
    }
}
