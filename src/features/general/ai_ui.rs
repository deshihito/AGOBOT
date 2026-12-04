//! AI 既定モデル／思考強度の設定パネル配線。
//! 元: src/core/general/ai_ui.py（AIDefaultView / ReasoningView）と
//!     src/core/general/entry.py の ai_default / reasoning_default 分岐。
//!
//! /general パネルの dispatch から開く。Python 版と同じく応答は
//! ephemeral で、選択の保存結果も ephemeral で返す（パネル自体は
//! 残り、ページ送りや選び直しができる）。タイムアウトは 300 秒。
//! パネルは Components V2 ではなく Embed＋セレクト/ボタン
//! （AGOBOT の既定方針）。

use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateSelectMenu,
    CreateSelectMenuKind, CreateSelectMenuOption,
};

use crate::features::{Context, Data, Error};
use crate::logic::general::ai::{self, deepai_code, omnirush, provider_router, Json};
use crate::logic::general::ai_ui as logic;

use super::ai_client::real_env;
use super::econ::wait_owner_action;

const PANEL_TIMEOUT: Duration = Duration::from_secs(300);
const SELECT_ID: &str = "general:ai_default:select";
const PREV_ID: &str = "general:ai_default:prev";
const NEXT_ID: &str = "general:ai_default:next";
const REASONING_SELECT_ID: &str = "general:ai_reasoning:select";

fn respond_ephemeral(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
    content: &str,
) -> serenity::CreateInteractionResponseMessage {
    let _ = (http, interaction);
    CreateInteractionResponseMessage::new()
        .content(content)
        .ephemeral(true)
}

async fn send_ephemeral(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
    content: &str,
) {
    let _ = interaction
        .create_response(
            http,
            CreateInteractionResponse::Message(respond_ephemeral(http, interaction, content)),
        )
        .await;
}

/// モデル目録を集める（AIDefaultView.create の取得部）。
/// 取得に失敗した経路は空として扱う（Python 版と同じ）。
async fn fetch_models(data: &Data) -> Vec<Json> {
    let clients = &data.ai.clients;
    let auto_logical = if provider_router::enabled(&real_env) {
        let logical = provider_router::logical_model(&real_env);
        Some(if logical.is_empty() {
            String::new()
        } else {
            logical
        })
    } else {
        None
    };
    let kiosapi = clients.fetch_kiosapi_models().await.unwrap_or_default();
    let apinex = clients.fetch_apinex_models().await;
    let numes = clients.fetch_numes_models().await.unwrap_or_default();
    let deepai_entries = clients.deepai_models_cache().await;
    let deepai_choices: Vec<Json> = deepai_code::model_choices(&deepai_entries)
        .into_iter()
        .map(|(id, name)| ai::obj(vec![("id", Json::Str(id)), ("name", Json::Str(name))]))
        .collect();
    let omnirush_choices: Vec<Json> = omnirush::model_choices()
        .into_iter()
        .map(|(id, name)| ai::obj(vec![("id", Json::Str(id)), ("name", Json::Str(name))]))
        .collect();
    logic::build_model_list(
        auto_logical.as_deref(),
        &kiosapi,
        &apinex,
        &numes,
        &deepai_choices,
        &omnirush_choices,
    )
}

fn model_id(model: &Json) -> String {
    match model.get("id") {
        Some(Json::Str(s)) => s.clone(),
        _ => String::new(),
    }
}

fn model_name(model: &Json) -> String {
    match model.get("name") {
        Some(Json::Str(s)) if !s.is_empty() => s.clone(),
        _ => model_id(model),
    }
}

fn page_count(total: usize) -> usize {
    total.div_ceil(logic::MODEL_PAGE_SIZE).max(1)
}

