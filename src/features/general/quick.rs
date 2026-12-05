//! /quick クイックパレット配線（原本: src/core/general/quick/cog.py）。
//!
//! `/quick` 本体は実行ロジックを持たず、レジストリ検索（オートコン
//! プリート）と、required 引数がある場合の補完フロー（本人専用ビュー→
//! モーダル→型変換・検証）だけを行う。実行は原本では root ごとの既存
//! dispatch へ委譲する（general は GeneralCog.dispatch_general、
//! すなわち /general パネルの dispatch と同じ値体系）。
//!
//! 実行委譲はバッチ BT で接続済み: 起点の抽象
//! （features::action_source::ActionSource）越しに各 root の dispatch
//! へ渡す。vc / game の開始系は poise の Context が必要なため
//! スラッシュコマンド起点でのみ実行し、モーダル送信起点では
//! general / support / help のみ実行する。
//!
//! Python 版との差分:
//! - レジストリは general / vc / help / game / support の全 root を
//!   供給する（game は GAME_GUIDES、support は SUPPORT_ACTIONS 系）。
//! - 補完ビューのボタンは custom_id ベース（Python 版は永続 View）。

use std::time::Duration;

use poise::serenity_prelude as serenity;
use poise::CreateReply;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateAutocompleteResponse, CreateButton,
    CreateEmbed, CreateInputText, CreateInteractionResponse, CreateInteractionResponseMessage,
    CreateModal, InputTextStyle,
};

use super::econ::{disable_components, wait_owner_action};
use crate::features::game::lobby::respond_ephemeral;
use crate::features::game::party::{modal_field, prompt_modal, respond_modal_ephemeral};
use crate::features::{Context, Data, Error};
use crate::logic::general::action_registry::{
    build_game_actions, build_help_actions, build_support_actions, build_vc_actions,
    default_general_specs, SupportChoice,
};
use crate::logic::general::quick::{
    autocomplete_choices, convert_param_input, missing_params_text, resolve_action,
    validate_params, ActionSpec, ParamValue, QuickResolution, NOT_FOUND_MESSAGE,
};
use crate::logic::support::common::{SUPPORT_ACTIONS, SUPPORT_ACTIONS_BY_GENRE, SUPPORT_GENRES};

const PANEL_TIMEOUT: Duration = Duration::from_secs(300);
/// モーダルに入れられる入力欄の上限（Discord の制約、Python 版も最大5件）。
const MAX_MODAL_PARAMS: usize = 5;

/// 既定レジストリのスペック一覧を構築する（Python 版 default_registry 相当）。
///
/// general / vc / help に加え、game はゲームカタログ（GAME_GUIDES）、
/// support はサポートパネルの正リスト（SUPPORT_ACTIONS 系）から供給する
/// （help.rs の panel_specs と同じ供給元）。
pub fn default_registry_specs() -> Vec<ActionSpec> {
    let mut specs = Vec::new();
    if let Ok(general) = default_general_specs() {
        specs.extend(general);
    }
    if let Ok(vc) = build_vc_actions() {
        specs.extend(vc);
    }
    if let Ok(help) = build_help_actions() {
        specs.extend(help);
    }
    let games: Vec<(&str, &str)> = crate::features::game::hub_guides::GAME_GUIDES
        .iter()
        .map(|guide| (guide.id, guide.name))
        .collect();
    if let Ok(game) = build_game_actions(&games) {
        specs.extend(game);
    }
    let support_actions: Vec<SupportChoice> = SUPPORT_ACTIONS
        .iter()
        .map(|(name, value)| SupportChoice {
            name: name.to_string(),
            value: value.to_string(),
        })
        .collect();
    let support_genres: Vec<(&str, (&str, &str))> = SUPPORT_GENRES
        .iter()
        .map(|(id, label, desc)| (*id, (*label, *desc)))
        .collect();
    if let Ok(support) = build_support_actions(
        &support_actions,
        SUPPORT_ACTIONS_BY_GENRE,
        &support_genres,
        &std::collections::BTreeMap::new(),
    ) {
        specs.extend(support);
    }
    specs
}

