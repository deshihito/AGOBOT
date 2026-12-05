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
//! - 「よく使う／最近」履歴セレクトは action_usage 配線済みで、
//!   履歴があるときだけ出す（Python 版どおり）。
//! - ジャンルワープ・ショートカット登録ボタンは他ルートパネルを
//!   開き直す抽象が無いため出さない。
//! - Components V2 ではなく Embed＋セレクトで送る（AGOBOT 既定）。
//! - 再起動後のパネル復旧（panel_recovery）は未配線。状態が無い
//!   メッセージは、最初に操作した人を所有者として扱う。

use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed,
    CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption,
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

pub const HISTORY_CUSTOM_ID: &str = "panel:support:history";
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
    /// 「よく使う／最近」履歴セレクトの選択肢（ラベル, 値）。
    /// 履歴があるときだけ先頭行に出る（Python 版 SupportHistorySelect）。
    pub history: Vec<(String, String)>,
    /// 最後に選択したアクション（ショートカット登録の対象、バッチ BT）。
    pub action: Option<String>,
    /// /quick の編集フローから開かれたパネルか（決定ボタンの表示）。
    pub shortcut_mode: bool,
}

/// パネル Embed（Python 版 SupportPanelView.embed）。
pub fn panel_embed() -> CreateEmbed {
    CreateEmbed::new().title("サポート操作").color(COLOR)
}

