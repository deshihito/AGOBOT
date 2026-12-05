//! /general パネル配線（原本: src/core/general/entry.py の
//! GeneralPanelView + dispatch_general）。
//!
//! ジャンルセレクト＋アクションセレクト（25件ページング）の統合パネル。
//! dispatch は原本の分岐順に倣い、各機能の既存パネル/実行関数へ接続する。
//! weather / garden / fujo_* / role_shop* / translation_settings /
//! server_ranking / shortcut_manage / meme 系 / fast_html / bg_cutout は
//! バッチ BF で接続済み。ギャンブル系も gambling::open_from_panel
//! 経由で接続済み。未配線の値は
//! 「この機能は現在利用できません。」を返す。

use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateAttachment, CreateButton,
    CreateEmbed, CreateInputText, CreateInteractionResponse, CreateInteractionResponseMessage,
    CreateMessage, CreateModal, CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption,
    InputTextStyle, Message,
};

use super::econ::{disable_components, now_secs, wait_owner_action};
use super::{
    ai, ai_ui, bg_cutout, circulation, exp, fast_html, garden, items, market, meme, miq,
    money_panel, omikuji, optout, pay, role_shop, seizon, server_ranking, shortcuts, translation,
    weather, workshop,
};
use crate::features::action_source::ActionSource;
use crate::features::game::lobby::respond_ephemeral;
use crate::features::game::party::modal_field;
use crate::features::game::{clan, gacha, hub, prison_block, rta, zeta};
use crate::features::{Context, Data, Error};
use crate::logic::general::common::{genre_label, is_money_prison_blocked, money_panel_category};
use crate::logic::general::items::PRISON_MINER_ITEM;
use crate::logic::general::panel::{
    general_action_pages, general_panel_genres, genre_option_description, GeneralPanelState,
};
use crate::logic::general::story54::{char_count, count_feedback, normalize_text};

const PANEL_TIMEOUT: Duration = Duration::from_secs(600);
const UNAVAILABLE: &str = "この機能は現在利用できません。";

/// 旧 RTA ボード ID 互換プリセット（Python 版 RTA_BOARD_PRESETS）。
fn rta_preset(value: &str) -> Option<(bool, rta::BoardScope)> {
    match value {
        "bump_leaderboard" | "up_leaderboard" => Some((false, rta::BoardScope::Local)),
        "bump_global_leaderboard" | "up_global_leaderboard" => {
            Some((false, rta::BoardScope::Global))
        }
        "bump_slowest" | "up_slowest" => Some((true, rta::BoardScope::Local)),
        "bump_global_slowest" | "up_global_slowest" => Some((true, rta::BoardScope::Global)),
        _ => None,
    }
}

pub fn panel_embed(state: &GeneralPanelState) -> CreateEmbed {
    let description = match &state.genre {
        Some(genre) => {
            let (label, _) = genre_label(genre).unwrap_or(("", ""));
            format!("ジャンル: **{label}**\n機能を選んでください。")
        }
        None => "ジャンルを選んでください。".to_string(),
    };
    CreateEmbed::new()
        .title("一般機能")
        .description(description)
        .color(0xFFFFFF)
}

/// ワープボタンのラベル（Python 版 panel_warps の対象ジャンル名解決）。
pub fn warp_button_label(warp: &crate::logic::panel_warps::PanelWarp) -> String {
    match warp.to_root {
        "general" => match warp.to_genre {
            Some(genre) => genre_label(genre).map(|(label, _)| label).unwrap_or(genre),
            None => "一般機能",
        }
        .to_string(),
        "support" => match warp.to_genre {
            Some(genre) => crate::logic::support::common::SUPPORT_GENRES
                .iter()
                .find(|(id, _, _)| *id == genre)
                .map(|(_, label, _)| *label)
                .unwrap_or(genre),
            None => "サポート",
        }
        .to_string(),
        "game" => "ゲーム".to_string(),
        "vc" => "VC".to_string(),
        _ => warp.to_root.to_string(),
    }
}

/// ジャンルワープのボタン行（Python 版 PanelLayoutView の
/// genre スコープワープ。対象が無ければ None）。
fn warp_row(state: &GeneralPanelState) -> Option<CreateActionRow> {
    let warps =
        crate::logic::panel_warps::warps_from_scope("general", state.genre.as_deref(), "genre");
    if warps.is_empty() {
        return None;
    }
    let buttons: Vec<CreateButton> = warps
        .iter()
        .map(|warp| {
            CreateButton::new(crate::logic::panel_warps::warp_custom_id("general", warp))
                .label(format!("↗ {}", warp_button_label(warp)))
                .style(ButtonStyle::Secondary)
        })
        .collect();
    Some(CreateActionRow::Buttons(buttons))
}

pub fn panel_components(state: &GeneralPanelState) -> Vec<CreateActionRow> {
    let genre_options: Vec<CreateSelectMenuOption> = general_panel_genres(state.shortcut_mode)
        .iter()
        .map(|genre| {
            let (label, _) = genre_label(genre).unwrap_or(("", ""));
            CreateSelectMenuOption::new(label, *genre)
                .description(genre_option_description(genre, state.shortcut_mode))
                .default_selection(state.genre.as_deref() == Some(*genre))
        })
        .collect();
    let mut rows = vec![CreateActionRow::SelectMenu(
        CreateSelectMenu::new(
            "panel:general:genre",
            CreateSelectMenuKind::String {
                options: genre_options,
            },
        )
        .placeholder("ジャンルを選択してください"),
    )];
    let pages = match &state.genre {
        Some(genre) => general_action_pages(genre, state.shortcut_mode),
        None => vec![Vec::new()],
    };
    let page = state.clamped_page();
    let actions = pages.get(page).cloned().unwrap_or_default();
    let action_options: Vec<CreateSelectMenuOption> = if actions.is_empty() {
        vec![CreateSelectMenuOption::new(
            "ジャンルを選んでください",
            "none",
        )]
    } else {
        actions
            .iter()
            .map(|(label, value)| CreateSelectMenuOption::new(*label, *value))
            .collect()
    };
    rows.push(CreateActionRow::SelectMenu(
        CreateSelectMenu::new(
            "panel:general:action",
            CreateSelectMenuKind::String {
                options: action_options,
            },
        )
        .placeholder("機能を選択してください")
        .disabled(actions.is_empty()),
    ));
    // ページ送り（Python 版は「◀ 前へ」「次へ ▶」）。
    rows.push(CreateActionRow::Buttons(vec![
        CreateButton::new("panel:general:action_prev")
            .label("◀ 前へ")
            .style(ButtonStyle::Secondary)
            .disabled(page == 0),
        CreateButton::new("panel:general:action_next")
            .label("次へ ▶")
            .style(ButtonStyle::Secondary)
            .disabled(page + 1 >= pages.len()),
    ]));
    if let Some(row) = warp_row(state) {
        rows.push(row);
    }
    // ショートカット登録/決定（Python 版 PanelActionView の row=4）。
    if state.shortcut_mode {
        rows.push(CreateActionRow::Buttons(vec![
            CreateButton::new("panel:general:register")
                .label("⭐ ショートカットに登録")
                .style(ButtonStyle::Secondary),
            CreateButton::new("panel:general:commit")
                .label("決定")
                .style(ButtonStyle::Success),
        ]));
    } else {
        rows.push(CreateActionRow::Buttons(vec![CreateButton::new(
            "panel:general:register",
        )
        .label("⭐ ショートカットに登録")
        .style(ButtonStyle::Secondary)]));
    }
    rows
}