/// オートコンプリート候補（poise の autocomplete フック）。
async fn autocomplete_action(
    _ctx: Context<'_>,
    partial: &str,
) -> Vec<serenity::AutocompleteChoice> {
    let specs = default_registry_specs();
    autocomplete_choices(partial, &specs)
        .into_iter()
        .map(|choice| serenity::AutocompleteChoice::new(choice.name, choice.value))
        .collect()
}

/// /quick 編集フローの保留中ターゲット（バッチ BT）。
/// パネル側の「決定」（commit）で params と合わせて保存される。
#[derive(Debug, Clone)]
pub struct PendingQuickEdit {
    /// 編集対象の既存ショートカット ID（新規ではなく編集時のみ）。
    pub item_id: Option<String>,
    /// 補完フローで確定した引数。
    pub params: Vec<(String, ParamValue)>,
}

/// help ルートの案内文（Python 版 dispatch_action の help 分岐）。
pub const HELP_GUIDE_MESSAGE: &str = "ヘルプは `/help` で確認できます。";

/// 起点共通の実行委譲（Python 版 dispatch_action のうち、poise の
/// Context を必要としない general / support / help 分岐、バッチ BT）。
/// vc / game は開始系が poise コマンド本体のため
/// [`execute_from_command`] 側で扱う。
pub async fn dispatch_action(
    http: &serenity::Context,
    data: &Data,
    source: &crate::features::action_source::ActionSource<'_>,
    spec: &ActionSpec,
    _params: &[(String, ParamValue)],
) {
    match spec.root.as_str() {
        "general" => {
            let _ = super::panel::dispatch(http, data, source, &spec.value).await;
        }
        "support" => {
            let mut state = crate::features::support::panel::PanelUiState {
                owner_id: source.user_id(),
                ..Default::default()
            };
            let _ = crate::features::support::panel::dispatch(
                http,
                data,
                source,
                &mut state,
                &spec.value,
            )
            .await;
        }
        "help"
            if crate::features::support::guard::guard_source(http, data, source, &spec.id)
                .await =>
        {
            let _ = source.respond_text(http, HELP_GUIDE_MESSAGE, false).await;
        }
        _ => {}
    }
}

/// /quick（スラッシュコマンド）からの実行。vc / game は poise の
/// Context で開始系へ委譲し、それ以外は [`dispatch_action`] へ。
pub async fn execute_from_command(
    ctx: Context<'_>,
    spec: &ActionSpec,
    params: &[(String, ParamValue)],
) -> Result<(), Error> {
    let data = ctx.data();
    let http = ctx.serenity_context();
    match spec.root.as_str() {
        "vc" => {
            if let Some(guild_id) = ctx.guild_id() {
                crate::features::vc::voice::dispatch_panel_action(ctx, guild_id, &spec.value).await;
            }
            Ok(())
        }
        "game" => {
            let game_id = spec.value.strip_prefix("game:").unwrap_or(&spec.value);
            let options = crate::features::game::hub::DetailOptions::default();
            crate::features::game::hub::dispatch_start(ctx, game_id, &options).await
        }
        _ => {
            let interaction = match ctx {
                Context::Application(app) => app.interaction,
                Context::Prefix(_) => return Ok(()),
            };
            let source = crate::features::action_source::ActionSource::Command(interaction);
            dispatch_action(http, data, &source, spec, params).await;
            Ok(())
        }
    }
}

/// ショートカット編集パネルを開く（Python 版 _open_quick_edit_panel、
/// バッチ BT）。対象ルートのパネルを shortcut_mode で開き直し、
/// 「決定」で保存できるようにする。general / support 以外は対象外。
pub async fn open_edit_panel(
    http: &serenity::Context,
    data: &Data,
    source: &crate::features::action_source::ActionSource<'_>,
    spec: &ActionSpec,
    item_id: Option<String>,
    params: Vec<(String, ParamValue)>,
) {
    let guild_id = source.guild_id().map(|g| g.get()).unwrap_or(0);
    let user_id = source.user_id();
    data.pending_quick_edits
        .lock()
        .unwrap()
        .insert((guild_id, user_id), PendingQuickEdit { item_id, params });
    match spec.root.as_str() {
        "general" => {
            let mut state = crate::logic::general::panel::GeneralPanelState::new(
                Some(&spec.genre),
                None,
                Some(&spec.value),
                true,
            );
            state.owner_id = user_id;
            let embed = super::panel::panel_embed(&state);
            let rows = super::panel::panel_components(&state);
            if let Some(message) = source
                .respond_cv2(http, &crate::shared::cv2::panel_data(&embed, &rows), true)
                .await
            {
                super::panel::save_panel_state(data, message.id.get(), state);
            }
        }
        "support" => {
            let mut state = crate::features::support::panel::PanelUiState {
                owner_id: user_id,
                ..Default::default()
            };
            state.genre = Some(spec.genre.clone());
            state.action = Some(spec.value.clone());
            state.shortcut_mode = true;
            state.history = crate::features::support::panel::history_options(
                data,
                guild_id as i64,
                user_id as i64,
            );
            let embed = crate::features::support::panel::panel_embed();
            let rows = crate::features::support::panel::panel_components(&state);
            if let Some(message) = source
                .respond_cv2(http, &crate::shared::cv2::panel_data(&embed, &rows), false)
                .await
            {
                crate::features::support::panel::save_state(data, message.id.get(), state);
            }
        }
        _ => {}
    }
}

