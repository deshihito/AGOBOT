//! /support パネル本体の Discord 配線。
//! 元: core/support/entry.py（SupportCog.support / dispatch /
//! check_support_permission）＋ core/support/panel.py（SupportPanelView）
//!
//! 呼び出し形態は Python 版に合わせる:
//! - `/support` で公開パネルを出す（操作は呼び出し本人だけ）。
//! - ジャンルセレクト → 機能セレクト → dispatch。assist_* は同じ
//!   メッセージを設定画面（`settings`）へ書き換え、戻るボタンで
//!   その機能のジャンルを開いたパネルへ戻る。
//! - パネルの表示状態はメッセージ ID ごとに `AssistState.ui_states`
//!   へ持つ（Python 版は View オブジェクトに保持）。
//!
//! TODO / Python 版との差分:
//! - 「よく使う／最近」履歴セレクトは利用履歴（action_usage）が
//!   未配線のため出さない（Python 版も履歴が無いときは出さない）。
//! - ジャンルワープ・ショートカット登録ボタンは他ルートパネルと
//!   general 側ショートカットの配線待ちのため出さない。
//! - Components V2 ではなく Embed＋セレクトで送る（AGOBOT 既定）。
//! - 再起動後のパネル復旧（panel_recovery）は未配線。状態が無い
//!   メッセージは、最初に操作した人を所有者として扱う。

use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateSelectMenu,
    CreateSelectMenuKind, CreateSelectMenuOption,
};

use super::settings;
use crate::features::{Context, Data, Error};
use crate::logic::support::common::{
    support_actions_by_genre, support_genre_for_action, SUPPORT_GENRES,
};
use crate::logic::support::entry::{assist_preset, permission_denied_message};
use crate::logic::support::panel::{
    action_page_button, action_select_placeholder, genre_option_description, moved_page,
    support_action_pages,
};

const COLOR: u32 = 0xFFFFFF;

pub const GENRE_CUSTOM_ID: &str = "panel:support:genre";
pub const ACTION_CUSTOM_ID: &str = "panel:support:action";
pub const PREV_CUSTOM_ID: &str = "panel:support:action_prev";
pub const NEXT_CUSTOM_ID: &str = "panel:support:action_next";

/// パネル／設定画面の表示状態（Python 版 SupportPanelView と
/// AssistFeatureView が View に保持していたもの）。
#[derive(Debug, Clone, Default)]
pub struct PanelUiState {
    /// パネルを出したユーザー（Python 版 interaction_check の owner）。
    pub owner_id: u64,
    /// 選択中のジャンル。
    pub genre: Option<String>,
    /// 機能セレクトのページ。
    pub action_page: usize,
    /// 設定画面を表示中の機能キー（パネル表示中は None）。
    pub feature: Option<String>,
    /// timed / customreplies で選択中の項目 ID。
    pub selected_id: Option<String>,
    /// shiritori_resident で選択中のチャンネル ID。
    pub selected_channel_id: Option<i64>,
}

/// パネル Embed（Python 版 SupportPanelView.embed）。
pub fn panel_embed() -> CreateEmbed {
    CreateEmbed::new().title("サポート操作").color(COLOR)
}

/// パネルのコンポーネント（ジャンルセレクト＋機能セレクト＋ページ送り）。
pub fn panel_components(state: &PanelUiState) -> Vec<CreateActionRow> {
    let mut rows = Vec::new();
    let genre_options: Vec<CreateSelectMenuOption> = SUPPORT_GENRES
        .iter()
        .map(|(value, label, _description)| {
            let mut option = CreateSelectMenuOption::new(*label, *value)
                .description(genre_option_description(value));
            if state.genre.as_deref() == Some(*value) {
                option = option.default_selection(true);
            }
            option
        })
        .collect();
    rows.push(CreateActionRow::SelectMenu(
        CreateSelectMenu::new(
            GENRE_CUSTOM_ID,
            CreateSelectMenuKind::String {
                options: genre_options,
            },
        )
        .placeholder("ジャンルを選択してください"),
    ));

    if let Some(genre) = state.genre.as_deref() {
        let pages = support_action_pages(genre);
        let page = state.action_page.min(pages.len().saturating_sub(1));
        if let Some(actions) = pages.get(page) {
            let options: Vec<CreateSelectMenuOption> = actions
                .iter()
                .map(|(label, value)| CreateSelectMenuOption::new(*label, *value))
                .collect();
            if !options.is_empty() {
                rows.push(CreateActionRow::SelectMenu(
                    CreateSelectMenu::new(
                        ACTION_CUSTOM_ID,
                        CreateSelectMenuKind::String { options },
                    )
                    .placeholder(action_select_placeholder(page, pages.len())),
                ));
            }
        }
        if pages.len() > 1 {
            let (prev_label, prev_id, prev_disabled) = action_page_button(-1, page, pages.len());
            let (next_label, next_id, next_disabled) = action_page_button(1, page, pages.len());
            rows.push(CreateActionRow::Buttons(vec![
                CreateButton::new(prev_id)
                    .label(prev_label)
                    .style(ButtonStyle::Secondary)
                    .disabled(prev_disabled),
                CreateButton::new("panel:support:action_indicator")
                    .label(format!("{} / {}ページ", page + 1, pages.len()))
                    .style(ButtonStyle::Secondary)
                    .disabled(true),
                CreateButton::new(next_id)
                    .label(next_label)
                    .style(ButtonStyle::Secondary)
                    .disabled(next_disabled),
            ]));
        }
    }
    rows
}