/// 一般機能の操作パネルを表示します
///
/// 一般機能パネル。Python 版 /general は引数なし（ジャンル選択は
/// パネル内で行う）ため、スラッシュ引数は持たない。
#[poise::command(slash_command)]
pub async fn general(ctx: Context<'_>) -> Result<(), Error> {
    let data = ctx.data();
    let http = ctx.serenity_context();
    let owner = ctx.author().id.get();
    let state = GeneralPanelState::new(None, None, None, false);
    let message = crate::features::panel_v2::send_panel_initial(
        ctx,
        panel_embed(&state),
        panel_components(&state),
        true,
    )
    .await?;
    drive_panel(http, data, message, owner, state).await
}

/// パネルの操作ループ。状態は Data の台帳と同期し、ワープで別パネルに
/// 差し替わった場合は台帳側の状態に乗り換える（バッチ BT）。
pub async fn drive_panel(
    http: &serenity::Context,
    data: &Data,
    message: Message,
    owner: u64,
    initial: GeneralPanelState,
) -> Result<(), Error> {
    let shard = http.shard.clone();
    let mut initial = initial;
    initial.owner_id = owner;
    save_panel_state(data, message.id.get(), initial);
    data.live_panels.lock().unwrap().insert(message.id.get());
    loop {
        let Some(interaction) =
            wait_owner_action(http, &shard, &message, owner, PANEL_TIMEOUT).await
        else {
            data.live_panels.lock().unwrap().remove(&message.id.get());
            disable_components(http, &message).await;
            return Ok(());
        };
        // 台帳の最新状態で処理する（ワープ着地で差し替わっている場合）。
        let mut state = load_panel_state(data, message.id.get())
            .unwrap_or_else(|| GeneralPanelState::new(None, None, None, false));
        state.owner_id = owner;
        let custom_id = interaction.data.custom_id.clone();
        if custom_id.starts_with("panel:general:warp_") {
            data.live_panels.lock().unwrap().remove(&message.id.get());
            handle_warp(http, data, &interaction, &custom_id).await;
            return Ok(());
        }
        match custom_id.as_str() {
            "panel:general:genre" => {
                if let serenity::ComponentInteractionDataKind::StringSelect { values } =
                    &interaction.data.kind
                {
                    if let Some(value) = values.first() {
                        state.genre = Some(value.clone());
                        state.action_page = 0;
                    }
                }
                save_panel_state(data, message.id.get(), state.clone());
                crate::shared::cv2::respond_update(
                    &http.http,
                    &interaction,
                    &crate::shared::cv2::panel_edit_data(
                        &panel_embed(&state),
                        &panel_components(&state),
                    ),
                )
                .await?;
            }
            "panel:general:action_prev" | "panel:general:action_next" => {
                if custom_id == "panel:general:action_prev" {
                    state.action_page = state.action_page.saturating_sub(1);
                } else {
                    state.action_page += 1;
                }
                state.action_page = state.clamped_page();
                save_panel_state(data, message.id.get(), state.clone());
                crate::shared::cv2::respond_update(
                    &http.http,
                    &interaction,
                    &crate::shared::cv2::panel_edit_data(
                        &panel_embed(&state),
                        &panel_components(&state),
                    ),
                )
                .await?;
            }
            "panel:general:action" => {
                let value = match &interaction.data.kind {
                    serenity::ComponentInteractionDataKind::StringSelect { values } => {
                        values.first().cloned()
                    }
                    _ => None,
                };
                if let Some(value) = value {
                    if value != "none" {
                        state.action = Some(value.clone());
                        save_panel_state(data, message.id.get(), state.clone());
                        let source =
                            crate::features::action_source::ActionSource::Component(&interaction);
                        dispatch(http, data, &source, &value).await?;
                    }
                }
            }
            "panel:general:register" => {
                shortcuts::begin_shortcut_registration(
                    http,
                    data,
                    &interaction,
                    "general",
                    state.action.clone(),
                    state.shortcut_mode,
                )
                .await;
            }
            "panel:general:commit"
                if super::quick::handle_panel_commit(http, data, &interaction, &state).await =>
            {
                data.live_panels.lock().unwrap().remove(&message.id.get());
                data.general_panels
                    .lock()
                    .unwrap()
                    .remove(&message.id.get());
                disable_components(http, &message).await;
                return Ok(());
            }
            _ => {}
        }
    }
}

/// パネル状態を台帳へ保存する。
pub fn save_panel_state(data: &Data, message_id: u64, state: GeneralPanelState) {
    data.general_panels
        .lock()
        .unwrap()
        .insert(message_id, state);
}

/// パネル状態を台帳から読む。
pub fn load_panel_state(data: &Data, message_id: u64) -> Option<GeneralPanelState> {
    data.general_panels
        .lock()
        .unwrap()
        .get(&message_id)
        .cloned()
}

/// ジャンルワープの着地（現在のメッセージを対象パネルへ差し替え、
/// 対象側の状態を台帳へ登録する。Python 版 build_warp_panel 相当）。
pub async fn handle_warp(
    http: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    custom_id: &str,
) {
    let Some((to_root, to_genre)) = crate::logic::panel_warps::parse_warp_target(custom_id) else {
        return;
    };
    crate::features::panel_open::land_warp(http, data, interaction, to_root, to_genre).await;
}

/// 他パネル・復旧経路から /general パネルを ephemeral で開き直し、
/// 状態駆動で操作を続けられるようにする（バッチ BT）。
pub async fn open_panel_ephemeral_state(
    http: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    genre: Option<&str>,
    owner: u64,
) -> bool {
    let mut state = GeneralPanelState::new(genre, None, None, false);
    state.owner_id = owner;
    let Some(message) = crate::features::panel_v2::respond_panel_ephemeral(
        http,
        interaction,
        &panel_embed(&state),
        &panel_components(&state),
    )
    .await
    else {
        return false;
    };
    save_panel_state(data, message.id.get(), state);
    true
}

/// 状態駆動のフォールバック処理（panel_recovery 経由、バッチ BT）。
/// 生存コレクタがある間はグローバル側では処理しない。
pub async fn handle_component(
    http: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) -> bool {
    let message_id = interaction.message.id.get();
    if data.live_panels.lock().unwrap().contains(&message_id) {
        return true;
    }
    let Some(mut state) = load_panel_state(data, message_id) else {
        return false;
    };
    if interaction.user.id.get() != state.owner_id {
        let _ = respond_ephemeral(http, interaction, "これは他の人のパネルです。").await;
        return true;
    }
    let custom_id = interaction.data.custom_id.clone();
    if custom_id.starts_with("panel:general:warp_") {
        handle_warp(http, data, interaction, &custom_id).await;
        return true;
    }
    match custom_id.as_str() {
        "panel:general:genre" => {
            if let serenity::ComponentInteractionDataKind::StringSelect { values } =
                &interaction.data.kind
            {
                if let Some(value) = values.first() {
                    state.genre = Some(value.clone());
                    state.action_page = 0;
                }
            }
            save_panel_state(data, message_id, state.clone());
            let _ = crate::shared::cv2::respond_update(
                &http.http,
                interaction,
                &crate::shared::cv2::panel_edit_data(
                    &panel_embed(&state),
                    &panel_components(&state),
                ),
            )
            .await;
        }
        "panel:general:action_prev" | "panel:general:action_next" => {
            if custom_id == "panel:general:action_prev" {
                state.action_page = state.action_page.saturating_sub(1);
            } else {
                state.action_page += 1;
            }
            state.action_page = state.clamped_page();
            save_panel_state(data, message_id, state.clone());
            let _ = crate::shared::cv2::respond_update(
                &http.http,
                interaction,
                &crate::shared::cv2::panel_edit_data(
                    &panel_embed(&state),
                    &panel_components(&state),
                ),
            )
            .await;
        }
        "panel:general:action" => {
            let value = match &interaction.data.kind {
                serenity::ComponentInteractionDataKind::StringSelect { values } => {
                    values.first().cloned()
                }
                _ => None,
            };
            if let Some(value) = value {
                if value != "none" {
                    state.action = Some(value.clone());
                    save_panel_state(data, message_id, state.clone());
                    let source =
                        crate::features::action_source::ActionSource::Component(interaction);
                    let _ = dispatch(http, data, &source, &value).await;
                }
            }
        }
        "panel:general:register" => {
            shortcuts::begin_shortcut_registration(
                http,
                data,
                interaction,
                "general",
                state.action.clone(),
                state.shortcut_mode,
            )
            .await;
        }
        "panel:general:commit" => {
            if super::quick::handle_panel_commit(http, data, interaction, &state).await {
                data.general_panels.lock().unwrap().remove(&message_id);
                disable_components(http, &interaction.message).await;
            }
        }
        _ => return false,
    }
    true
}

