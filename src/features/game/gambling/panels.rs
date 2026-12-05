//! gambling の Discord 配線（パネルとモーダル）。
//!
//! Python 版の入口は /general パネルの action（general:slot 等）で、
//! そちらは open_from_panel 経由で同じループへ接続している。加えて
//! AGOBOT 配線の前例（highlow / twochoice 等）に合わせ、ゲームごとに
//! スラッシュコマンド＋ボタン付きパネルでも公開する。ボタンの custom_id は
//! `gambling:<game>:<action>`、モーダルは Python 版の custom_id
//! （gambling:slot_start / gambling:bet:<game> / gambling:dice /
//! gambling:duel_create）を踏襲する。
//!
//! パネルの所有者以外が押した場合は ephemeral で弾く（highlow 前例）。
//! パネルは 300 秒で無効化され、BJ対決はタイムアウトで中断される
//! （Python 版 _cancel_duel_timeout 相当）。

use std::time::Duration;

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed, CreateInputText,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateModal, InputTextStyle,
    ModalInteraction,
};

use crate::features::{Context, Data, Error};
use crate::logic::game::gambling::SLOT_BET;
use crate::logic::support::messages::gambling_action_failed;

use super::super::lobby::respond_ephemeral;
use super::super::prison_block;
use super::{invalid_amount_message, parse_amount, rules_embed, GamblingFeature, SLOT_BULK_SPINS};

/// パネルの応答待ちタイムアウト（Python 版 view timeout 300 秒）。
const PANEL_TIMEOUT: Duration = Duration::from_secs(300);

/// 逮捕中なら失敗文言を返す（Python 版 _prison_error 相当）。
fn prison_failure(data: &Data, user_id: u64) -> Option<String> {
    prison_block(data, user_id).map(|blocked| gambling_action_failed(&blocked))
}

/// 残高表示用（Python 版 _fetch_balance は行なしで 0）。
fn display_balance(data: &Data, user_id: u64) -> i64 {
    data.wallet.balance(user_id).unwrap_or(0)
}

/// 起動時返金の配線（初回呼び出しのみ実返金する）。
fn refund_orphaned(data: &Data) {
    let mut feature = data.gambling.lock().unwrap();
    feature.refund_orphaned_once(&data.wallet);
}

/// ルール Embed を ephemeral で見せる。
async fn show_rules(
    http: &serenity::Http,
    interaction: &ComponentInteraction,
    game: &str,
) -> Result<(), Error> {
    let title = match game {
        "slot" => "スロット",
        "double" => "ダブルアップ",
        "blackjack" => "ブラックジャック",
        "dice" => "ダイスベット",
        "bj_duel" => "ブラックジャック対決",
        _ => return Ok(()),
    };
    crate::shared::cv2::respond_message(
        http,
        interaction,
        &crate::shared::cv2::display_data(&rules_embed(game, title)),
        true,
    )
    .await?;
    Ok(())
}

/// パネル更新（ボタン押下への応答）。
async fn update_panel(
    http: &serenity::Http,
    interaction: &ComponentInteraction,
    embed: CreateEmbed,
    components: Vec<CreateActionRow>,
) -> Result<(), Error> {
    crate::shared::cv2::respond_update(
        http,
        interaction,
        &crate::shared::cv2::panel_edit_data(&embed, &components),
    )
    .await?;
    Ok(())
}

/// 次のボタン押下を待つ。所有者以外は ephemeral で弾いて待ち続ける。
/// タイムアウトで None。
async fn wait_action(
    ctx: &serenity::Context,
    message: &serenity::Message,
    owner_id: u64,
) -> Option<ComponentInteraction> {
    let mut stream = message
        .await_component_interactions(&ctx.shard)
        .timeout(PANEL_TIMEOUT)
        .stream();
    while let Some(interaction) = stream.next().await {
        if interaction.user.id.get() != owner_id {
            let _ = respond_ephemeral(ctx, &interaction, "これは他の人のパネルです。").await;
            continue;
        }
        return Some(interaction);
    }
    None
}

/// モーダルを開いて送信を待つ（Python 版 BettingModal 相当）。
async fn prompt_modal(
    ctx: &serenity::Context,
    interaction: &ComponentInteraction,
    modal: CreateModal,
    custom_id: &str,
    owner_id: u64,
) -> Option<ModalInteraction> {
    let shard = ctx.shard.clone();
    interaction
        .create_response(&ctx.http, CreateInteractionResponse::Modal(modal))
        .await
        .ok()?;
    let custom_id = custom_id.to_string();
    serenity::collector::ModalInteractionCollector::new(&shard)
        .author_id(serenity::UserId::new(owner_id))
        .timeout(PANEL_TIMEOUT)
        .filter(move |submit| submit.data.custom_id == custom_id)
        .await
}