/// パネルのコンポーネント（ジャンルセレクト＋機能セレクト＋ページ送り）。
pub fn panel_components(state: &PanelUiState) -> Vec<CreateActionRow> {
    let mut rows = Vec::new();
    if !state.history.is_empty() {
        let options: Vec<CreateSelectMenuOption> = state
            .history
            .iter()
            .map(|(label, value)| CreateSelectMenuOption::new(format!("⭐ {label}"), value.clone()))
            .collect();
        rows.push(CreateActionRow::SelectMenu(
            CreateSelectMenu::new(HISTORY_CUSTOM_ID, CreateSelectMenuKind::String { options })
                .placeholder("よく使う／最近使った機能"),
        ));
    }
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
    // ジャンルワープ（Python 版 panel_warps の genre スコープ）。
    let genre_warps =
        crate::logic::panel_warps::warps_from_scope("support", state.genre.as_deref(), "genre");
    if !genre_warps.is_empty() {
        rows.push(CreateActionRow::Buttons(
            genre_warps
                .iter()
                .map(|warp| {
                    CreateButton::new(crate::logic::panel_warps::warp_custom_id("support", warp))
                        .label(format!(
                            "↗ {}",
                            crate::features::general::panel::warp_button_label(warp)
                        ))
                        .style(ButtonStyle::Secondary)
                })
                .collect(),
        ));
    }
    // 選択中アクションへのワープ（action スコープ）。
    if let Some(action) = state.action.as_deref() {
        let action_warps: Vec<_> = crate::logic::panel_warps::warps_from_scope(
            "support",
            state.genre.as_deref(),
            "action",
        )
        .into_iter()
        .filter(|warp| warp.anchor == Some(action))
        .collect();
        if !action_warps.is_empty() {
            rows.push(CreateActionRow::Buttons(
                action_warps
                    .iter()
                    .map(|warp| {
                        CreateButton::new(crate::logic::panel_warps::warp_custom_id(
                            "support", warp,
                        ))
                        .label(format!(
                            "↗ {}",
                            crate::features::general::panel::warp_button_label(warp)
                        ))
                        .style(ButtonStyle::Secondary)
                    })
                    .collect(),
            ));
        }
    }
    // ショートカット登録/決定（Python 版 PanelActionView の row=4）。
    if state.shortcut_mode {
        rows.push(CreateActionRow::Buttons(vec![
            CreateButton::new("panel:support:register")
                .label("⭐ ショートカットに登録")
                .style(ButtonStyle::Secondary),
            CreateButton::new("panel:support:commit")
                .label("決定")
                .style(ButtonStyle::Success),
        ]));
    } else {
        rows.push(CreateActionRow::Buttons(vec![CreateButton::new(
            "panel:support:register",
        )
        .label("⭐ ショートカットに登録")
        .style(ButtonStyle::Secondary)]));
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

/// サポート機能の操作パネルを表示します
///
/// /support コマンド本体（Python 版 SupportCog.support）。
#[poise::command(slash_command, guild_only)]
pub async fn support(ctx: Context<'_>) -> Result<(), Error> {
    ctx.data()
        .guild_settings
        .ensure_loaded(ctx.data().monotonic_now());
    let mut state = PanelUiState {
        owner_id: ctx.author().id.get(),
        ..Default::default()
    };
    state.history = history_options(
        ctx.data(),
        ctx.guild_id().map(|g| g.get() as i64).unwrap_or(0),
        ctx.author().id.get() as i64,
    );
    let message = crate::features::panel_v2::send_panel_initial(
        ctx,
        panel_embed(),
        panel_components(&state),
        false,
    )
    .await?;
    let message_id = message.id.get();
    ctx.data()
        .assist
        .ui_states
        .lock()
        .unwrap()
        .insert(message_id, state);
    Ok(())
}

/// 「よく使う／最近」履歴の選択肢を現在の利用履歴から作る。
pub fn history_options(data: &Data, guild_id: i64, user_id: i64) -> Vec<(String, String)> {
    if guild_id == 0 {
        return Vec::new();
    }
    crate::features::general::quick::history_specs_for(data, guild_id, user_id, "support", 10)
        .into_iter()
        .map(|spec| (spec.label, spec.value))
        .collect()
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
    crate::shared::cv2::respond_update(
        &ctx.http,
        interaction,
        &crate::shared::cv2::panel_edit_data(&panel_embed(), &panel_components(state)),
    )
    .await?;
    Ok(())
}

/// 設定画面の開き方（コンポーネント起点はパネル編集、それ以外は
/// 新規メッセージ。バッチ BT）。
async fn open_feature_dispatch(
    ctx: &serenity::Context,
    data: &Data,
    source: &crate::features::action_source::ActionSource<'_>,
    state: &mut PanelUiState,
    key: &str,
    notice: Option<String>,
) -> Result<(), Error> {
    match source {
        crate::features::action_source::ActionSource::Component(interaction) => {
            settings::open_feature(ctx, data, interaction, state, key, notice).await
        }
        _ => settings::open_feature_new(ctx, data, source, state, key, notice).await,
    }
}
/// 機能セレクトの dispatch（Python 版 SupportCog.dispatch のうち
/// この配線で到達可能な分岐）。
pub async fn dispatch(
    ctx: &serenity::Context,
    data: &Data,
    source: &crate::features::action_source::ActionSource<'_>,
    state: &mut PanelUiState,
    selected: &str,
) -> Result<(), Error> {
    // 権限チェック（assist_* はサーバーの管理、他は対応表どおり）。
    let perms = super::support_permissions(source.member());
    if let Some(message) = permission_denied_message(selected, &perms) {
        return source.respond_ephemeral(ctx, &message).await;
    }

    // command_control のガード（Python 版 dispatch の guard 呼び出し）。
    let action_id = format!("support:{selected}");
    if !super::guard::guard_source(ctx, data, source, &action_id).await {
        return Ok(());
    }
    // 利用履歴の記録（Python 版 _record_dispatch_history 相当）。
    {
        let mut usage = data.support_ops.usage.lock().unwrap();
        usage.record_action(&action_id, super::ops_state::now_unix());
    }
    if let Some(guild_id) = source.guild_id() {
        crate::features::general::quick::record_action_usage(
            data,
            guild_id.get() as i64,
            source.user_id() as i64,
            &action_id,
        );
    }

    // バッチ BG の設定画面群（別メッセージの ephemeral で開く）。
    if super::panels2::dispatch(ctx, data, source, selected).await? {
        return Ok(());
    }

    // ログ設定画面（バッチ BI、元: logs.py の show_*_settings）。
    match selected {
        "vc_log" => {
            return super::logs::open_settings(
                ctx,
                data,
                source,
                crate::logic::support::common::VC_LOG_SECTION,
            )
            .await;
        }
        "message_log" => {
            return super::logs::open_settings(
                ctx,
                data,
                source,
                crate::logic::support::common::MESSAGE_LOG_SECTION,
            )
            .await;
        }
        "moderation_log" => {
            return super::logs::open_settings(
                ctx,
                data,
                source,
                crate::logic::support::common::MODERATION_LOG_SECTION,
            )
            .await;
        }
        "commentgacha" => {
            return super::commentgacha::open_settings(ctx, data, source).await;
        }
        _ => {}
    }

    // preset 入口（汎用 assist_ 分岐より前に処理する）。
    if let Some((key, _preset, notice)) = assist_preset(selected) {
        return open_feature_dispatch(ctx, data, source, state, key, Some(notice.to_string()))
            .await;
    }

    if let Some(key) = selected.strip_prefix("assist_") {
        if settings::is_feature(key) {
            return open_feature_dispatch(ctx, data, source, state, key, None).await;
        }
        return source
            .respond_ephemeral(ctx, "設定画面を開き直してください。")
            .await;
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
        source
            .respond_cv2(
                ctx,
                &crate::shared::cv2::panel_data(
                    &embed,
                    &[CreateActionRow::Buttons(vec![CreateButton::new(
                        "support:tempvoice_panel:settings",
                    )
                    .label("一時VC設定を開く")
                    .style(ButtonStyle::Primary)])],
                ),
                true,
            )
            .await;
        return Ok(());
    }

    if selected == "server_assist" {
        // 旧ハブ値の互換分岐。
        return source
            .respond_ephemeral(
                ctx,
                "サーバーアシストは /support の各ジャンルに分かれました。\
             使いたい機能は /support パネルのジャンルから選んでください。",
            )
            .await;
    }

    // それ以外の機能はこの配線では未読込（Python 版 _missing 相当）。
    source
        .respond_ephemeral(
            ctx,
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
    // 履歴セレクトは最新の利用履歴で組み直す。
    state.history = history_options(
        data,
        interaction.guild_id.map(|g| g.get() as i64).unwrap_or(0),
        interaction.user.id.get() as i64,
    );
    let result = match interaction.data.custom_id.as_str() {
        HISTORY_CUSTOM_ID => {
            let values = select_values(interaction);
            match values.first() {
                Some(selected) => {
                    let selected = selected.clone();
                    state.action = Some(selected.clone());
                    dispatch(
                        ctx,
                        data,
                        &crate::features::action_source::ActionSource::Component(interaction),
                        &mut state,
                        &selected,
                    )
                    .await
                }
                None => Ok(()),
            }
        }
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
                    state.action = Some(selected.clone());
                    dispatch(
                        ctx,
                        data,
                        &crate::features::action_source::ActionSource::Component(interaction),
                        &mut state,
                        &selected,
                    )
                    .await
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
        "panel:support:register" => {
            crate::features::general::shortcuts::begin_shortcut_registration(
                ctx,
                data,
                interaction,
                "support",
                state.action.clone(),
                state.shortcut_mode,
            )
            .await;
            Ok(())
        }
        "panel:support:commit" => {
            crate::features::general::quick::handle_panel_commit_support(
                ctx,
                data,
                interaction,
                &state,
            )
            .await;
            Ok(())
        }
        custom_id if custom_id.starts_with("panel:support:warp_") => {
            if let Some((to_root, to_genre)) =
                crate::logic::panel_warps::parse_warp_target(custom_id)
            {
                crate::features::panel_open::land_warp(ctx, data, interaction, to_root, to_genre)
                    .await;
            }
            Ok(())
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