/// アクション値から表示ラベルを引く（未読込メッセージ用）。
fn action_label(value: &str) -> Option<&'static str> {
    for (genre, _, _) in SUPPORT_GENRES {
        if let Some(actions) = support_actions_by_genre(genre) {
            for (label, action_value) in actions {
                if *action_value == value {
                    return Some(label);
                }
            }
        }
    }
    None
}

/// 未配線アクションの表示名（Python 版 _missing の引数に寄せる）。
fn missing_name(selected: &str) -> String {
    if selected.starts_with("bumprta_") {
        return "boardNotify".to_string();
    }
    if selected.starts_with("sns_") {
        return "SNS通知".to_string();
    }
    if selected.starts_with("ticket") {
        return "チケット".to_string();
    }
    action_label(selected).unwrap_or(selected).to_string()
}

/// /support コマンド本体（Python 版 SupportCog.support）。
#[poise::command(slash_command, guild_only)]
pub async fn support(ctx: Context<'_>) -> Result<(), Error> {
    ctx.data()
        .guild_settings
        .ensure_loaded(ctx.data().monotonic_now());
    let state = PanelUiState {
        owner_id: ctx.author().id.get(),
        ..Default::default()
    };
    let reply = poise::CreateReply::default()
        .embed(panel_embed())
        .components(panel_components(&state));
    let handle = ctx.send(reply).await?;
    let message_id = handle.message().await?.id.get();
    ctx.data()
        .assist
        .ui_states
        .lock()
        .unwrap()
        .insert(message_id, state);
    Ok(())
}

/// パネル状態を取り出す（無ければ操作者を所有者として作る）。
pub fn state_for(data: &Data, message_id: u64, user_id: u64) -> PanelUiState {
    let mut states = data.assist.ui_states.lock().unwrap();
    states
        .entry(message_id)
        .or_insert_with(|| PanelUiState {
            owner_id: user_id,
            ..Default::default()
        })
        .clone()
}

pub fn save_state(data: &Data, message_id: u64, state: PanelUiState) {
    data.assist
        .ui_states
        .lock()
        .unwrap()
        .insert(message_id, state);
}

/// パネルを再描画する（Python 版 edit_panel_v2 相当のメッセージ編集）。
pub async fn edit_panel(
    ctx: &serenity::Context,
    interaction: &ComponentInteraction,
    state: &PanelUiState,
) -> Result<(), Error> {
    interaction
        .create_response(
            ctx,
            CreateInteractionResponse::UpdateMessage(
                CreateInteractionResponseMessage::new()
                    .embed(panel_embed())
                    .components(panel_components(state)),
            ),
        )
        .await?;
    Ok(())
}