fn bet_modal(custom_id: &'static str, title: &'static str) -> CreateModal {
    CreateModal::new(custom_id, title).components(vec![CreateActionRow::InputText(
        CreateInputText::new(InputTextStyle::Short, "ベット額 (AGO)", "amount")
            .placeholder("例: 1000")
            .required(true),
    )])
}

// ---------------------------------------------------------------------------
// スロット
// ---------------------------------------------------------------------------

fn slot_components(feature: &GamblingFeature, user_id: u64) -> Vec<CreateActionRow> {
    let active = feature.session_kind(user_id) == Some("slot");
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new("gambling:slot:start")
            .label("始める")
            .style(ButtonStyle::Primary)
            .disabled(active),
        CreateButton::new("gambling:slot:spin")
            .label("🎰 回す")
            .style(ButtonStyle::Success)
            .disabled(!active),
        CreateButton::new("gambling:slot:bulk")
            .label("🎰 まとめて10回")
            .style(ButtonStyle::Success)
            .disabled(!active),
        CreateButton::new("gambling:slot:rules")
            .label("ルール")
            .style(ButtonStyle::Secondary),
    ])]
}

/// スロット（開始モーダル→スピン／まとめて回す）。
#[poise::command(slash_command, rename = "slot")]
pub async fn slot(ctx: Context<'_>) -> Result<(), Error> {
    refund_orphaned(ctx.data());
    let owner = ctx.author().id.get();
    let data = ctx.data();
    let (embed, components) = {
        let mut feature = data.gambling.lock().unwrap();
        (
            feature.slot_embed(owner, None, Some(display_balance(data, owner)), None),
            slot_components(&feature, owner),
        )
    };
    let message =
        crate::features::panel_v2::send_panel_initial(ctx, embed, components, false).await?;
    run_slot_panel(ctx.serenity_context(), data, message, owner).await
}

