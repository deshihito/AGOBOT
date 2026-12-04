//! コメントガチャの /support 設定パネル。
//! 元: src/core/support/commentgacha.py（CommentGachaSettingsView）。
//!
//! 設定の正は guild_settings の commentgacha セクション
//! （features/general/commentgacha.rs の load_settings と同じ正規化）。
//! パネルは ephemeral で開き、300秒で閉じる。Components V2 では
//! なく Embed＋セレクト/ボタン（AGOBOT の既定方針）。

use std::time::Duration;

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ChannelId, ChannelType, ComponentInteraction, CreateActionRow, CreateButton,
    CreateEmbed, CreateInteractionResponse, CreateInteractionResponseMessage, CreateSelectMenu,
    CreateSelectMenuKind, CreateSelectMenuOption,
};

use crate::features::{Data, Error};
use crate::logic::general::commentgacha::{
    cooldown_label, CommentGachaSettings, COOLDOWN_PRESETS, MAX_BLOCKED_CHANNELS, SECTION,
};
use crate::logic::support::commentgacha as logic;
use crate::logic::support::common::Json as CommonJson;
use crate::logic::support::messages::MANAGE_GUILD_REQUIRED;

const PANEL_TIMEOUT: Duration = Duration::from_secs(300);
const SOURCE_ID: &str = "support:commentgacha:source";
const TRIGGER_ID: &str = "support:commentgacha:trigger";
const COOLDOWN_ID: &str = "support:commentgacha:cooldown";
const TOGGLE_ID: &str = "support:commentgacha:toggle";

fn panel_embed(settings: &CommentGachaSettings, notice: Option<&str>) -> CreateEmbed {
    CreateEmbed::new()
        .title("コメントガチャ設定")
        .description(logic::settings_description(settings, notice))
        .color(0xFFFFFF)
}

fn channel_select(custom_id: &str, placeholder: &str, current: &[i64]) -> CreateSelectMenu {
    CreateSelectMenu::new(
        custom_id,
        CreateSelectMenuKind::Channel {
            channel_types: Some(vec![ChannelType::Text, ChannelType::News]),
            default_channels: Some(
                current
                    .iter()
                    .map(|id| ChannelId::new(*id as u64))
                    .collect(),
            ),
        },
    )
    .placeholder(placeholder)
    .min_values(0)
    .max_values(MAX_BLOCKED_CHANNELS as u8)
}

fn panel_components(settings: &CommentGachaSettings) -> Vec<CreateActionRow> {
    let options: Vec<CreateSelectMenuOption> = COOLDOWN_PRESETS
        .iter()
        .map(|seconds| {
            CreateSelectMenuOption::new(
                format!("クールダウン: {}", cooldown_label(*seconds).unwrap_or("")),
                seconds.to_string(),
            )
            .default_selection(*seconds == settings.cooldown_seconds)
        })
        .collect();
    vec![
        CreateActionRow::SelectMenu(channel_select(
            SOURCE_ID,
            "掘り返し元にできないチャンネル",
            &settings.blocked_source_channel_ids,
        )),
        CreateActionRow::SelectMenu(channel_select(
            TRIGGER_ID,
            "発動できないチャンネル",
            &settings.blocked_trigger_channel_ids,
        )),
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(COOLDOWN_ID, CreateSelectMenuKind::String { options })
                .placeholder("クールダウン（チャンネル単位）"),
        ),
        CreateActionRow::Buttons(vec![CreateButton::new(TOGGLE_ID)
            .label(if settings.enabled {
                "オフにする"
            } else {
                "オンにする"
            })
            .style(if settings.enabled {
                ButtonStyle::Danger
            } else {
                ButtonStyle::Success
            })]),
    ]
}

fn save_values(data: &Data, guild_id: i64, values: &[(String, Option<CommonJson>)]) {
    data.guild_settings
        .update_raw_section(guild_id, SECTION, values, data.monotonic_now());
}

fn ids_json(ids: &[u64]) -> CommonJson {
    CommonJson::Arr(ids.iter().map(|id| CommonJson::Int(*id as i64)).collect())
}

/// 設定画面を開く（/support パネル dispatch の "commentgacha" から）。
pub async fn open_settings(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) -> Result<(), Error> {
    let Some(guild_id) = interaction.guild_id else {
        return super::respond_ephemeral(ctx, interaction, "この設定はサーバー内で利用できます。")
            .await;
    };
    let guild_key = guild_id.get() as i64;
    let owner = interaction.user.id;
    let mut settings = crate::features::general::commentgacha::load_settings(data, guild_key);
    interaction
        .create_response(
            ctx,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .embed(panel_embed(&settings, None))
                    .components(panel_components(&settings))
                    .ephemeral(true),
            ),
        )
        .await?;
    let message = interaction.get_response(ctx).await?;
    let mut stream = message
        .await_component_interactions(&ctx.shard)
        .timeout(PANEL_TIMEOUT)
        .stream();
    while let Some(action) = stream.next().await {
        if action.user.id != owner {
            continue;
        }
        if !super::can_manage_member(action.member.as_ref()) {
            let _ = super::respond_ephemeral(ctx, &action, MANAGE_GUILD_REQUIRED).await;
            continue;
        }
        let custom_id = action.data.custom_id.as_str();
        let notice: String = match custom_id {
            SOURCE_ID | TRIGGER_ID => {
                let values = match &action.data.kind {
                    serenity::ComponentInteractionDataKind::ChannelSelect { values } => {
                        values.iter().map(|id| id.get()).collect::<Vec<u64>>()
                    }
                    _ => Vec::new(),
                };
                if custom_id == SOURCE_ID {
                    save_values(
                        data,
                        guild_key,
                        &[(
                            "blocked_source_channel_ids".to_string(),
                            Some(ids_json(&values)),
                        )],
                    );
                    "掘り返し元にできないチャンネルを更新しました。".to_string()
                } else {
                    save_values(
                        data,
                        guild_key,
                        &[(
                            "blocked_trigger_channel_ids".to_string(),
                            Some(ids_json(&values)),
                        )],
                    );
                    "発動できないチャンネルを更新しました。".to_string()
                }
            }
            COOLDOWN_ID => {
                let selected = match &action.data.kind {
                    serenity::ComponentInteractionDataKind::StringSelect { values } => {
                        values.first().and_then(|v| v.parse::<i64>().ok())
                    }
                    _ => None,
                };
                let Some(seconds) = selected else {
                    continue;
                };
                save_values(
                    data,
                    guild_key,
                    &[(
                        "cooldown_seconds".to_string(),
                        Some(CommonJson::Int(seconds)),
                    )],
                );
                format!(
                    "クールダウンを{}にしました。",
                    cooldown_label(seconds).unwrap_or("")
                )
            }
            TOGGLE_ID => {
                let notice = logic::toggle_notice(settings.enabled);
                save_values(
                    data,
                    guild_key,
                    &[(
                        "enabled".to_string(),
                        Some(CommonJson::Bool(!settings.enabled)),
                    )],
                );
                notice
            }
            _ => continue,
        };
        settings = crate::features::general::commentgacha::load_settings(data, guild_key);
        let _ = action
            .create_response(
                ctx,
                CreateInteractionResponse::UpdateMessage(
                    CreateInteractionResponseMessage::new()
                        .embed(panel_embed(&settings, Some(&notice)))
                        .components(panel_components(&settings)),
                ),
            )
            .await;
    }
    Ok(())
}