fn default_embed(data: &Data, models: &[Json], page: usize, owner: u64) -> CreateEmbed {
    let current = data
        .ai
        .saved_model(owner)
        .unwrap_or_else(|| deepai_code::default_prefixed_model(&real_env));
    CreateEmbed::new()
        .title("AI設定")
        .description(logic::ai_settings_description(
            &current,
            page,
            page_count(models.len()),
            models.len(),
        ))
        .color(0xFFFFFF)
}

fn default_components(models: &[Json], page: usize, current: &str) -> Vec<CreateActionRow> {
    let start = page * logic::MODEL_PAGE_SIZE;
    let page_models: Vec<&Json> = models
        .iter()
        .skip(start)
        .take(logic::MODEL_PAGE_SIZE)
        .collect();
    let mut options: Vec<CreateSelectMenuOption> = page_models
        .iter()
        .map(|model| {
            let id = model_id(model);
            let mut label = model_name(model);
            if matches!(model.get("requires_training_optin"), Some(Json::Bool(true))) {
                label.push_str("（同意が必要）");
            }
            CreateSelectMenuOption::new(label.chars().take(100).collect::<String>(), id.clone())
                .default_selection(id == current)
        })
        .collect();
    if options.is_empty() {
        let fallback = deepai_code::default_prefixed_model(&real_env);
        options.push(CreateSelectMenuOption::new(fallback.clone(), fallback));
    }
    let mut rows = vec![CreateActionRow::SelectMenu(
        CreateSelectMenu::new(SELECT_ID, CreateSelectMenuKind::String { options })
            .placeholder("デフォルトAIを選択"),
    )];
    if page_count(models.len()) > 1 {
        rows.push(CreateActionRow::Buttons(vec![
            CreateButton::new(PREV_ID)
                .label("前のページ")
                .style(ButtonStyle::Secondary),
            CreateButton::new(NEXT_ID)
                .label("次のページ")
                .style(ButtonStyle::Secondary),
        ]));
    }
    rows
}

