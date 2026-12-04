//! オプトアウト設定パネルの配線。
//! 元: src/core/general/optout_ui.py（OptOutSettingsView）と
//!     src/core/general/optout.py（set_optout / get_optouts）。
//!
//! /general パネルの dispatch 値 "optout_settings" から開く。
//! 状態は KV 名前空間 optout_preferences（キー=ユーザーID、値=
//! {feature: bool}）で、読み取りは features/general/commentgacha.rs の
//! opted_out と同じ形式。MIQ 分だけは MIQ prefs の refuse が正。
//! パネルは Components V2 ではなく Embed＋ボタン（AGOBOT の既定方針）。

use std::collections::HashMap;
use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed,
    CreateInteractionResponse, CreateInteractionResponseMessage,
};

use crate::features::{Context, Data, Error};
use crate::logic::general::optout::{
    self, plan_set_optout, RawFlag, SetPlan, FEATURES, OPTOUT_NAMESPACE,
};
use crate::logic::general::optout_ui as ui_logic;
use crate::logic::support::common::Json as SupportJson;
use crate::shared::kv::KvStore;

use super::econ::wait_owner_action;
use super::miq;

const PANEL_TIMEOUT: Duration = Duration::from_secs(300);
const CUSTOM_ID_PREFIX: &str = "general:optout:";

fn custom_id(key: &str) -> String {
    format!("{CUSTOM_ID_PREFIX}{key}")
}

/// KV から現在の生フラグを読む（commentgacha.opted_out と同じ解釈）。
fn load_raw_flags(store: &KvStore, user_id: u64) -> Vec<(String, RawFlag)> {
    let map = store.load_local();
    let Some(raw) = map.get(&user_id.to_string()) else {
        return Vec::new();
    };
    match raw {
        SupportJson::Obj(pairs) => pairs
            .iter()
            .map(|(key, value)| {
                let flag = match value {
                    SupportJson::Bool(true) => RawFlag::True,
                    SupportJson::Bool(false) => RawFlag::False,
                    _ => RawFlag::Other,
                };
                (key.clone(), flag)
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// パネル表示用の状態（KV 分＋MIQ 分）。
fn load_state(data: &Data, user_id: u64) -> HashMap<String, bool> {
    let store = KvStore::new(OPTOUT_NAMESPACE);
    let flags = load_raw_flags(&store, user_id);
    let values = optout::get_optouts(&flags);
    let mut state = HashMap::new();
    for feature in FEATURES {
        state.insert(feature.to_string(), values.get(feature));
    }
    state.insert(ui_logic::MIQ_KEY.to_string(), miq::refuse_of(data, user_id));
    state
}

/// set_optout の保存（計画どおり Store / DeleteOrStore を実行）。
fn save_optout(store: &mut KvStore, user_id: u64, feature: &str, value: bool) -> bool {
    let flags = load_raw_flags(store, user_id);
    let Ok(plan) = plan_set_optout(&flags, feature, value) else {
        return false;
    };
    let key = user_id.to_string();
    match plan {
        SetPlan::Store(values) => {
            let obj = SupportJson::Obj(
                FEATURES
                    .iter()
                    .map(|f| (f.to_string(), SupportJson::Bool(values.get(f))))
                    .collect(),
            );
            store.set(&key, obj).is_ok()
        }
        SetPlan::DeleteOrStore(_) => store.delete(&key).is_ok(),
    }
}

fn panel_embed(state: &HashMap<String, bool>) -> CreateEmbed {
    CreateEmbed::new()
        .title(ui_logic::EMBED_TITLE)
        .description(ui_logic::embed_description(state))
        .color(ui_logic::EMBED_COLOR)
}

fn panel_components(state: &HashMap<String, bool>) -> Vec<CreateActionRow> {
    ui_logic::TOGGLES
        .iter()
        .map(|(key, label)| {
            let on = state.get(*key).copied().unwrap_or(false);
            CreateActionRow::Buttons(vec![CreateButton::new(custom_id(key))
                .label(ui_logic::toggle_button_label(label, on))
                .style(if on {
                    ButtonStyle::Danger
                } else {
                    ButtonStyle::Secondary
                })])
        })
        .collect()
}

/// /general パネルからの入口（dispatch 値 "optout_settings"）。
pub async fn open_panel(
    ctx: &Context<'_>,
    data: &Data,
    interaction: &ComponentInteraction,
    owner: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let mut state = load_state(data, owner);
    interaction
        .create_response(
            http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .embed(panel_embed(&state))
                    .components(panel_components(&state))
                    .ephemeral(true),
            ),
        )
        .await?;
    let message = interaction.get_response(http).await?;
    let shard = http.shard.clone();
    loop {
        let Some(action) = wait_owner_action(http, &shard, &message, owner, PANEL_TIMEOUT).await
        else {
            break;
        };
        let Some(key) = action.data.custom_id.strip_prefix(CUSTOM_ID_PREFIX) else {
            continue;
        };
        let key = key.to_string();
        let new_value = ui_logic::toggled_value(&state, &key);
        let ok = if key == ui_logic::MIQ_KEY {
            miq::set_refuse(data, owner, new_value)
        } else {
            let mut store = KvStore::new(OPTOUT_NAMESPACE);
            save_optout(&mut store, owner, &key, new_value)
        };
        state = load_state(data, owner);
        let _ = action
            .create_response(
                http,
                CreateInteractionResponse::UpdateMessage(
                    CreateInteractionResponseMessage::new()
                        .embed(panel_embed(&state))
                        .components(panel_components(&state)),
                ),
            )
            .await;
        if !ok {
            let _ = action
                .create_followup(
                    http,
                    serenity::CreateInteractionResponseFollowup::new()
                        .content(ui_logic::SAVE_FAILED_MESSAGE)
                        .ephemeral(true),
                )
                .await;
        }
    }
    Ok(())
}