/// 編集パネルの「決定」共通部。保留中ターゲットを取り出し、
/// パネルの現在選択でショートカットを更新する。処理したら true。
async fn commit_pending(
    http: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    root: &str,
    genre: Option<String>,
    action_value: Option<String>,
) -> bool {
    let guild_id = interaction.guild_id.map(|g| g.get()).unwrap_or(0);
    let user_id = interaction.user.id.get();
    let pending = data
        .pending_quick_edits
        .lock()
        .unwrap()
        .remove(&(guild_id, user_id));
    let Some(pending) = pending else {
        return false;
    };
    let Some(item_id) = pending.item_id.clone() else {
        return false;
    };
    let Some(value) = action_value else {
        let _ = respond_ephemeral(http, interaction, "機能を選択してから押してください。").await;
        // 保留は消費しない（選び直して再試行できるように戻す）。
        data.pending_quick_edits
            .lock()
            .unwrap()
            .insert((guild_id, user_id), pending);
        return true;
    };
    let mut action = crate::logic::general::shortcut_settings::ShortcutAction::new(root, &value);
    action.genre = genre;
    let params = if pending.params.is_empty() {
        None
    } else {
        Some(pending.params.clone())
    };
    match super::shortcuts::update_shortcut(
        data,
        guild_id as i64,
        user_id as i64,
        &item_id,
        None,
        Some(action),
        params,
    ) {
        Ok(_) => {
            let _ = respond_ephemeral(http, interaction, "ショートカットを更新しました。").await;
        }
        Err(message) => {
            let _ = respond_ephemeral(http, interaction, &message).await;
        }
    }
    true
}

/// /general 編集パネルの「決定」（panel.rs から呼ばれる、バッチ BT）。
pub async fn handle_panel_commit(
    http: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &crate::logic::general::panel::GeneralPanelState,
) -> bool {
    commit_pending(
        http,
        data,
        interaction,
        "general",
        state.genre.clone(),
        state.action.clone(),
    )
    .await
}

/// /support 編集パネルの「決定」（support/panel.rs から呼ばれる）。
pub async fn handle_panel_commit_support(
    http: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    state: &crate::features::support::panel::PanelUiState,
) -> bool {
    commit_pending(
        http,
        data,
        interaction,
        "support",
        state.genre.clone(),
        state.action.clone(),
    )
    .await
}