/// dispatch_general（Python 版 entry.py の分岐順）。
/// EXP ステータスパネルの操作ループ（Python 版 ExpStatusView）。
/// 「公開で出す」で同じ内容を公開メッセージとして出し直す。
async fn drive_exp_status(
    http: &serenity::Context,
    data: &Data,
    message: Message,
    guild_id: u64,
    owner: u64,
    author_name: String,
) -> Result<(), Error> {
    let shard = http.shard.clone();
    loop {
        let Some(interaction) =
            super::econ::wait_owner_action(http, &shard, &message, owner, PANEL_TIMEOUT).await
        else {
            let embed = exp::status_embed(&data.exp.lock().unwrap().get(guild_id, owner));
            super::econ::disable_panel_v2(http, &message, &embed, &exp::status_components()).await;
            return Ok(());
        };
        if interaction.data.custom_id == "exp:share" {
            let (embed, png) =
                exp::build_status_panel(http, data, guild_id, owner, &author_name).await;
            let mut public = CreateMessage::new().embed(embed);
            if let Some(png) = png {
                public = public.add_file(CreateAttachment::bytes(png, exp::CARD_FILENAME));
            }
            match message.channel_id.send_message(http, public).await {
                Ok(_) => {
                    super::econ::followup_text_ephemeral(
                        http,
                        &interaction,
                        "EXP状況をチャンネルに公開しました。",
                    )
                    .await?;
                }
                Err(_) => {
                    super::econ::followup_text_ephemeral(
                        http,
                        &interaction,
                        "公開できるチャンネルがありません。",
                    )
                    .await?;
                }
            }
        }
    }
}

/// EXP ランキングパネルの操作ループ（Python 版 ExpRankingView）。
/// 軸・範囲・ページ・自分の順位の操作を CV2 のまま受け付ける。
async fn drive_exp_ranking(
    http: &serenity::Context,
    data: &Data,
    message: Message,
    guild_id: Option<u64>,
) -> Result<(), Error> {
    let shard = http.shard.clone();
    let mut axis = "general".to_string();
    let mut scope_guild = true;
    let mut page = 0usize;
    let mut rival_text: Option<String> = None;
    let mut highlight: Option<u64> = None;
    let mut stream = Box::pin(
        message
            .await_component_interactions(&shard)
            .timeout(PANEL_TIMEOUT)
            .stream(),
    );
    use poise::futures_util::StreamExt;
    while let Some(interaction) = stream.next().await {
        let custom_id = interaction.data.custom_id.as_str();
        match custom_id {
            "exp_rank:axis_general" | "exp_rank:axis_chat" | "exp_rank:axis_vc" => {
                axis = custom_id.trim_start_matches("exp_rank:axis_").to_string();
                rival_text = None;
                highlight = None;
                page = 0;
            }
            "exp_rank:scope_guild" => {
                scope_guild = true;
                rival_text = None;
                highlight = None;
                page = 0;
            }
            "exp_rank:scope_all" => {
                scope_guild = false;
                rival_text = None;
                highlight = None;
                page = 0;
            }
            "exp_rank:prev" => {
                page = page.saturating_sub(1);
            }
            "exp_rank:next" => {
                page += 1;
            }
            "exp_rank:my_rank" => {
                let uid = interaction.user.id.get();
                highlight = Some(uid);
                let rows = {
                    let store = data.exp.lock().unwrap();
                    exp::build_rows(&store, &axis, if scope_guild { guild_id } else { None })
                };
                match rows.iter().find(|row| row.user_id == uid) {
                    None => {
                        rival_text = Some(
                            "あなたはまだこのランキングにデータがありません。チャットやVCで活動するとEXPが貯まります。"
                                .to_string(),
                        );
                    }
                    Some(me) => {
                        if me.rank == 1 {
                            rival_text = Some(format!("あなたは {} 位で首位です。", me.rank));
                        } else {
                            let above = rows[me.rank - 2];
                            let name =
                                match serenity::UserId::new(above.user_id).to_user(http).await {
                                    Ok(user) => user.global_name.clone().unwrap_or(user.name),
                                    Err(_) => "ライバル".to_string(),
                                };
                            rival_text = Some(format!(
                                "あなたは {} 位。真上の {} まであと {} EXP です。",
                                me.rank,
                                name,
                                crate::logic::general::wallet::fmt_thousands(
                                    above.value - me.value
                                )
                            ));
                            page = (me.rank - 1) / exp::PAGE_SIZE;
                        }
                    }
                }
            }
            _ => continue,
        }
        let (embed, png, total_pages, fixed_page) = exp::ranking_panel(
            http,
            data,
            &axis,
            scope_guild,
            guild_id,
            page,
            rival_text.as_deref(),
            highlight,
        )
        .await;
        page = fixed_page;
        let files: Vec<CreateAttachment> = png
            .map(|bytes| CreateAttachment::bytes(bytes, exp::BOARD_FILENAME))
            .into_iter()
            .collect();
        crate::shared::cv2::respond_update_with_files(
            &http.http,
            &interaction,
            &crate::shared::cv2::panel_edit_data(
                &embed,
                &exp::ranking_components(&axis, scope_guild, page, total_pages),
            ),
            files,
        )
        .await?;
    }
    let (embed, png, total_pages, page) = exp::ranking_panel(
        http,
        data,
        &axis,
        scope_guild,
        guild_id,
        page,
        rival_text.as_deref(),
        highlight,
    )
    .await;
    let files: Vec<CreateAttachment> = png
        .map(|bytes| CreateAttachment::bytes(bytes, exp::BOARD_FILENAME))
        .into_iter()
        .collect();
    let _ = crate::shared::cv2::edit_message_with_files(
        &http.http,
        message.channel_id,
        message.id,
        &crate::shared::cv2::panel_edit_data_disabled_buttons(
            &embed,
            &exp::ranking_components(&axis, scope_guild, page, total_pages),
        ),
        files,
    )
    .await;
    Ok(())
}

/// サブパネルを Components V2 でチャンネルへ新規送信する
/// （Python 版の各 View が as_panel_v2 経由で送られるのと同じ形）。
async fn send_sub_panel(
    http: &serenity::Context,
    channel_id: serenity::ChannelId,
    embed: &CreateEmbed,
    components: &[CreateActionRow],
) -> Option<Message> {
    crate::shared::cv2::send_message(
        &http.http,
        channel_id,
        &crate::shared::cv2::panel_data(embed, components),
    )
    .await
    .ok()
}