/// 機能セレクトの dispatch（Python 版 SupportCog.dispatch のうち
/// この配線で到達可能な分岐）。
async fn dispatch(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &mut PanelUiState,
    selected: &str,
) -> Result<(), Error> {
    // 権限チェック（assist_* はサーバーの管理、他は対応表どおり）。
    let perms = super::support_permissions(interaction.member.as_ref());
    if let Some(message) = permission_denied_message(selected, &perms) {
        return super::respond_ephemeral(ctx, interaction, &message).await;
    }

    // command_control のガード（Python 版 dispatch の guard 呼び出し）。
    let action_id = format!("support:{selected}");
    if !super::guard::guard_component(ctx, data, interaction, &action_id).await {
        return Ok(());
    }
    // 利用履歴の記録（Python 版 _record_dispatch_history 相当）。
    {
        let mut usage = data.support_ops.usage.lock().unwrap();
        usage.record_action(&action_id, super::ops_state::now_unix());
    }

    // バッチ BG の設定画面群（別メッセージの ephemeral で開く）。
    if super::panels2::dispatch(ctx, data, interaction, selected).await? {
        return Ok(());
    }

    // ログ設定画面（バッチ BI、元: logs.py の show_*_settings）。
    match selected {
        "vc_log" => {
            return super::logs::open_settings(
                ctx,
                data,
                interaction,
                crate::logic::support::common::VC_LOG_SECTION,
            )
            .await;
        }
        "message_log" => {
            return super::logs::open_settings(
                ctx,
                data,
                interaction,
                crate::logic::support::common::MESSAGE_LOG_SECTION,
            )
            .await;
        }
        "moderation_log" => {
            return super::logs::open_settings(
                ctx,
                data,
                interaction,
                crate::logic::support::common::MODERATION_LOG_SECTION,
            )
            .await;
        }
        "commentgacha" => {
            return super::commentgacha::open_settings(ctx, data, interaction).await;
        }
        _ => {}
    }

    // preset 入口（汎用 assist_ 分岐より前に処理する）。
    if let Some((key, _preset, notice)) = assist_preset(selected) {
        return settings::open_feature(
            ctx,
            data,
            interaction,
            state,
            key,
            Some(notice.to_string()),
        )
        .await;
    }

    if let Some(key) = selected.strip_prefix("assist_") {
        if settings::is_feature(key) {
            return settings::open_feature(ctx, data, interaction, state, key, None).await;
        }
        return super::respond_ephemeral(ctx, interaction, "設定画面を開き直してください。").await;
    }

    if selected == "tempvoice_panel" {
        // 一時VC操作パネルの案内（Python 版 TempVoicePanelGuideView）。
        let embed = CreateEmbed::new()
            .title("一時VC操作パネル")
            .description(
                "一時VCを作成すると、そのVCチャンネルに操作パネルが常駐します\
                 （名前・人数制限などの操作はそのパネルから行います）。\n\
                 一時VCの作成条件や送信先などの設定は、下のボタンから開けます。",
            )
            .color(COLOR);
        interaction
            .create_response(
                ctx,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .embed(embed)
                        .components(vec![CreateActionRow::Buttons(vec![CreateButton::new(
                            "support:tempvoice_panel:settings",
                        )
                        .label("一時VC設定を開く")
                        .style(ButtonStyle::Primary)])])
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    }

    if selected == "server_assist" {
        // 旧ハブ値の互換分岐。
        return super::respond_ephemeral(
            ctx,
            interaction,
            "サーバーアシストは /support の各ジャンルに分かれました。\
             使いたい機能は /support パネルのジャンルから選んでください。",
        )
        .await;
    }

    // それ以外の機能はこの配線では未読込（Python 版 _missing 相当）。
    super::respond_ephemeral(
        ctx,
        interaction,
        &format!("{}機能が読み込まれていません。", missing_name(selected)),
    )
    .await
}

/// パネルのコンポーネント操作（custom_id は panel:support:* ）。
pub async fn handle_component(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) -> Result<(), Error> {
    let message_id = interaction.message.id.get();
    let mut state = state_for(data, message_id, interaction.user.id.get());
    // 公開パネル化: 持ち主だけが操作できる（Python 版 interaction_check）。
    if state.owner_id != interaction.user.id.get() {
        return Ok(());
    }
    // 設定画面表示中の操作は settings 側が受ける。通常ここには来ない。
    if state.feature.is_some() {
        return Ok(());
    }
    let result = match interaction.data.custom_id.as_str() {
        GENRE_CUSTOM_ID => {
            let values = select_values(interaction);
            if let Some(genre) = values.first() {
                state.genre = Some(genre.clone());
                state.action_page = 0;
            }
            edit_panel(ctx, interaction, &state).await
        }
        ACTION_CUSTOM_ID => {
            let values = select_values(interaction);
            match values.first() {
                Some(selected) => {
                    let selected = selected.clone();
                    dispatch(ctx, data, interaction, &mut state, &selected).await
                }
                None => Ok(()),
            }
        }
        PREV_CUSTOM_ID | NEXT_CUSTOM_ID => {
            let delta: i64 = if interaction.data.custom_id == PREV_CUSTOM_ID {
                -1
            } else {
                1
            };
            if let Some(genre) = state.genre.clone() {
                let pages = support_action_pages(&genre);
                state.action_page = moved_page(state.action_page as i64, delta, pages.len());
            }
            edit_panel(ctx, interaction, &state).await
        }
        _ => Ok(()),
    };
    save_state(data, message_id, state);
    result
}

/// セレクトの選択値を取り出す。
pub fn select_values(interaction: &ComponentInteraction) -> Vec<String> {
    match &interaction.data.kind {
        serenity::ComponentInteractionDataKind::StringSelect { values } => values.clone(),
        _ => Vec::new(),
    }
}

/// 一時VC案内ビューの「一時VC設定を開く」ボタン。
/// 案内メッセージ自体を設定画面へ書き換える（Python 版 show_feature）。
pub async fn handle_tempvoice_guide(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) -> Result<(), Error> {
    let message_id = interaction.message.id.get();
    let mut state = state_for(data, message_id, interaction.user.id.get());
    let result =
        settings::open_feature(ctx, data, interaction, &mut state, "tempvoice", None).await;
    save_state(data, message_id, state);
    result
}

/// 設定画面からパネルへ戻るときのジャンル（Python 版 show_panel_edit）。
pub fn genre_for_feature(key: &str) -> Option<String> {
    support_genre_for_action(&format!("assist_{key}")).map(str::to_string)
}