/// 全機能から検索して直接実行します
///
/// （原本 QuickCog.quick）
#[poise::command(slash_command)]
pub async fn quick(
    ctx: Context<'_>,
    #[description = "実行する機能（入力すると候補が出ます）"]
    #[autocomplete = "autocomplete_action"]
    action: String,
) -> Result<(), Error> {
    let data = ctx.data();
    let http = ctx.serenity_context();
    let owner = ctx.author().id.get();
    let specs = default_registry_specs();
    match resolve_action(&specs, &action) {
        QuickResolution::NotFound => {
            ctx.send(
                CreateReply::default()
                    .content(NOT_FOUND_MESSAGE)
                    .ephemeral(true),
            )
            .await?;
        }
        QuickResolution::Ready(spec) => {
            let spec = spec.clone();
            execute_from_command(ctx, &spec, &[]).await?;
        }
        QuickResolution::NeedsParams(spec, missing) => {
            let missing: Vec<_> = missing.into_iter().cloned().collect();
            let text = missing_params_text(spec, &missing.iter().collect::<Vec<_>>());
            let message = ctx
                .send(
                    CreateReply::default()
                        .content(text)
                        .components(vec![CreateActionRow::Buttons(vec![
                            CreateButton::new("quick:input")
                                .label("不足分を入力")
                                .style(ButtonStyle::Primary),
                            CreateButton::new("quick:cancel")
                                .label("やめる")
                                .style(ButtonStyle::Secondary),
                        ])])
                        .ephemeral(true),
                )
                .await?
                .into_message()
                .await?;
            let shard = http.shard.clone();
            let Some(interaction) =
                wait_owner_action(http, &shard, &message, owner, PANEL_TIMEOUT).await
            else {
                disable_components(http, &message).await;
                return Ok(());
            };
            if interaction.data.custom_id == "quick:cancel" {
                interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::UpdateMessage(
                            CreateInteractionResponseMessage::new()
                                .content(format!(
                                    "「{}」はキャンセルしました。実行していません。",
                                    spec.label
                                ))
                                .components(Vec::new()),
                        ),
                    )
                    .await?;
                return Ok(());
            }
            // quick:input: 不足分をモーダルで入力させる。
            let modal = CreateModal::new("quick:params", "不足している引数の入力").components(
                missing
                    .iter()
                    .take(MAX_MODAL_PARAMS)
                    .map(|param| {
                        CreateActionRow::InputText(
                            CreateInputText::new(
                                InputTextStyle::Short,
                                param.label_or_name(),
                                param.name.clone(),
                            )
                            .required(true)
                            .max_length(200),
                        )
                    })
                    .collect::<Vec<_>>(),
            );
            if let Some(submit) = prompt_modal(
                http,
                &shard,
                &interaction,
                modal,
                "quick:params",
                owner,
                300,
            )
            .await
            {
                let mut converted: Vec<(String, ParamValue)> = Vec::new();
                let mut error: Option<String> = None;
                for param in missing.iter().take(MAX_MODAL_PARAMS) {
                    let raw = modal_field(&submit, &param.name);
                    match convert_param_input(param, &raw) {
                        Ok(value) => converted.push((param.name.clone(), value)),
                        Err(message) => {
                            error = Some(message);
                            break;
                        }
                    }
                }
                if error.is_none() {
                    if let Err(message) = validate_params(spec, &converted) {
                        error = Some(message);
                    }
                }
                if let Some(message) = error {
                    let _ = respond_modal_ephemeral(http, &submit, &message).await;
                    return Ok(());
                }
                // 検証済み。モーダル送信を起点として実行する
                // （Python 版 dispatch_action(interaction=submit) 相当）。
                // vc / game は poise の Context が必要なため、この
                // フローでは general / support / help のみ実行する。
                let source = crate::features::action_source::ActionSource::Modal(&submit);
                dispatch_action(http, data, &source, spec, &converted).await;
            }
        }
    }
    Ok(())
}

/// /general パネルからの入口（パレット対象の一覧を案内する）。
/// /quick 自体はスラッシュコマンドが正の入口で、パネルには dispatch
/// 値を持たないため、ここでは候補一覧を ephemeral で出すだけにする。
pub async fn open_panel(
    ctx: &Context<'_>,
    _data: &Data,
    interaction: &serenity::ComponentInteraction,
    _owner: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let specs = default_registry_specs();
    let choices = autocomplete_choices("", &specs);
    let body = if choices.is_empty() {
        "候補がありません。".to_string()
    } else {
        choices
            .iter()
            .map(|choice| format!("- {}", choice.name))
            .collect::<Vec<_>>()
            .join("\n")
    };
    interaction
        .create_response(
            http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .title("クイックパレット")
                            .description(format!(
                                "`/quick` で機能名を検索して直接実行できます。\n\n{body}"
                            ))
                            .color(0xFFFFFF),
                    )
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(())
}

/// CreateAutocompleteResponse を使う候補構築（テスト・将来の手動応答用）。
pub fn autocomplete_response(query: &str, specs: &[ActionSpec]) -> CreateAutocompleteResponse {
    let mut response = CreateAutocompleteResponse::new();
    for choice in autocomplete_choices(query, specs) {
        response = response.add_string_choice(choice.name, choice.value);
    }
    response
}