/// サブパネルを CV2＋ファイル付きで送る（パネル画像の同梱用）。
async fn send_sub_panel_with_files(
    http: &serenity::Context,
    channel_id: serenity::ChannelId,
    embed: &CreateEmbed,
    components: &[CreateActionRow],
    files: Vec<CreateAttachment>,
) -> Option<Message> {
    if files.is_empty() {
        return send_sub_panel(http, channel_id, embed, components).await;
    }
    crate::shared::cv2::send_message_with_files(
        &http.http,
        channel_id,
        &crate::shared::cv2::panel_data(embed, components),
        files,
    )
    .await
    .ok()
}

pub async fn dispatch(
    http: &serenity::Context,
    data: &Data,
    source: &ActionSource<'_>,
    value: &str,
) -> Result<(), Error> {
    let owner = source.user_id();
    let channel_id = source.channel_id();
    let guild_id = source.guild_id().map(|g| g.get()).unwrap_or(0);

    // ---- BOT fixer のコマンド制限（Python 版 dispatch_general の guard） ----
    let action_id = format!("general:{value}");
    if !crate::features::support::guard::guard_source(http, data, source, &action_id).await {
        return Ok(());
    }
    // 利用履歴の記録（Python 版 _record_dispatch_history 相当）。
    if source.guild_id().is_some() {
        super::quick::record_action_usage(data, guild_id as i64, owner as i64, &action_id);
    }

    // ---- ZetaModoki ----
    match value {
        "zetamodoki" => return zeta::open_start(http, data, source, owner).await,
        "zeta_register" => return zeta::open_register(http, data, source, owner).await,
        "zeta_manage" => return zeta::open_manage(http, data, source, owner).await,
        "zeta_reset" => return zeta::do_reset(http, data, source).await,
        _ => {}
    }
    // ---- おみくじ ----
    if value == "omikuji" {
        // Python 版 open_panel: クールダウン中は ephemeral で案内し、
        // それ以外は結果画像を公開投稿する（言語設定は不問）。
        if !omikuji::check_and_mark(data, guild_id, owner) {
            source
                .respond_ephemeral(http, "今日のおみくじは表示済みです（結果は一日同じです）。")
                .await?;
            return Ok(());
        }
        let fortune = omikuji::draw_for(guild_id, owner, &omikuji::jst_today());
        let name = source.display_name();
        let (content, embed, files) = match omikuji::render_omikuji_image(&fortune) {
            Some((bytes, filename)) => (
                Some(format!("{name} のおみくじ")),
                None,
                vec![CreateAttachment::bytes(bytes, filename)],
            ),
            None => (
                None,
                Some(omikuji::fortune_embed(&fortune, &name)),
                Vec::new(),
            ),
        };
        source
            .respond_with(http, content, embed, Vec::new(), files, false)
            .await;
        return Ok(());
    }
    // ---- MIQ ----
    if value == "miq_settings" {
        let (embed, rows) = miq::settings_panel_for(data, owner);
        if let Some(message) = source
            .respond_cv2(http, &crate::shared::cv2::panel_data(&embed, &rows), true)
            .await
        {
            miq::register_panel(data, message.id.get(), owner, miq::PanelKind::Settings);
        }
        return Ok(());
    }
    if value == "miq_refuse" {
        let (embed, rows) = miq::refuse_panel_for(data, owner);
        if let Some(message) = source
            .respond_cv2(http, &crate::shared::cv2::panel_data(&embed, &rows), false)
            .await
        {
            miq::register_panel(data, message.id.get(), owner, miq::PanelKind::Refuse);
        }
        return Ok(());
    }
    if value == "miq_create" {
        return miq::open_create_modal(http, data, source).await;
    }
    // ---- 54字の物語（モーダル） ----
    if value == "story54" {
        let modal = CreateModal::new("general:story54", "54字の物語").components(vec![
            CreateActionRow::InputText(
                CreateInputText::new(InputTextStyle::Paragraph, "文章（54字ぴったり）", "text")
                    .max_length(200)
                    .required(true),
            ),
        ]);
        if let Some(submit) = source
            .prompt_modal(http, modal, "general:story54", 300)
            .await
        {
            let text = modal_field(&submit, "text");
            let normalized = normalize_text(&text);
            if let Some(feedback) = count_feedback(char_count(&text)) {
                let _ =
                    crate::features::game::party::respond_modal_ephemeral(http, &submit, &feedback)
                        .await;
            } else {
                let mut response = CreateInteractionResponseMessage::new();
                match super::story54::render_story54_png(&normalized) {
                    Some(png) => {
                        response = response.add_file(CreateAttachment::bytes(png, "story54.png"));
                    }
                    None => {
                        response = response.content(format!(
                            "```\n{}\n```",
                            super::story54::render_grid(&normalized)
                        ));
                    }
                }
                let _ = submit
                    .create_response(http, CreateInteractionResponse::Message(response))
                    .await;
            }
        }
        return Ok(());
    }
    // ---- AI チャット（モーダルでプロンプト入力） ----
    if value == "ai_chat" {
        let modal = CreateModal::new("general:ai_chat", "AIチャット").components(vec![
            CreateActionRow::InputText(
                CreateInputText::new(InputTextStyle::Paragraph, "プロンプト", "prompt")
                    .max_length(2000)
                    .required(true),
            ),
        ]);
        if let Some(submit) = source
            .prompt_modal(http, modal, "general:ai_chat", 300)
            .await
        {
            let prompt = modal_field(&submit, "prompt");
            let _ = submit
                .create_response(
                    http,
                    CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                )
                .await;
            match ai::panel_chat(&data.ai, owner, &prompt).await {
                Ok((embed, attachment)) => {
                    let mut followup =
                        serenity::CreateInteractionResponseFollowup::new().embed(embed);
                    if let Some(attachment) = attachment {
                        followup = followup.add_file(attachment);
                    }
                    let _ = submit.create_followup(http, followup).await;
                }
                Err(message) => {
                    let _ = submit
                        .create_followup(
                            http,
                            serenity::CreateInteractionResponseFollowup::new()
                                .content(message)
                                .ephemeral(true),
                        )
                        .await;
                }
            }
        }
        return Ok(());
    }
    // ---- EXP ----
    // Python 版 entry.py どおり: 先に ACK し、カード/ボード画像つきの
    // パネルを Components V2 の followup で出す（公開メッセージ）。
    if value == "exp_status" {
        source.defer(http).await?;
        let author_name = source
            .user()
            .global_name
            .clone()
            .unwrap_or_else(|| source.user().name.clone());
        let (embed, png) = exp::build_status_panel(http, data, guild_id, owner, &author_name).await;
        let files: Vec<CreateAttachment> = png
            .map(|bytes| CreateAttachment::bytes(bytes, exp::CARD_FILENAME))
            .into_iter()
            .collect();
        let Some(message) = source
            .followup_cv2(
                http,
                &crate::shared::cv2::panel_data(&embed, &exp::status_components()),
                files,
            )
            .await
        else {
            return Ok(());
        };
        drive_exp_status(http, data, message, guild_id, owner, author_name).await?;
        return Ok(());
    }
    if value == "exp_ranking" {
        source.defer(http).await?;
        let (embed, png, total_pages, page) =
            exp::ranking_panel(http, data, "general", true, Some(guild_id), 0, None, None).await;
        let files: Vec<CreateAttachment> = png
            .map(|bytes| CreateAttachment::bytes(bytes, exp::BOARD_FILENAME))
            .into_iter()
            .collect();
        let Some(message) = source
            .followup_cv2(
                http,
                &crate::shared::cv2::panel_data(
                    &embed,
                    &exp::ranking_components("general", true, page, total_pages),
                ),
                files,
            )
            .await
        else {
            return Ok(());
        };
        drive_exp_ranking(http, data, message, Some(guild_id)).await?;
        return Ok(());
    }
    if value == "activity_board" {
        // サーバー活動ボード（Python 版 ActivityBoardView、公開表示）。
        let embed = activity_board_embed(http, data, guild_id).await;
        source
            .respond_with(http, None, Some(embed), Vec::new(), Vec::new(), false)
            .await;
        return Ok(());
    }
    // ---- 日報トグルとランキング（バッチ BI、元: entry.py） ----
    if value == "daily_report" {
        let enabled = crate::features::support::runtime::toggle_daily_report(data, owner);
        source
            .respond_ephemeral(http, daily_report_message(enabled))
            .await?;
        return Ok(());
    }
    if value == "coin_leaderboard" {
        let (embed, file) = coin_leaderboard_panel(http, data, owner).await;
        let files: Vec<CreateAttachment> = file.into_iter().collect();
        source
            .respond_with(http, None, Some(embed), Vec::new(), files, true)
            .await;
        return Ok(());
    }
    if value == "asset_leaderboard" {
        let (embed, file) = asset_leaderboard_panel(http, data, owner).await;
        let files: Vec<CreateAttachment> = file.into_iter().collect();
        source
            .respond_with(http, None, Some(embed), Vec::new(), files, true)
            .await;
        return Ok(());
    }
    if value == "rankings" {
        return open_rankings(http, data, source, owner).await;
    }
    // ---- 逮捕中ブロック（マネー系実行アクション） ----
    if is_money_prison_blocked(value) {
        if let Some(block) = prison_block(data, owner) {
            let mining_exception = value == "mining" && {
                let mut items_store = data.items.lock().unwrap();
                items_store.count(&owner.to_string(), PRISON_MINER_ITEM, now_secs()) > 0
            };
            if !mining_exception {
                source.respond_ephemeral(http, &block).await?;
                return Ok(());
            }
        }
    }
    // ---- マネーパネル（カテゴリ指定） ----
    if let Some(category) = money_panel_category(value) {
        return money_panel::open_panel(http, data, source, category).await;
    }
    // ---- ギャンブル（Python 版 GamblingCog.show_* への委譲） ----
    if matches!(value, "slot" | "double" | "blackjack" | "dice" | "bj_duel") {
        source.defer(http).await?;
        return crate::features::game::gambling::open_from_panel(
            http, data, channel_id, owner, value,
        )
        .await;
    }
    // ---- 直接実行系 ----
    match value {
        "starter_claim" => {
            source
                .respond_ephemeral(http, &money_panel::claim_starter(data, owner))
                .await?;
            return Ok(());
        }
        "daily_bonus_claim" => {
            source
                .respond_ephemeral(http, &money_panel::claim_daily_bonus(data, owner))
                .await?;
            return Ok(());
        }
        "jailbreak" => {
            source
                .respond_ephemeral(http, &hub::jailbreak_message(data, owner))
                .await?;
            return Ok(());
        }
        "box_open" => {
            source
                .respond_ephemeral(http, &items::execute_open_boxes(data, owner))
                .await?;
            return Ok(());
        }
        "workshop_claim" => {
            source
                .respond_ephemeral(http, &workshop::execute_claim(data, owner))
                .await?;
            return Ok(());
        }
        "status" => {
            let status = money_panel::collect_status(data, owner);
            source
                .respond_with(
                    http,
                    None,
                    Some(money_panel::status_embed(&status)),
                    Vec::new(),
                    Vec::new(),
                    true,
                )
                .await;
            return Ok(());
        }
        "pay" => return pay::open_pay_modal(http, data, source).await,
        _ => {}
    }
    // ---- パネルを開く系（Defer → チャンネルへ新規メッセージ） ----
    match value {
        "gacha" => {
            source.defer(http).await?;
            if let Some(sub) = send_sub_panel(
                http,
                channel_id,
                &gacha::summary_embed(data, owner),
                &gacha::gacha_components(),
            )
            .await
            {
                gacha::drive_gacha_panel(http, data, sub, owner).await?;
            }
        }
        "gacha_party" => {
            gacha::drive_party_panel(http, data, source, owner).await?;
        }
        "clan" | "clan_manage" => {
            source.defer(http).await?;
            if let Some(sub) = send_sub_panel(
                http,
                channel_id,
                &clan::clan_embed(data, owner),
                &clan::clan_components(data, owner),
            )
            .await
            {
                clan::drive_clan_panel(http, data, sub, owner).await?;
            }
        }
        "items" => {
            source.defer(http).await?;
            let (embed, attachment) = items::items_embed_with_image(&data.items, owner, now_secs());
            let files: Vec<CreateAttachment> = attachment.into_iter().collect();
            if let Some(sub) = send_sub_panel_with_files(
                http,
                channel_id,
                &embed,
                &items::items_components(),
                files,
            )
            .await
            {
                items::drive_items_panel(http, data, sub, owner).await?;
            }
        }
        "item_buy" => {
            items::run_pick_flow(http, data, source, "buy").await?;
        }
        "item_use" => {
            items::run_pick_flow(http, data, source, "use").await?;
        }
        "item_sell" => {
            items::run_sell_modal(http, data, source).await?;
        }
        "workshop" => {
            source.defer(http).await?;
            let (embed, png) = workshop::workshop_embed_with_image(data, owner, now_secs());
            let files: Vec<CreateAttachment> = png
                .map(|bytes| CreateAttachment::bytes(bytes, workshop::WORKSHOP_FILENAME))
                .into_iter()
                .collect();
            if let Some(sub) = send_sub_panel_with_files(
                http,
                channel_id,
                &embed,
                &workshop::workshop_components(),
                files,
            )
            .await
            {
                workshop::drive_workshop_panel(http, data, sub, owner).await?;
            }
        }
        "machine_buy" => {
            source.defer(http).await?;
            workshop::drive_buy_machine(http, data, source.channel_id(), owner).await?;
        }
        "craft" | "craft_commission" => {
            source.defer(http).await?;
            let commission = value == "craft_commission";
            let owned = workshop::craftable_inventory(data, owner, now_secs());
            let (embed, png) =
                workshop::craft_embed_with_image(data, owner, now_secs(), commission);
            let files: Vec<CreateAttachment> = png
                .map(|bytes| CreateAttachment::bytes(bytes, workshop::CRAFT_FILENAME))
                .into_iter()
                .collect();
            if let Some(sub) = send_sub_panel_with_files(
                http,
                channel_id,
                &embed,
                &workshop::craft_components(&owned),
                files,
            )
            .await
            {
                workshop::drive_craft_panel(http, data, sub, owner, commission).await?;
            }
        }
        "mining" => {
            source.defer(http).await?;
            if let Some(sub) = send_sub_panel(
                http,
                channel_id,
                &super::mining::mining_embed(data, owner, None),
                &super::mining::mining_components(),
            )
            .await
            {
                super::mining::drive_mining_panel(http, data, sub, owner).await?;
            }
        }
        "lottery" => {
            super::lottery::settle_lottery(data);
            source.defer(http).await?;
            let (embed, attachment) = super::lottery::lottery_message_parts(http, data, owner);
            let files: Vec<CreateAttachment> = attachment.into_iter().collect();
            if let Some(sub) = send_sub_panel_with_files(
                http,
                channel_id,
                &embed,
                &super::lottery::lottery_components(),
                files,
            )
            .await
            {
                super::lottery::drive_lottery_panel(http, data, sub, owner).await?;
            }
        }
        "lottery_buy" => {
            super::lottery::open_buy_panel(http, data, source, owner).await?;
        }
        "steal" => {
            source.defer(http).await?;
            if let Some(sub) = send_sub_panel(
                http,
                channel_id,
                &circulation::steal_embed(data, owner),
                &circulation::steal_components(),
            )
            .await
            {
                circulation::drive_steal_panel(http, data, sub, owner, source.guild_id()).await?;
            }
        }
        "market" => {
            source.defer(http).await?;
            let embed = {
                let mut market = data.market.lock().unwrap();
                market::market_embed(&mut market, &data.wallet, owner)
            };
            if let Some(sub) =
                send_sub_panel(http, channel_id, &embed, &market::market_components()).await
            {
                market::drive_market_panel(http, data, sub, owner).await?;
            }
        }
        "token_buy" => {
            market::run_trade_modal(http, data, source, true).await?;
        }
        "token_sell" => {
            market::run_trade_modal(http, data, source, false).await?;
        }
        "rta_board" => {
            rta::open_board(
                http,
                data,
                source,
                rta::BoardKind::Rta,
                false,
                rta::BoardScope::Local,
            )
            .await;
        }
        "sokunuke_board" => {
            rta::open_board(
                http,
                data,
                source,
                rta::BoardKind::Sokunuke,
                false,
                rta::BoardScope::Local,
            )
            .await;
        }
        "nurupo_board" => {
            rta::open_board(
                http,
                data,
                source,
                rta::BoardKind::Nurupo,
                false,
                rta::BoardScope::Local,
            )
            .await;
        }
        // ---- バッチ BF で接続した各機能（入口側で応答する） ----
        "weather" => {
            weather::open_panel(http, data, source, owner).await?;
        }
        "garden" => {
            garden::open_panel(http, data, source, owner).await?;
        }
        "role_shop" => {
            role_shop::open_panel(http, data, source, owner).await?;
        }
        "role_shop_manage" => {
            role_shop::open_manage_panel(http, data, source, owner).await?;
        }
        "fast_html" => {
            fast_html::open_panel(http, data, source, owner).await?;
        }
        "bg_cutout" => {
            bg_cutout::open_panel(http, data, source, owner).await?;
        }
        "meme_create" => {
            meme::open_panel(http, data, source, owner).await?;
        }
        "meme_help" => {
            meme::open_help_panel(http, data, source, owner).await?;
        }
        "translation_settings" => {
            translation::open_panel(http, data, source, owner).await?;
        }
        // ---- バッチ BI で接続（AI 既定・思考強度・オプトアウト） ----
        "ai_default" => {
            ai_ui::open_ai_default(http, data, source, owner).await?;
        }
        "reasoning_default" => {
            ai_ui::open_reasoning(http, data, source, owner).await?;
        }
        "optout_settings" => {
            optout::open_panel(http, data, source, owner).await?;
        }
        "server_ranking" => {
            server_ranking::open_panel(http, data, source, owner).await?;
        }
        "shortcut_manage" => {
            shortcuts::open_panel(http, data, source, owner).await?;
        }
        v if v.starts_with("fujo_") => {
            seizon::open_panel_for(http, data, source, owner, v).await?;
        }
        _ => {
            if let Some((slowest, scope)) = rta_preset(value) {
                rta::open_board(http, data, source, rta::BoardKind::Rta, slowest, scope).await;
            } else {
                source.respond_ephemeral(http, UNAVAILABLE).await?;
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------
// 日報・ランキング（バッチ BI、元: entry.py の daily_report /
// coin_leaderboard / asset_leaderboard / rankings 分岐）
// ---------------------------------------------------------------------

/// 日報トグルの結果文（money パネル側のボタンと共用）。
pub fn daily_report_message(enabled: bool) -> &'static str {
    if enabled {
        "📬 日報DMを **ON** にしました。毎晩、その日の経済サマリをDMで送ります。止めるときはもう一度押してください。"
    } else {
        "📬 日報DMを **OFF** にしました。"
    }
}

/// ランキング表示名の解決（キャッシュ → API → 末尾4桁表記）。
async fn ranking_display_name(http: &serenity::Context, user_id: u64) -> String {
    let id = serenity::UserId::new(user_id);
    if let Some(user) = http.cache.user(id) {
        return user.name.clone();
    }
    if let Ok(user) = id.to_user(http).await {
        return user.name;
    }
    crate::logic::general::user_names::fallback_name(&user_id.to_string())
}

/// 活動ボード用の表示名解決（Python 版 resolve_display_names）。
/// ギルドメンバーの表示名→ユーザー名の順で引き、引けなければ空文字。
async fn activity_display_name(http: &serenity::Context, guild_id: u64, user_id: u64) -> String {
    let id = serenity::UserId::new(user_id);
    if let Some(guild) = http.cache.guild(serenity::GuildId::new(guild_id)) {
        if let Some(member) = guild.members.get(&id) {
            return member.display_name().to_string();
        }
    }
    if let Some(user) = http.cache.user(id) {
        return user.name.clone();
    }
    if let Ok(user) = id.to_user(http).await {
        return user.name;
    }
    String::new()
}

/// サーバー活動ボード（Python 版 exp_ui.ActivityBoardView）。
/// 各軸の王者を「サーバー内の王者」「全体の王者」に並べる。
/// 取れない軸は Python 版と同じく落とす。
pub async fn activity_board_embed(
    http: &serenity::Context,
    data: &Data,
    guild_id: u64,
) -> CreateEmbed {
    type Entry = (String, String, String);
    let mut server: Vec<Entry> = Vec::new();
    let mut global: Vec<Entry> = Vec::new();

    // EXP総合（サーバー内／全体）。
    let (server_rows, global_rows) = {
        let store = data.exp.lock().unwrap();
        (
            exp::build_rows(&store, "general", Some(guild_id)),
            exp::build_rows(&store, "general", None),
        )
    };
    if let Some(top) = server_rows.first() {
        let name = activity_display_name(http, guild_id, top.user_id).await;
        server.push((
            "EXP総合".to_string(),
            name,
            format!("general Lv.{}", top.general_level),
        ));
    }
    if let Some(top) = global_rows.first() {
        let name = activity_display_name(http, guild_id, top.user_id).await;
        global.push((
            "EXP総合".to_string(),
            name,
            format!("general Lv.{}", top.general_level),
        ));
    }

    // 今月のゲーム王（サーバー内）。
    {
        let month = crate::features::game::current_month_key();
        let top = {
            let ranking = data.party_ranking.lock().unwrap();
            ranking
                .monthly_top_memory(guild_id as i64, &month, 1)
                .first()
                .copied()
        };
        if let Some((uid, wins)) = top {
            let name = activity_display_name(http, guild_id, uid as u64).await;
            server.push(("今月のゲーム王".to_string(), name, format!("{wins}勝")));
        }
    }

    // fujo status・現在の高度（サーバー内）。
    {
        let member_ids: Option<std::collections::HashSet<u64>> = http
            .cache
            .guild(serenity::GuildId::new(guild_id))
            .map(|guild| guild.members.keys().map(|id| id.get()).collect());
        let top = {
            let feature = data.seizon.lock().unwrap();
            seizon::altitude_top(&feature, member_ids.as_ref(), now_secs() as f64)
        };
        if let Some((uid, altitude, band)) = top {
            let name = activity_display_name(http, guild_id, uid).await;
            server.push((
                "fujo status・現在の高度".to_string(),
                name,
                format!("{} m（{}）", seizon::format_altitude(altitude), band),
            ));
        }
    }

    // コイン保有（全体）。
    if let Some((uid, balance)) = data
        .wallet
        .all_balances()
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
    {
        let name = activity_display_name(http, guild_id, uid).await;
        global.push((
            "コイン保有".to_string(),
            name,
            format!(
                "{} AGO",
                crate::logic::general::wallet::fmt_thousands(balance)
            ),
        ));
    }

    // 総合資産（全体）。
    {
        let balances: std::collections::BTreeMap<String, i64> = data
            .wallet
            .all_balances()
            .into_iter()
            .map(|(id, balance)| (id.to_string(), balance))
            .collect();
        let (tokens, rate) = {
            let market = data.market.lock().unwrap();
            (market.state.balances.clone(), market.rate())
        };
        let ranking =
            crate::logic::general::wallet::compute_asset_ranking(&balances, &tokens, rate, 1);
        if let Some(top) = ranking.first() {
            let uid: u64 = top.user_id.parse().unwrap_or(0);
            let name = activity_display_name(http, guild_id, uid).await;
            global.push((
                "総合資産".to_string(),
                name,
                format!(
                    "{} AGO",
                    crate::logic::general::wallet::fmt_thousands(top.total)
                ),
            ));
        }
    }

    // トップクラン（全体）。
    {
        let feature = data.clan.lock().unwrap();
        let clans = feature.state.list_clans();
        if let Some(best) = clans.iter().max_by_key(|clan| clan.total_points) {
            let detail = format!(
                "Lv{}／{}人／累計貢献 {}",
                crate::logic::game::clan::level_for(best.total_points),
                best.members.len(),
                crate::logic::general::wallet::fmt_thousands(best.total_points)
            );
            let name = if best.name.is_empty() {
                "（無名）".to_string()
            } else {
                best.name.clone()
            };
            global.push(("トップクラン".to_string(), name, detail));
        }
    }

    let section = |title: &str, entries: &[Entry]| -> String {
        if entries.is_empty() {
            return format!("**{title}**\nまだ記録がありません。");
        }
        let mut out = format!("**{title}**");
        for (label, name, detail) in entries {
            out.push_str(&format!("\n・{label}: **{name}**（{detail}）"));
        }
        out
    };
    CreateEmbed::new()
        .title(format!(
            "{} サーバー活動ボード",
            crate::logic::support::emojis::AGOMUNI
        ))
        .description(format!(
            "{}\n\n{}",
            section("サーバー内の王者", &server),
            section("全体の王者", &global)
        ))
        .color(0xF1C40F)
}

/// コイン盤面のアクセント色（Python 版 wallet/cog.py の COIN_ACCENT）。
pub const COIN_ACCENT: (u8, u8, u8) = (217, 164, 32);
/// 資産盤面のアクセント色（Python 版 wallet/cog.py の ASSET_ACCENT）。
pub const ASSET_ACCENT: (u8, u8, u8) = (13, 148, 136);

/// コイン盤面のファイル名（Python 版 wallet/cog.py の COIN_BOARD_FILENAME）。
pub const COIN_BOARD_FILENAME: &str = "coin_leaderboard.png";
/// 資産盤面のファイル名（Python 版 wallet/cog.py の ASSET_BOARD_FILENAME）。
pub const ASSET_BOARD_FILENAME: &str = "asset_leaderboard.png";

/// 盤面1行を作る（名前は board_safe_name で整形し、fallback は
/// user_names.fallback_name の統一表記）。
fn leaderboard_board_row(
    font: &crate::shared::image::TextFont,
    user_id: u64,
    raw_name: &str,
    value: String,
) -> crate::shared::leaderboard::BoardRow {
    let fallback = crate::logic::general::user_names::fallback_name(&user_id.to_string());
    let name = crate::shared::leaderboard::board_safe_name(font, raw_name, &fallback);
    crate::shared::leaderboard::BoardRow::new(name, value).with_user(user_id)
}

/// コイン保有ランキング（元: wallet/cog.py の leaderboard / coin 分岐）。
/// 盤面フォントが読めれば PNG 盤面（添付＋画像参照 Embed）を返し、
/// 読めなければテキスト Embed（添付なし）にフォールバックする。
pub async fn coin_leaderboard_panel(
    http: &serenity::Context,
    data: &Data,
    _viewer_id: u64,
) -> (CreateEmbed, Option<CreateAttachment>) {
    let Some(font) = crate::features::game::board::load_board_font() else {
        return (coin_leaderboard_embed(http, data).await, None);
    };
    let mut entries = data.wallet.all_balances();
    entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    entries.truncate(10);
    let mut rows = Vec::new();
    for (user_id, balance) in &entries {
        let raw_name = ranking_display_name(http, *user_id).await;
        rows.push(leaderboard_board_row(
            &font,
            *user_id,
            &raw_name,
            format!(
                "{} AGO",
                crate::logic::general::wallet::fmt_thousands(*balance)
            ),
        ));
    }
    let user_ids: Vec<u64> = entries.iter().map(|(user_id, _)| *user_id).collect();
    let avatars = crate::shared::leaderboard::fetch_avatar_bytes(http, &user_ids).await;
    let png = crate::shared::leaderboard::render_leaderboard_png(
        &font,
        "コイン保有ランキング",
        &[(None, rows)],
        COIN_ACCENT,
        "",
        true,
        None,
        &avatars,
        "まだ記録がありません。",
        "coin-leaderboard",
    );
    let embed = CreateEmbed::new()
        .title("コイン保有ランキング（TOP 10）")
        .color(0xf1c40f)
        .image(format!("attachment://{COIN_BOARD_FILENAME}"));
    (
        embed,
        Some(CreateAttachment::bytes(
            png,
            COIN_BOARD_FILENAME.to_string(),
        )),
    )
}

/// 総合資産ランキング（元: wallet/cog.py の _asset_leaderboard）。
/// 盤面フォントが読めなければテキスト Embed にフォールバックする。
pub async fn asset_leaderboard_panel(
    http: &serenity::Context,
    data: &Data,
    _viewer_id: u64,
) -> (CreateEmbed, Option<CreateAttachment>) {
    let Some(font) = crate::features::game::board::load_board_font() else {
        return (asset_leaderboard_embed(http, data).await, None);
    };
    let balances: std::collections::BTreeMap<String, i64> = data
        .wallet
        .all_balances()
        .into_iter()
        .map(|(id, balance)| (id.to_string(), balance))
        .collect();
    let (tokens, rate) = {
        let market = data.market.lock().unwrap();
        (market.state.balances.clone(), market.rate())
    };
    let ranking =
        crate::logic::general::wallet::compute_asset_ranking(&balances, &tokens, rate, 10);
    let mut rows = Vec::new();
    for row in &ranking {
        let user_id: u64 = row.user_id.parse().unwrap_or(0);
        let raw_name = ranking_display_name(http, user_id).await;
        rows.push(
            leaderboard_board_row(
                &font,
                user_id,
                &raw_name,
                format!(
                    "{} AGO",
                    crate::logic::general::wallet::fmt_thousands(row.total)
                ),
            )
            .with_sub(format!(
                "コイン {}＋トークン {}",
                crate::logic::general::wallet::fmt_thousands(row.balance),
                crate::logic::general::wallet::fmt_thousands(row.token_value)
            )),
        );
    }
    let user_ids: Vec<u64> = ranking
        .iter()
        .map(|row| row.user_id.parse().unwrap_or(0))
        .collect();
    let avatars = crate::shared::leaderboard::fetch_avatar_bytes(http, &user_ids).await;
    let png = crate::shared::leaderboard::render_leaderboard_png(
        &font,
        "総合資産ランキング",
        &[(None, rows)],
        ASSET_ACCENT,
        "",
        true,
        None,
        &avatars,
        "まだ記録がありません。",
        "asset-leaderboard",
    );
    let embed = CreateEmbed::new()
        .title("総合資産ランキング（TOP 10）")
        .color(0xf1c40f)
        .image(format!("attachment://{ASSET_BOARD_FILENAME}"));
    (
        embed,
        Some(CreateAttachment::bytes(
            png,
            ASSET_BOARD_FILENAME.to_string(),
        )),
    )
}

/// コイン保有ランキングのテキスト版（盤面フォントが無い環境向けの
/// フォールバック。元: _coin_leaderboard の本文相当）。
pub async fn coin_leaderboard_embed(http: &serenity::Context, data: &Data) -> CreateEmbed {
    let mut entries = data.wallet.all_balances();
    entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    entries.truncate(10);
    let mut lines = Vec::new();
    for (index, (user_id, balance)) in entries.iter().enumerate() {
        let name = ranking_display_name(http, *user_id).await;
        lines.push(format!(
            "{}. {} — {} コイン",
            index + 1,
            name,
            crate::logic::general::wallet::fmt_thousands(*balance)
        ));
    }
    let body = if lines.is_empty() {
        "まだランキングに載っている人がいません。".to_string()
    } else {
        lines.join("\n")
    };
    CreateEmbed::new()
        .title("コイン保有ランキング（TOP 10）")
        .description(body)
        .color(0xf1c40f)
}

/// 総合資産ランキングのテキスト版（盤面フォントが無い環境向けの
/// フォールバック。元: _asset_leaderboard の本文相当）。
pub async fn asset_leaderboard_embed(http: &serenity::Context, data: &Data) -> CreateEmbed {
    let balances: std::collections::BTreeMap<String, i64> = data
        .wallet
        .all_balances()
        .into_iter()
        .map(|(id, balance)| (id.to_string(), balance))
        .collect();
    let (tokens, rate) = {
        let market = data.market.lock().unwrap();
        (market.state.balances.clone(), market.rate())
    };
    let rows = crate::logic::general::wallet::compute_asset_ranking(&balances, &tokens, rate, 10);
    let mut lines = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let user_id: u64 = row.user_id.parse().unwrap_or(0);
        let name = ranking_display_name(http, user_id).await;
        lines.push(format!(
            "{}. {} — {} コイン相当\n　（残高 {} / トークン評価 {}）",
            index + 1,
            name,
            crate::logic::general::wallet::fmt_thousands(row.total),
            crate::logic::general::wallet::fmt_thousands(row.balance),
            crate::logic::general::wallet::fmt_thousands(row.token_value),
        ));
    }
    let body = if lines.is_empty() {
        "まだランキングに載っている人がいません。".to_string()
    } else {
        lines.join("\n")
    };
    CreateEmbed::new()
        .title("総合資産ランキング（TOP 10）")
        .description(body)
        .color(0x9b59b6)
}

/// ランキング統合画面（元: RankingsView）。
/// Python 版の生存確認ボタン値 "fujo_status_ranking" は fujo 側に無い
/// アクション名だったため、実在する "fujo_ranking" を使う。
async fn open_rankings(
    http: &serenity::Context,
    data: &Data,
    source: &crate::features::action_source::ActionSource<'_>,
    owner: u64,
) -> Result<(), Error> {
    let buttons: [(&str, &str, ButtonStyle); 8] = [
        (
            "コイン保有ランキング",
            "coin_leaderboard",
            ButtonStyle::Primary,
        ),
        (
            "総合資産ランキング",
            "asset_leaderboard",
            ButtonStyle::Primary,
        ),
        (
            "boardNotify RTAランキング",
            "rta_board",
            ButtonStyle::Secondary,
        ),
        (
            "即抜けRTAランキング",
            "sokunuke_board",
            ButtonStyle::Secondary,
        ),
        (
            "ぬるぽRTAランキング",
            "nurupo_board",
            ButtonStyle::Secondary,
        ),
        ("生存確認ランキング", "fujo_ranking", ButtonStyle::Secondary),
        ("EXPランキング", "exp_ranking", ButtonStyle::Secondary),
        (
            "サーバー対抗ランキング",
            "server_ranking",
            ButtonStyle::Secondary,
        ),
    ];
    let rows: Vec<CreateActionRow> = buttons
        .chunks(4)
        .map(|chunk| {
            CreateActionRow::Buttons(
                chunk
                    .iter()
                    .map(|(label, value, style)| {
                        CreateButton::new(format!("general:rankings:{value}"))
                            .label(*label)
                            .style(*style)
                    })
                    .collect(),
            )
        })
        .collect();
    let embed = CreateEmbed::new()
        .title("ランキング")
        .description("見たいランキングを選んでください。")
        .color(0xFFFFFF);
    let Some(message) = source
        .respond_cv2(http, &crate::shared::cv2::panel_data(&embed, &rows), true)
        .await
    else {
        return Ok(());
    };
    let shard = http.shard.clone();
    loop {
        let Some(action) =
            wait_owner_action(http, &shard, &message, owner, Duration::from_secs(300)).await
        else {
            break;
        };
        let Some(value) = action.data.custom_id.strip_prefix("general:rankings:") else {
            continue;
        };
        let value = value.to_string();
        Box::pin(dispatch(
            http,
            data,
            &ActionSource::Component(&action),
            &value,
        ))
        .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::path::Path;

    /// shared/leaderboard.rs の tests と同じフォント解決（無ければ skip）。
    fn test_font() -> Option<crate::shared::image::TextFont> {
        if let Ok(path) = std::env::var("AGOBOT_TEST_FONT") {
            if let Some(font) = crate::shared::image::TextFont::load(Path::new(&path)) {
                return Some(font);
            }
        }
        crate::shared::image::TextFont::load_first(&[
            Path::new("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
            Path::new("font.ttf"),
        ])
    }

    #[test]
    fn coin_board_rows_render_png() {
        let Some(font) = test_font() else { return };
        let rows = vec![
            leaderboard_board_row(&font, 111, "alice", "12,345 AGO".to_string()),
            leaderboard_board_row(&font, 222, "  ", "6,000 AGO".to_string()),
        ];
        // 名前が描けない場合は fallback 表記へ倒れる。
        assert!(rows[1].name.starts_with("ユーザー(…"));
        assert_eq!(rows[0].user_id, Some(111));
        let png = crate::shared::leaderboard::render_leaderboard_png(
            &font,
            "コイン保有ランキング",
            &[(None, rows)],
            crate::shared::image::board_white::DEFAULT_ACCENT,
            "",
            true,
            Some(111),
            &HashMap::new(),
            "まだ記録がありません。",
            "coin-leaderboard-test",
        );
        let img = image::load_from_memory(&png).unwrap();
        assert_eq!(img.width(), 1000);
        assert!(img.height() > 0);
    }

    #[test]
    fn board_filenames_match_python() {
        assert_eq!(COIN_BOARD_FILENAME, "coin_leaderboard.png");
        assert_eq!(ASSET_BOARD_FILENAME, "asset_leaderboard.png");
    }
}