/// slot パネルを既存メッセージで回す本体（/general・マネーパネル dispatch 用）。
async fn run_slot_panel(
    ctx: &serenity::Context,
    data: &Data,
    mut message: serenity::Message,
    owner: u64,
) -> Result<(), Error> {
    let mut last_result: Option<String> = None;
    let mut session_pnl: Option<i64> = None;
    loop {
        let Some(interaction) = wait_action(ctx, &message, owner).await else {
            // タイムアウト: 現在の表示のままボタンだけ無効化する
            // （Python 版 _disable_on_timeout 相当）。
            let (embed, components) = {
                let mut feature = data.gambling.lock().unwrap();
                (
                    feature.slot_embed(
                        owner,
                        last_result.as_deref(),
                        Some(display_balance(data, owner)),
                        session_pnl,
                    ),
                    slot_components(&feature, owner),
                )
            };
            let _ = crate::shared::cv2::edit_message(
                &ctx.http,
                message.channel_id,
                message.id,
                &crate::shared::cv2::panel_edit_data_disabled_buttons(&embed, &components),
            )
            .await;
            return Ok(());
        };
        let http = ctx.http.clone();
        match interaction.data.custom_id.as_str() {
            "gambling:slot:rules" => {
                show_rules(&http, &interaction, "slot").await?;
            }
            "gambling:slot:start" => {
                if let Some(failure) = prison_failure(data, owner) {
                    respond_ephemeral(ctx, &interaction, &failure).await?;
                    continue;
                }
                let modal =
                    CreateModal::new("gambling:slot_start", "スロット開始").components(vec![
                        CreateActionRow::InputText(
                            CreateInputText::new(
                                InputTextStyle::Short,
                                "回数（10〜1000）",
                                "spins",
                            )
                            .placeholder("例: 100")
                            .required(true),
                        ),
                    ]);
                let Some(submit) =
                    prompt_modal(ctx, &interaction, modal, "gambling:slot_start", owner).await
                else {
                    continue;
                };
                let raw = crate::features::support::modal_value(&submit, "spins");
                let Some(spins) = parse_amount(&raw).filter(|value| *value > 0) else {
                    let _ = submit
                        .create_response(
                            &http,
                            CreateInteractionResponse::Message(
                                CreateInteractionResponseMessage::new()
                                    .content(invalid_amount_message())
                                    .ephemeral(true),
                            ),
                        )
                        .await;
                    continue;
                };
                let (message_text, pnl) = {
                    let mut feature = data.gambling.lock().unwrap();
                    let text = feature.execute_slot_start(&data.wallet, owner, spins);
                    let pnl = if text.contains("スロット開始") {
                        Some(-SLOT_BET * spins)
                    } else {
                        None
                    };
                    (text, pnl)
                };
                if pnl.is_some() {
                    session_pnl = pnl;
                }
                last_result = Some(message_text);
                submit
                    .create_response(
                        &http,
                        CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                    )
                    .await?;
                let (embed, components) = {
                    let mut feature = data.gambling.lock().unwrap();
                    (
                        feature.slot_embed(
                            owner,
                            last_result.as_deref(),
                            Some(display_balance(data, owner)),
                            session_pnl,
                        ),
                        slot_components(&feature, owner),
                    )
                };
                message
                    .edit(
                        &http,
                        serenity::EditMessage::new()
                            .embed(embed)
                            .components(components),
                    )
                    .await?;
            }
            "gambling:slot:spin" | "gambling:slot:bulk" => {
                if let Some(failure) = prison_failure(data, owner) {
                    respond_ephemeral(ctx, &interaction, &failure).await?;
                    continue;
                }
                let bulk = interaction.data.custom_id == "gambling:slot:bulk";
                let (message_text, finished) = {
                    let mut feature = data.gambling.lock().unwrap();
                    let mut items = data.items.lock().unwrap();
                    let (text, info) = if bulk {
                        feature.execute_slot_spin_bulk(
                            &data.wallet,
                            &mut items,
                            owner,
                            SLOT_BULK_SPINS,
                        )
                    } else {
                        let (text, info) = feature.spin_slot_once(&data.wallet, &mut items, owner);
                        (text, info)
                    };
                    let finished = info.as_ref().map(|info| info.finished).unwrap_or(false);
                    if let (Some(info), Some(pnl)) = (&info, &mut session_pnl) {
                        *pnl += info.delta;
                    }
                    (text, finished)
                };
                last_result = Some(message_text);
                if finished {
                    session_pnl = None;
                }
                let (embed, components) = {
                    let mut feature = data.gambling.lock().unwrap();
                    (
                        feature.slot_embed(
                            owner,
                            last_result.as_deref(),
                            Some(display_balance(data, owner)),
                            session_pnl,
                        ),
                        slot_components(&feature, owner),
                    )
                };
                update_panel(&http, &interaction, embed, components).await?;
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// ダブルアップ
// ---------------------------------------------------------------------------

fn double_components(feature: &GamblingFeature, user_id: u64) -> Vec<CreateActionRow> {
    let active = feature.session_kind(user_id) == Some("double");
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new("gambling:double:start")
            .label("ベットして開始")
            .style(ButtonStyle::Primary)
            .disabled(active),
        CreateButton::new("gambling:double:go")
            .label("GO")
            .style(ButtonStyle::Success)
            .disabled(!active),
        CreateButton::new("gambling:double:cashout")
            .label("確定")
            .style(ButtonStyle::Secondary)
            .disabled(!active),
        CreateButton::new("gambling:double:rules")
            .label("ルール")
            .style(ButtonStyle::Secondary),
    ])]
}

/// ダブルアップ（開始モーダル→GO／確定）。
#[poise::command(slash_command, rename = "double")]
pub async fn double_up(ctx: Context<'_>) -> Result<(), Error> {
    refund_orphaned(ctx.data());
    let owner = ctx.author().id.get();
    let data = ctx.data();
    let (embed, components) = {
        let mut feature = data.gambling.lock().unwrap();
        (
            feature.double_embed(owner, None, Some(display_balance(data, owner))),
            double_components(&feature, owner),
        )
    };
    let message =
        crate::features::panel_v2::send_panel_initial(ctx, embed, components, false).await?;
    run_double_panel(ctx.serenity_context(), data, message, owner).await
}

/// double_up パネルを既存メッセージで回す本体（/general・マネーパネル dispatch 用）。
async fn run_double_panel(
    ctx: &serenity::Context,
    data: &Data,
    mut message: serenity::Message,
    owner: u64,
) -> Result<(), Error> {
    let mut last_result: Option<String> = None;
    loop {
        let Some(interaction) = wait_action(ctx, &message, owner).await else {
            // タイムアウト: 現在の表示のままボタンだけ無効化する
            // （Python 版 _disable_on_timeout 相当）。
            let (embed, components) = {
                let mut feature = data.gambling.lock().unwrap();
                (
                    feature.double_embed(
                        owner,
                        last_result.as_deref(),
                        Some(display_balance(data, owner)),
                    ),
                    double_components(&feature, owner),
                )
            };
            let _ = crate::shared::cv2::edit_message(
                &ctx.http,
                message.channel_id,
                message.id,
                &crate::shared::cv2::panel_edit_data_disabled_buttons(&embed, &components),
            )
            .await;
            return Ok(());
        };
        let http = ctx.http.clone();
        match interaction.data.custom_id.as_str() {
            "gambling:double:rules" => {
                show_rules(&http, &interaction, "double").await?;
            }
            "gambling:double:start" => {
                if let Some(failure) = prison_failure(data, owner) {
                    respond_ephemeral(ctx, &interaction, &failure).await?;
                    continue;
                }
                let Some(submit) = prompt_modal(
                    ctx,
                    &interaction,
                    bet_modal("gambling:bet:double", "ダブルアップ ベット"),
                    "gambling:bet:double",
                    owner,
                )
                .await
                else {
                    continue;
                };
                let raw = crate::features::support::modal_value(&submit, "amount");
                let Some(amount) = parse_amount(&raw).filter(|value| *value > 0) else {
                    let _ = submit
                        .create_response(
                            &http,
                            CreateInteractionResponse::Message(
                                CreateInteractionResponseMessage::new()
                                    .content(invalid_amount_message())
                                    .ephemeral(true),
                            ),
                        )
                        .await;
                    continue;
                };
                let message_text = {
                    let mut feature = data.gambling.lock().unwrap();
                    feature.execute_double_start(&data.wallet, owner, amount)
                };
                last_result = Some(message_text);
                submit
                    .create_response(
                        &http,
                        CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                    )
                    .await?;
                let (embed, components) = {
                    let mut feature = data.gambling.lock().unwrap();
                    (
                        feature.double_embed(
                            owner,
                            last_result.as_deref(),
                            Some(display_balance(data, owner)),
                        ),
                        double_components(&feature, owner),
                    )
                };
                message
                    .edit(
                        &http,
                        serenity::EditMessage::new()
                            .embed(embed)
                            .components(components),
                    )
                    .await?;
            }
            "gambling:double:go" | "gambling:double:cashout" => {
                if let Some(failure) = prison_failure(data, owner) {
                    respond_ephemeral(ctx, &interaction, &failure).await?;
                    continue;
                }
                let message_text = {
                    let mut feature = data.gambling.lock().unwrap();
                    if interaction.data.custom_id == "gambling:double:go" {
                        feature.execute_double_go(&data.wallet, owner)
                    } else {
                        feature.execute_double_cashout(&data.wallet, owner)
                    }
                };
                last_result = Some(message_text);
                let (embed, components) = {
                    let mut feature = data.gambling.lock().unwrap();
                    (
                        feature.double_embed(
                            owner,
                            last_result.as_deref(),
                            Some(display_balance(data, owner)),
                        ),
                        double_components(&feature, owner),
                    )
                };
                update_panel(&http, &interaction, embed, components).await?;
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// ブラックジャック
// ---------------------------------------------------------------------------

fn blackjack_components(feature: &GamblingFeature, user_id: u64) -> Vec<CreateActionRow> {
    let active = feature.session_kind(user_id) == Some("blackjack");
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new("gambling:blackjack:start")
            .label("ベットして開始")
            .style(ButtonStyle::Primary)
            .disabled(active),
        CreateButton::new("gambling:blackjack:hit")
            .label("ヒット")
            .style(ButtonStyle::Success)
            .disabled(!active),
        CreateButton::new("gambling:blackjack:stand")
            .label("スタンド")
            .style(ButtonStyle::Secondary)
            .disabled(!active),
        CreateButton::new("gambling:blackjack:rules")
            .label("ルール")
            .style(ButtonStyle::Secondary),
    ])]
}

/// ブラックジャック（開始モーダル→ヒット／スタンド）。
/// TODO: 盤面画像は未配線のためテキスト表示（Python 版の画像化失敗時と同じ）。
#[poise::command(slash_command, rename = "blackjack")]
pub async fn blackjack(ctx: Context<'_>) -> Result<(), Error> {
    refund_orphaned(ctx.data());
    let owner = ctx.author().id.get();
    let data = ctx.data();
    let (embed, components) = {
        let mut feature = data.gambling.lock().unwrap();
        (
            feature.blackjack_embed(owner, None, Some(display_balance(data, owner))),
            blackjack_components(&feature, owner),
        )
    };
    let message =
        crate::features::panel_v2::send_panel_initial(ctx, embed, components, false).await?;
    run_blackjack_panel(ctx.serenity_context(), data, message, owner).await
}

/// blackjack パネルを既存メッセージで回す本体（/general・マネーパネル dispatch 用）。
async fn run_blackjack_panel(
    ctx: &serenity::Context,
    data: &Data,
    mut message: serenity::Message,
    owner: u64,
) -> Result<(), Error> {
    let mut last_result: Option<String> = None;
    loop {
        let Some(interaction) = wait_action(ctx, &message, owner).await else {
            // タイムアウト: 現在の表示のままボタンだけ無効化する
            // （Python 版 _disable_on_timeout 相当）。
            let (embed, components) = {
                let mut feature = data.gambling.lock().unwrap();
                (
                    feature.blackjack_embed(
                        owner,
                        last_result.as_deref(),
                        Some(display_balance(data, owner)),
                    ),
                    blackjack_components(&feature, owner),
                )
            };
            let _ = crate::shared::cv2::edit_message(
                &ctx.http,
                message.channel_id,
                message.id,
                &crate::shared::cv2::panel_edit_data_disabled_buttons(&embed, &components),
            )
            .await;
            return Ok(());
        };
        let http = ctx.http.clone();
        match interaction.data.custom_id.as_str() {
            "gambling:blackjack:rules" => {
                show_rules(&http, &interaction, "blackjack").await?;
            }
            "gambling:blackjack:start" => {
                if let Some(failure) = prison_failure(data, owner) {
                    respond_ephemeral(ctx, &interaction, &failure).await?;
                    continue;
                }
                let Some(submit) = prompt_modal(
                    ctx,
                    &interaction,
                    bet_modal("gambling:bet:blackjack", "ブラックジャック ベット"),
                    "gambling:bet:blackjack",
                    owner,
                )
                .await
                else {
                    continue;
                };
                let raw = crate::features::support::modal_value(&submit, "amount");
                let Some(amount) = parse_amount(&raw).filter(|value| *value > 0) else {
                    let _ = submit
                        .create_response(
                            &http,
                            CreateInteractionResponse::Message(
                                CreateInteractionResponseMessage::new()
                                    .content(invalid_amount_message())
                                    .ephemeral(true),
                            ),
                        )
                        .await;
                    continue;
                };
                let message_text = {
                    let mut feature = data.gambling.lock().unwrap();
                    feature.execute_blackjack_start(&data.wallet, owner, amount)
                };
                last_result = Some(message_text);
                submit
                    .create_response(
                        &http,
                        CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                    )
                    .await?;
                let (embed, components) = {
                    let mut feature = data.gambling.lock().unwrap();
                    (
                        feature.blackjack_embed(
                            owner,
                            last_result.as_deref(),
                            Some(display_balance(data, owner)),
                        ),
                        blackjack_components(&feature, owner),
                    )
                };
                message
                    .edit(
                        &http,
                        serenity::EditMessage::new()
                            .embed(embed)
                            .components(components),
                    )
                    .await?;
            }
            "gambling:blackjack:hit" | "gambling:blackjack:stand" => {
                if let Some(failure) = prison_failure(data, owner) {
                    respond_ephemeral(ctx, &interaction, &failure).await?;
                    continue;
                }
                let message_text = {
                    let mut feature = data.gambling.lock().unwrap();
                    if interaction.data.custom_id == "gambling:blackjack:hit" {
                        feature.execute_blackjack_hit(&data.wallet, owner).0
                    } else {
                        feature.execute_blackjack_stand(&data.wallet, owner)
                    }
                };
                last_result = Some(message_text);
                let (embed, components) = {
                    let mut feature = data.gambling.lock().unwrap();
                    (
                        feature.blackjack_embed(
                            owner,
                            last_result.as_deref(),
                            Some(display_balance(data, owner)),
                        ),
                        blackjack_components(&feature, owner),
                    )
                };
                update_panel(&http, &interaction, embed, components).await?;
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// ダイスベット
// ---------------------------------------------------------------------------

fn dice_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new("gambling:dice:roll")
            .label("🎲 ベットして振る")
            .style(ButtonStyle::Primary),
        CreateButton::new("gambling:dice:rules")
            .label("ルール")
            .style(ButtonStyle::Secondary),
    ])]
}

/// ダイスベット（モーダルで範囲・予想・ベットを入力して即抽選）。
#[poise::command(slash_command, rename = "dice")]
pub async fn gamble_dice(ctx: Context<'_>) -> Result<(), Error> {
    refund_orphaned(ctx.data());
    let owner = ctx.author().id.get();
    let data = ctx.data();
    let embed = {
        let feature = data.gambling.lock().unwrap();
        feature.dice_embed(None, Some(display_balance(data, owner)))
    };
    let message =
        crate::features::panel_v2::send_panel_initial(ctx, embed, dice_components(), false).await?;
    run_dice_panel(ctx.serenity_context(), data, message, owner).await
}

/// gamble_dice パネルを既存メッセージで回す本体（/general・マネーパネル dispatch 用）。
async fn run_dice_panel(
    ctx: &serenity::Context,
    data: &Data,
    mut message: serenity::Message,
    owner: u64,
) -> Result<(), Error> {
    let mut last_result: Option<String> = None;
    loop {
        let Some(interaction) = wait_action(ctx, &message, owner).await else {
            // タイムアウト: 現在の表示のままボタンだけ無効化する
            // （Python 版 _disable_on_timeout 相当）。
            let (embed, components) = {
                let feature = data.gambling.lock().unwrap();
                (
                    feature.dice_embed(last_result.as_deref(), Some(display_balance(data, owner))),
                    dice_components(),
                )
            };
            let _ = crate::shared::cv2::edit_message(
                &ctx.http,
                message.channel_id,
                message.id,
                &crate::shared::cv2::panel_edit_data_disabled_buttons(&embed, &components),
            )
            .await;
            return Ok(());
        };
        let http = ctx.http.clone();
        match interaction.data.custom_id.as_str() {
            "gambling:dice:rules" => {
                show_rules(&http, &interaction, "dice").await?;
            }
            "gambling:dice:roll" => {
                if let Some(failure) = prison_failure(data, owner) {
                    respond_ephemeral(ctx, &interaction, &failure).await?;
                    continue;
                }
                let modal = CreateModal::new("gambling:dice", "ダイスベット").components(vec![
                    CreateActionRow::InputText(
                        CreateInputText::new(InputTextStyle::Short, "範囲（最大値）", "max")
                            .placeholder("例: 6（5〜10000）")
                            .required(true),
                    ),
                    CreateActionRow::InputText(
                        CreateInputText::new(InputTextStyle::Short, "予想する数字", "number")
                            .placeholder("例: 3")
                            .required(true),
                    ),
                    CreateActionRow::InputText(
                        CreateInputText::new(InputTextStyle::Short, "ベット額 (AGO)", "bet")
                            .placeholder("例: 100")
                            .required(true),
                    ),
                ]);
                let Some(submit) =
                    prompt_modal(ctx, &interaction, modal, "gambling:dice", owner).await
                else {
                    continue;
                };
                let max_raw = crate::features::support::modal_value(&submit, "max");
                let number_raw = crate::features::support::modal_value(&submit, "number");
                let bet_raw = crate::features::support::modal_value(&submit, "bet");
                let parsed = parse_amount(&max_raw)
                    .zip(parse_amount(&number_raw))
                    .zip(parse_amount(&bet_raw))
                    .map(|((max, number), bet)| (max, number, bet))
                    .filter(|(max, number, bet)| *max > 0 && *number > 0 && *bet > 0);
                let Some((max, number, bet)) = parsed else {
                    let _ = submit
                        .create_response(
                            &http,
                            CreateInteractionResponse::Message(
                                CreateInteractionResponseMessage::new()
                                    .content(invalid_amount_message())
                                    .ephemeral(true),
                            ),
                        )
                        .await;
                    continue;
                };
                let message_text = {
                    let mut feature = data.gambling.lock().unwrap();
                    feature.execute_dice(&data.wallet, owner, max, number, bet)
                };
                last_result = Some(message_text);
                submit
                    .create_response(
                        &http,
                        CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                    )
                    .await?;
                let embed = {
                    let feature = data.gambling.lock().unwrap();
                    feature.dice_embed(last_result.as_deref(), Some(display_balance(data, owner)))
                };
                message
                    .edit(
                        &http,
                        serenity::EditMessage::new()
                            .embed(embed)
                            .components(dice_components()),
                    )
                    .await?;
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// ブラックジャック対決
// ---------------------------------------------------------------------------

fn duel_components(feature: &GamblingFeature, user_id: u64) -> Vec<CreateActionRow> {
    let own = feature.duel_of(user_id);
    let mut buttons = Vec::new();
    match &own {
        None => {
            buttons.push(
                CreateButton::new("gambling:duel:create")
                    .label("対決を作る")
                    .style(ButtonStyle::Primary),
            );
            for duel in feature.open_duels() {
                if let Ok(creator) = duel.creator.parse::<u64>() {
                    buttons.push(
                        CreateButton::new(format!("gambling:duel:join:{creator}"))
                            .label(format!("参加する（{} AGO）", duel.bet))
                            .style(ButtonStyle::Success),
                    );
                }
            }
        }
        Some(duel) if duel.state == crate::logic::game::gambling::DuelState::Waiting => {
            buttons.push(
                CreateButton::new("gambling:duel:cancel")
                    .label("取り消す")
                    .style(ButtonStyle::Danger),
            );
        }
        Some(duel) => {
            let uid = user_id.to_string();
            let total = duel
                .totals
                .iter()
                .find(|(id, _)| id == &uid)
                .map(|(_, total)| *total)
                .unwrap_or(0);
            let stood = duel.stood.contains(&uid);
            buttons.push(
                CreateButton::new("gambling:duel:hit")
                    .label("ヒット")
                    .style(ButtonStyle::Success)
                    .disabled(stood || total >= 21),
            );
            buttons.push(
                CreateButton::new("gambling:duel:stand")
                    .label("スタンド")
                    .style(ButtonStyle::Secondary)
                    .disabled(stood),
            );
            buttons.push(
                CreateButton::new("gambling:duel:cancel")
                    .label("中断する")
                    .style(ButtonStyle::Danger),
            );
        }
    }
    buttons.push(
        CreateButton::new("gambling:duel:rules")
            .label("ルール")
            .style(ButtonStyle::Secondary),
    );
    vec![CreateActionRow::Buttons(buttons)]
}

/// ブラックジャック対決（作成／参加／ヒット／スタンド／中断）。
#[poise::command(slash_command, rename = "bj-duel")]
pub async fn bj_duel(ctx: Context<'_>) -> Result<(), Error> {
    refund_orphaned(ctx.data());
    let owner = ctx.author().id.get();
    let data = ctx.data();
    let (embed, components) = {
        let feature = data.gambling.lock().unwrap();
        (
            feature.duel_embed(owner, None, Some(display_balance(data, owner))),
            duel_components(&feature, owner),
        )
    };
    let message =
        crate::features::panel_v2::send_panel_initial(ctx, embed, components, false).await?;
    run_duel_panel(ctx.serenity_context(), data, message, owner).await
}

/// bj_duel パネルを既存メッセージで回す本体（/general・マネーパネル dispatch 用）。
async fn run_duel_panel(
    ctx: &serenity::Context,
    data: &Data,
    mut message: serenity::Message,
    owner: u64,
) -> Result<(), Error> {
    // 初期表示は呼び出し側で済んでいるため、結果は各操作で必ず
    // 代入されてから読まれる（初期値 None は読まれない）。
    let mut last_result: Option<String>;
    loop {
        let Some(interaction) = wait_action(ctx, &message, owner).await else {
            // タイムアウト: 対決があれば中断する（Python 版
            // _cancel_duel_timeout。逮捕中でも中断は行われる）。
            let cancel_message = {
                let mut feature = data.gambling.lock().unwrap();
                feature.cancel_duel_for(&data.wallet, owner, true)
            };
            let embed = {
                let feature = data.gambling.lock().unwrap();
                feature.duel_embed(
                    owner,
                    Some(&cancel_message),
                    Some(display_balance(data, owner)),
                )
            };
            let _ = crate::shared::cv2::edit_message(
                &ctx.http,
                message.channel_id,
                message.id,
                &crate::shared::cv2::panel_edit_data(&embed, &[]),
            )
            .await;
            return Ok(());
        };
        let http = ctx.http.clone();
        let custom_id = interaction.data.custom_id.clone();
        if custom_id == "gambling:duel:rules" {
            show_rules(&http, &interaction, "bj_duel").await?;
            continue;
        }
        // 中断だけは逮捕中でも通す（Python 版も prison チェックなし）。
        if custom_id != "gambling:duel:cancel" {
            if let Some(failure) = prison_failure(data, owner) {
                respond_ephemeral(ctx, &interaction, &failure).await?;
                continue;
            }
        }
        if custom_id == "gambling:duel:create" {
            let Some(submit) = prompt_modal(
                ctx,
                &interaction,
                bet_modal("gambling:duel_create", "対決を作成"),
                "gambling:duel_create",
                owner,
            )
            .await
            else {
                continue;
            };
            let raw = crate::features::support::modal_value(&submit, "amount");
            let Some(amount) = parse_amount(&raw).filter(|value| *value > 0) else {
                let _ = submit
                    .create_response(
                        &http,
                        CreateInteractionResponse::Message(
                            CreateInteractionResponseMessage::new()
                                .content(invalid_amount_message())
                                .ephemeral(true),
                        ),
                    )
                    .await;
                continue;
            };
            let message_text = {
                let mut feature = data.gambling.lock().unwrap();
                feature.execute_duel_create(&data.wallet, owner, amount)
            };
            last_result = Some(message_text);
            submit
                .create_response(
                    &http,
                    CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                )
                .await?;
            let (embed, components) = {
                let feature = data.gambling.lock().unwrap();
                (
                    feature.duel_embed(
                        owner,
                        last_result.as_deref(),
                        Some(display_balance(data, owner)),
                    ),
                    duel_components(&feature, owner),
                )
            };
            message
                .edit(
                    &http,
                    serenity::EditMessage::new()
                        .embed(embed)
                        .components(components),
                )
                .await?;
            continue;
        }
        let message_text = {
            let mut feature = data.gambling.lock().unwrap();
            if let Some(creator) = custom_id.strip_prefix("gambling:duel:join:") {
                match creator.parse::<u64>() {
                    Ok(creator_id) => feature.execute_duel_join(&data.wallet, owner, creator_id),
                    Err(_) => continue,
                }
            } else {
                match custom_id.as_str() {
                    "gambling:duel:hit" => feature.execute_duel_hit(&data.wallet, owner),
                    "gambling:duel:stand" => feature.execute_duel_stand(&data.wallet, owner),
                    "gambling:duel:cancel" => feature.cancel_duel_for(&data.wallet, owner, false),
                    _ => continue,
                }
            }
        };
        last_result = Some(message_text);
        let (embed, components) = {
            let feature = data.gambling.lock().unwrap();
            (
                feature.duel_embed(
                    owner,
                    last_result.as_deref(),
                    Some(display_balance(data, owner)),
                ),
                duel_components(&feature, owner),
            )
        };
        update_panel(&http, &interaction, embed, components).await?;
    }
}

/// /general パネル・マネーパネルの dispatch からギャンブルパネルを
/// 開く入口（Python 版 GamblingCog.show_* 相当）。呼び出し側で
/// 元インタラクションを Defer 済みの前提で、チャンネルへ新規
/// メッセージとしてパネルを出し、そのまま操作ループを回す。
pub async fn open_from_panel(
    ctx: &serenity::Context,
    data: &Data,
    channel_id: serenity::ChannelId,
    owner: u64,
    game: &str,
) -> Result<(), Error> {
    refund_orphaned(data);
    let (embed, components) = {
        let mut feature = data.gambling.lock().unwrap();
        match game {
            "slot" => (
                feature.slot_embed(owner, None, Some(display_balance(data, owner)), None),
                slot_components(&feature, owner),
            ),
            "double" => (
                feature.double_embed(owner, None, Some(display_balance(data, owner))),
                double_components(&feature, owner),
            ),
            "blackjack" => (
                feature.blackjack_embed(owner, None, Some(display_balance(data, owner))),
                blackjack_components(&feature, owner),
            ),
            "dice" => (
                feature.dice_embed(None, Some(display_balance(data, owner))),
                dice_components(),
            ),
            _ => (
                feature.duel_embed(owner, None, Some(display_balance(data, owner))),
                duel_components(&feature, owner),
            ),
        }
    };
    let Ok(message) = crate::shared::cv2::send_message(
        &ctx.http,
        channel_id,
        &crate::shared::cv2::panel_data(&embed, &components),
    )
    .await
    else {
        return Ok(());
    };
    match game {
        "slot" => run_slot_panel(ctx, data, message, owner).await,
        "double" => run_double_panel(ctx, data, message, owner).await,
        "blackjack" => run_blackjack_panel(ctx, data, message, owner).await,
        "dice" => run_dice_panel(ctx, data, message, owner).await,
        _ => run_duel_panel(ctx, data, message, owner).await,
    }
}