/// /general パネルからの入口（dispatch 値 "ai_default"）。
pub async fn open_ai_default(
    ctx: &Context<'_>,
    data: &Data,
    interaction: &ComponentInteraction,
    owner: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let _ = interaction
        .create_response(
            http,
            CreateInteractionResponse::Defer(
                CreateInteractionResponseMessage::new().ephemeral(true),
            ),
        )
        .await;
    let models = fetch_models(data).await;
    if models.is_empty() {
        let _ = interaction
            .create_followup(
                http,
                serenity::CreateInteractionResponseFollowup::new()
                    .content("モデル一覧を取得できませんでした。時間をおいて再試行してください。")
                    .ephemeral(true),
            )
            .await;
        return Ok(());
    }
    let model_ids: std::collections::HashSet<String> = models
        .iter()
        .map(model_id)
        .filter(|id| !id.is_empty())
        .collect();
    let mut page = 0usize;
    let current = data
        .ai
        .saved_model(owner)
        .unwrap_or_else(|| deepai_code::default_prefixed_model(&real_env));
    let message = interaction
        .create_followup(
            http,
            serenity::CreateInteractionResponseFollowup::new()
                .embed(default_embed(data, &models, page, owner))
                .components(default_components(&models, page, &current))
                .ephemeral(true),
        )
        .await?;
    let shard = http.shard.clone();
    loop {
        let Some(action) = wait_owner_action(http, &shard, &message, owner, PANEL_TIMEOUT).await
        else {
            break;
        };
        match action.data.custom_id.as_str() {
            SELECT_ID => {
                let selected = match &action.data.kind {
                    serenity::ComponentInteractionDataKind::StringSelect { values } => {
                        values.first().cloned().unwrap_or_default()
                    }
                    _ => String::new(),
                };
                if !model_ids.contains(&selected) {
                    send_ephemeral(
                        http,
                        &action,
                        "選択したモデルは現在のモデル一覧にありません。設定画面を開き直してください。",
                    )
                    .await;
                    continue;
                }
                data.ai.save_model(owner, &selected);
                send_ephemeral(http, &action, &logic::model_saved_message(&selected)).await;
            }
            PREV_ID | NEXT_ID => {
                let delta: i64 = if action.data.custom_id == PREV_ID {
                    -1
                } else {
                    1
                };
                match logic::next_page(page, delta, page_count(models.len())) {
                    Ok(next) => {
                        page = next;
                        let current = data
                            .ai
                            .saved_model(owner)
                            .unwrap_or_else(|| deepai_code::default_prefixed_model(&real_env));
                        let _ = action
                            .create_response(
                                http,
                                CreateInteractionResponse::UpdateMessage(
                                    CreateInteractionResponseMessage::new()
                                        .embed(default_embed(data, &models, page, owner))
                                        .components(default_components(&models, page, &current)),
                                ),
                            )
                            .await;
                    }
                    Err(message) => {
                        send_ephemeral(http, &action, &message).await;
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// /general パネルからの入口（dispatch 値 "reasoning_default"）。
pub async fn open_reasoning(
    ctx: &Context<'_>,
    data: &Data,
    interaction: &ComponentInteraction,
    owner: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let _ = interaction
        .create_response(
            http,
            CreateInteractionResponse::Defer(
                CreateInteractionResponseMessage::new().ephemeral(true),
            ),
        )
        .await;
    let model_id = data
        .ai
        .saved_model(owner)
        .unwrap_or_else(|| deepai_code::default_prefixed_model(&real_env));
    let efforts = match logic::reasoning_decision(&model_id) {
        logic::ReasoningDecision::Show(efforts) => efforts,
        logic::ReasoningDecision::Unavailable(message) => {
            let _ = interaction
                .create_followup(
                    http,
                    serenity::CreateInteractionResponseFollowup::new()
                        .content(message)
                        .ephemeral(true),
                )
                .await;
            return Ok(());
        }
    };
    let current = data.ai.saved_reasoning_effort(owner);
    let options: Vec<CreateSelectMenuOption> =
        logic::reasoning_options(&efforts, current.as_deref())
            .into_iter()
            .map(|option| {
                CreateSelectMenuOption::new(option.label, option.value)
                    .default_selection(option.default)
            })
            .collect();
    let embed = CreateEmbed::new()
        .title("思考強度設定")
        .description(logic::reasoning_description(
            &model_id,
            current.as_deref(),
            &efforts,
        ))
        .color(0xFFFFFF);
    let message = interaction
        .create_followup(
            http,
            serenity::CreateInteractionResponseFollowup::new()
                .embed(embed)
                .components(vec![CreateActionRow::SelectMenu(
                    CreateSelectMenu::new(
                        REASONING_SELECT_ID,
                        CreateSelectMenuKind::String { options },
                    )
                    .placeholder("思考強度を選択"),
                )])
                .ephemeral(true),
        )
        .await?;
    let shard = http.shard.clone();
    loop {
        let Some(action) = wait_owner_action(http, &shard, &message, owner, PANEL_TIMEOUT).await
        else {
            break;
        };
        if action.data.custom_id != REASONING_SELECT_ID {
            continue;
        }
        let selected = match &action.data.kind {
            serenity::ComponentInteractionDataKind::StringSelect { values } => {
                values.first().cloned().unwrap_or_default()
            }
            _ => String::new(),
        };
        match logic::validate_reasoning_selection(&selected, &efforts) {
            Ok(Some(effort)) => {
                data.ai.save_reasoning_effort(owner, &effort);
                send_ephemeral(http, &action, &logic::reasoning_saved_message(&effort)).await;
            }
            Ok(None) => {
                data.ai.clear_reasoning_effort(owner);
                send_ephemeral(
                    http,
                    &action,
                    &logic::reasoning_saved_message("モデルの既定値"),
                )
                .await;
            }
            Err(message) => {
                send_ephemeral(http, &action, &message).await;
            }
        }
    }
    Ok(())
}