// ---------------------------------------------------------------------------
// 利用履歴（action_usage）の配線
// ---------------------------------------------------------------------------

/// support 共通 Json → action_usage 用 Json へ変換する。
fn usage_json_from_common(
    value: &crate::logic::support::common::Json,
) -> crate::logic::support::data_paths::Json {
    use crate::logic::support::common::Json as Common;
    use crate::logic::support::data_paths::Json as Paths;
    match value {
        Common::Null => Paths::Null,
        Common::Bool(b) => Paths::Bool(*b),
        Common::Int(n) => Paths::Int(*n),
        Common::Num(n) => Paths::Float(*n),
        Common::Str(s) => Paths::Str(s.clone()),
        Common::Arr(items) => Paths::Array(items.iter().map(usage_json_from_common).collect()),
        Common::Obj(pairs) => Paths::Object(
            pairs
                .iter()
                .map(|(k, v)| (k.clone(), usage_json_from_common(v)))
                .collect(),
        ),
    }
}

/// action_usage 用 Json → support 共通 Json へ変換する。
fn usage_json_to_common(
    value: &crate::logic::support::data_paths::Json,
) -> crate::logic::support::common::Json {
    use crate::logic::support::common::Json as Common;
    use crate::logic::support::data_paths::Json as Paths;
    match value {
        Paths::Null => Common::Null,
        Paths::Bool(b) => Common::Bool(*b),
        Paths::Int(n) => Common::Int(*n),
        Paths::Float(n) => Common::Num(*n),
        Paths::Str(s) => Common::Str(s.clone()),
        Paths::Array(items) => Common::Arr(items.iter().map(usage_json_to_common).collect()),
        Paths::Object(pairs) => Common::Obj(
            pairs
                .iter()
                .map(|(k, v)| (k.clone(), usage_json_to_common(v)))
                .collect(),
        ),
    }
}

/// 利用を1回分記録する（Python 版 action_usage.record の配線）。
/// レジストリに無い action id は保存しない（ロジック側の仕様）。
pub fn record_action_usage(data: &Data, guild_id: i64, user_id: i64, action_id: &str) {
    let specs = default_registry_specs();
    let is_registered = specs.iter().any(|spec| spec.id == action_id);
    if !is_registered {
        return;
    }
    let section = data
        .guild_settings
        .get_raw_section(guild_id, crate::logic::general::action_usage::SECTION);
    let paths = usage_json_from_common(&section);
    let Some(updated) =
        crate::logic::general::action_usage::apply_record(&paths, user_id, action_id, true)
    else {
        return;
    };
    let updated_common = usage_json_to_common(&updated);
    if let Some(entry) = updated_common.get(&user_id.to_string()) {
        data.guild_settings.update_raw_section(
            guild_id,
            crate::logic::general::action_usage::SECTION,
            &[(user_id.to_string(), Some(entry.clone()))],
            data.monotonic_now(),
        );
    }
}

/// パネルの「よく使う／最近」履歴スペックを返す
/// （Python 版 history_panel_specs の配線）。
pub fn history_specs_for(
    data: &Data,
    guild_id: i64,
    user_id: i64,
    root: &str,
    limit: usize,
) -> Vec<ActionSpec> {
    let section = data
        .guild_settings
        .get_raw_section(guild_id, crate::logic::general::action_usage::SECTION);
    let paths = usage_json_from_common(&section);
    let specs = default_registry_specs();
    crate::logic::general::action_usage::history_panel_specs(&paths, user_id, root, limit, &specs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_registry_has_palette_actions() {
        let specs = default_registry_specs();
        assert!(!specs.is_empty());
        let choices = autocomplete_choices("おみくじ", &specs);
        assert!(choices.iter().any(|c| c.value == "general:omikuji"));
        // shortcut_manage は panel のみで palette 対象外（原本どおり）。
        assert!(autocomplete_choices("ショートカット", &specs)
            .iter()
            .all(|c| c.value != "general:shortcut_manage"));
    }

    #[test]
    fn resolve_ready_and_not_found() {
        let specs = default_registry_specs();
        assert!(matches!(
            resolve_action(&specs, "general:omikuji"),
            QuickResolution::Ready(_)
        ));
        assert_eq!(
            resolve_action(&specs, "general:nope"),
            QuickResolution::NotFound
        );
    }
}
