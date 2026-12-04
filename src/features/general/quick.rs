//! /quick クイックパレット配線（原本: src/core/general/quick/cog.py）。
//!
//! `/quick` 本体は実行ロジックを持たず、レジストリ検索（オートコン
//! プリート）と、required 引数がある場合の補完フロー（本人専用ビュー→
//! モーダル→型変換・検証）だけを行う。実行は原本では root ごとの既存
//! dispatch へ委譲する（general は GeneralCog.dispatch_general、
//! すなわち /general パネルの dispatch と同じ値体系）。
//!
//! TODO（統合待ち）: panel.rs の `dispatch` は非公開関数のため、
//! 現時点では実行委譲を `dispatch_delegated` のスタブに分離してある。
//! 統合時に panel 側 dispatch を公開化（または共通化）し、
//! `dispatch_delegated` の中身を差し替えること。vc / game / support
//! root の dispatch 委譲先も同様に未接続。
//!
//! Python 版との差分:
//! - レジストリは general / vc / help のビルダから構築する。game は
//!   ゲームカタログ、support はサポートパネルの正リストが供給元で、
//!   どちらも配線層に未接続のため現状は含まれない（TODO）。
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
    build_help_actions, build_vc_actions, default_general_specs,
};
use crate::logic::general::quick::{
    autocomplete_choices, convert_param_input, missing_params_text, resolve_action,
    validate_params, ActionSpec, ParamValue, QuickResolution, NOT_FOUND_MESSAGE,
};

const PANEL_TIMEOUT: Duration = Duration::from_secs(300);
/// モーダルに入れられる入力欄の上限（Discord の制約、Python 版も最大5件）。
const MAX_MODAL_PARAMS: usize = 5;

/// 既定レジストリのスペック一覧を構築する（Python 版 default_registry 相当）。
///
/// general / vc / help のみ。game / support は供給元未接続のため含まない。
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

/// 実行委譲のスタブ（TODO: 統合時に panel dispatch 等へ差し替え）。
///
/// 原本 dispatch_action の委譲先:
/// - root == "general": panel の dispatch（値 = spec.value）
/// - root == "vc": VC dispatch（値 = spec.value、params は ParamSpec の
///   キーに絞って渡す）
/// - root == "game" / "support" / "help": 各ハブの dispatch
#[allow(dead_code)]
async fn dispatch_delegated(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
    spec: &ActionSpec,
    _params: &[(String, ParamValue)],
) {
    let _ = respond_ephemeral(
        http,
        interaction,
        &format!(
            "「{}」の実行委譲は未接続です（TODO: panel dispatch 統合待ち）。",
            spec.label
        ),
    )
    .await;
}

/// /quick: 全機能から検索して直接実行する（原本 QuickCog.quick）。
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
            // TODO: dispatch 委譲（dispatch_delegated 参照）。スラッシュ
            // コマンドの Interaction は ComponentInteraction ではないため、
            // 統合時は委譲先のシグネチャに合わせてここを差し替える。
            let _ = (data, http);
            ctx.send(
                CreateReply::default()
                    .content(format!(
                        "「{}」の実行委譲は未接続です（TODO: panel dispatch 統合待ち）。",
                        spec.label
                    ))
                    .ephemeral(true),
            )
            .await?;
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
                // 検証済み。実行委譲は統合待ち（submit は ModalInteraction
                // のため、委譲先が決まったらここで followup へ切り替える）。
                let _ = respond_modal_ephemeral(
                    http,
                    &submit,
                    &format!(
                        "「{}」の引数を受け付けました。実行委譲は未接続です（TODO）。",
                        spec.label
                    ),
                )
                .await;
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
