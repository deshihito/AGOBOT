//! 警告（warnings）の Discord 配線。
//! 元: core/support/server_assist/features/warnings.py
//!
//! 呼び出し形態は Python 版に合わせる:
//! - パネルのメンバー選択 → 理由モーダル → 警告を記録し、
//!   ログ送信・対象への DM・エスカレーション（キック/タイムアウト）を
//!   行う。いずれも永続 View の custom_id（assist:warn:*）で振り分ける。
//! - 履歴は KVStore namespace `server_assist_warnings` に
//!   `guild_id:user_id` をキーとして保存する。

use poise::serenity_prelude as serenity;
use serenity::{
    ComponentInteraction, CreateActionRow, CreateEmbed, CreateInputText, CreateInteractionResponse,
    CreateMessage, CreateModal, CreateSelectMenu, CreateSelectMenuKind, EditMember, GuildId,
    InputTextStyle, ModalInteraction, Timestamp, UserId,
};

use super::modal_value;
use crate::features::{Data, Error};
use crate::logic::support::server_assist::timed::format_iso_utc;
use crate::logic::support::server_assist::warnings::{
    self, WarningsSettings, PANEL_DESCRIPTION, WARN_COOLDOWN,
};
use crate::logic::support::server_assist::{truncate_chars, Json};

/// 現在時刻（Unix 秒）。
fn now_epoch_seconds() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

pub const MEMBER_SELECT_ID: &str = "assist:warn:member";
pub const REASON_MODAL_ID: &str = "assist:warn:reason_modal";

const COLOR: u32 = 0xFFFFFF;

fn settings(data: &Data, guild_id: i64) -> WarningsSettings {
    data.guild_settings.ensure_loaded(data.monotonic_now());
    warnings::settings(&data.guild_settings.get_section(guild_id, warnings::KEY))
}

/// パネル Embed（Python 版 build_panel_embed）。
pub fn panel_embed() -> CreateEmbed {
    CreateEmbed::new()
        .title("警告")
        .description(PANEL_DESCRIPTION)
        .color(COLOR)
}

/// パネルのコンポーネント（メンバー選択）。
pub fn panel_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::SelectMenu(
        CreateSelectMenu::new(
            MEMBER_SELECT_ID,
            CreateSelectMenuKind::User {
                default_users: None,
            },
        )
        .placeholder("警告するメンバーを選ぶ")
        .min_values(1)
        .max_values(1),
    )]
}

/// 操作者が警告を出せるか（Python 版 _can_warn）。
/// subject は (administrator, manage_guild, ロール ID 一覧)。
/// member が None（ギルド外）なら in_guild=false。
fn can_warn_here(data: &Data, guild_id: i64, subject: Option<(bool, bool, Vec<i64>)>) -> bool {
    let current = settings(data, guild_id);
    let in_guild = subject.is_some();
    let (administrator, manage_guild, role_ids) = subject.unwrap_or((false, false, Vec::new()));
    warnings::can_warn(
        administrator,
        manage_guild,
        in_guild,
        current.mod_role_id,
        &role_ids,
    )
}

/// Member から can_warn 用の subject を作る。
fn subject_of_member(member: Option<&serenity::Member>) -> Option<(bool, bool, Vec<i64>)> {
    member.map(|m| {
        let permissions = m.permissions.unwrap_or_default();
        (
            permissions.administrator(),
            permissions.manage_guild(),
            m.roles.iter().map(|r| r.get() as i64).collect(),
        )
    })
}

/// メンバー選択: 権限を確認して理由モーダルを開く
/// （Python 版 handle_member_select）。
pub async fn handle_member_select(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) -> Result<(), Error> {
    let Some(guild_id) = interaction.guild_id else {
        return super::respond_ephemeral(ctx, interaction, "サーバー内で実行してください。").await;
    };
    let guild_i64 = guild_id.get() as i64;
    if !can_warn_here(
        data,
        guild_i64,
        subject_of_member(interaction.member.as_ref()),
    ) {
        return super::respond_ephemeral(
            ctx,
            interaction,
            "警告を出せるのは「サーバーの管理」権限か、設定したモデレーターロールを持つ人だけです。",
        )
        .await;
    }
    let serenity::ComponentInteractionDataKind::UserSelect { values } = &interaction.data.kind
    else {
        return Ok(());
    };
    let Some(target_id) = values.first().copied() else {
        return Ok(());
    };
    // 対象の表示名（解決済みデータ優先、無ければメンバー取得）。
    let target_name = match interaction.data.resolved.users.get(&target_id) {
        Some(user) => {
            let nick = interaction
                .data
                .resolved
                .members
                .get(&target_id)
                .and_then(|m| m.nick.clone())
                .filter(|n| !n.is_empty());
            nick.unwrap_or_else(|| super::display_name(user, None))
        }
        None => match guild_id.member(ctx, target_id).await {
            Ok(member) => member.display_name().to_string(),
            Err(_) => {
                return super::respond_ephemeral(
                    ctx,
                    interaction,
                    "対象のメンバーが見つかりませんでした。",
                )
                .await;
            }
        },
    };
    {
        let mut pending = data.assist.pending_warn.lock().unwrap();
        pending.insert(
            (guild_i64, interaction.user.id.get() as i64),
            (target_id.get() as i64, target_name),
        );
    }
    let modal =
        CreateModal::new(REASON_MODAL_ID, "警告理由").components(vec![CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Paragraph, "理由", "reason")
                .max_length(500)
                .required(true)
                .placeholder("警告の理由を入力してください"),
        )]);
    interaction
        .create_response(ctx, CreateInteractionResponse::Modal(modal))
        .await?;
    Ok(())
}

/// 理由モーダルの送信（Python 版 WarnReasonModal.on_submit）。
pub async fn handle_reason_submit(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ModalInteraction,
) -> Result<(), Error> {
    let Some(guild_id) = interaction.guild_id else {
        return super::respond_ephemeral_modal(ctx, interaction, "サーバー内で実行してください。")
            .await;
    };
    let guild_i64 = guild_id.get() as i64;
    let moderator_id = interaction.user.id.get() as i64;
    let pending = {
        let pending = data.assist.pending_warn.lock().unwrap();
        pending.get(&(guild_i64, moderator_id)).cloned()
    };
    let Some((target_id, target_name)) = pending else {
        return super::respond_ephemeral_modal(
            ctx,
            interaction,
            "対象のメンバー情報が見つかりませんでした。もう一度選んでください。",
        )
        .await;
    };
    if !can_warn_here(
        data,
        guild_i64,
        subject_of_member(interaction.member.as_ref()),
    ) {
        return super::respond_ephemeral_modal(
            ctx,
            interaction,
            "警告を出せるのは「サーバーの管理」権限か、設定したモデレーターロールを持つ人だけです。",
        )
        .await;
    }
    let current = settings(data, guild_i64);
    if !current.enabled {
        return super::respond_ephemeral_modal(ctx, interaction, "警告機能は現在オフです。").await;
    }
    let acquired = {
        let mut cooldowns = data.assist.warn_cooldowns.lock().unwrap();
        cooldowns.try_acquire(
            (guild_i64, moderator_id, target_id),
            data.monotonic_now(),
            WARN_COOLDOWN,
        )
    };
    if !acquired {
        return super::respond_ephemeral_modal(
            ctx,
            interaction,
            "同じメンバーへの連続警告は少し待ってください。",
        )
        .await;
    }
    super::defer_modal(ctx, interaction, false).await?;

    let reason_raw = modal_value(interaction, "reason");
    let reason_trimmed = reason_raw.trim();
    let reason = if reason_trimmed.is_empty() {
        "理由なし".to_string()
    } else {
        truncate_chars(reason_trimmed, 500)
    };
    let warning = Json::Obj(vec![
        ("id".into(), Json::Str(super::gen_id(12))),
        ("moderator_id".into(), Json::Int(moderator_id)),
        ("reason".into(), Json::Str(reason.clone())),
        (
            "created_at".into(),
            Json::Str(format_iso_utc(now_epoch_seconds())),
        ),
    ]);
    let key = warnings::cache_key(guild_i64, target_id);
    let existing = data
        .assist
        .warnings_entries
        .get(&key)
        .map(|v| super::to_assist(&v));
    let (entry, total) = warnings::record_warning(existing.as_ref(), guild_i64, target_id, warning);
    data.assist
        .warnings_entries
        .put(&key, super::from_assist(&entry));

    // エスカレーション。
    let escalation = apply_escalation(ctx, guild_id, target_id, &current, total).await;

    // ログ送信。
    if let Some(channel_id) = current.log_channel_id {
        let log = warnings::log_embed(
            &target_name,
            target_id,
            moderator_id,
            &reason,
            total,
            escalation.as_deref(),
        );
        let mut embed = CreateEmbed::new()
            .title("警告を記録しました")
            .color(COLOR)
            .field("対象", log.target_field, false)
            .field("理由", log.reason_field, false)
            .field("実行者", log.moderator_field, true)
            .field("通算", log.total_field, true);
        if let Some(field) = log.escalation_field {
            embed = embed.field("自動エスカレーション", field, false);
        }
        let channel = serenity::ChannelId::new(channel_id as u64);
        if channel
            .send_message(ctx, CreateMessage::new().embed(embed))
            .await
            .is_err()
        {
            tracing::warn!("警告ログを送信できませんでした: guild={guild_i64}");
        }
    }

    // 対象への DM。
    let guild_name = ctx
        .cache
        .guild(guild_id)
        .map(|g| g.name.clone())
        .unwrap_or_else(|| "サーバー".to_string());
    let dm_text = format!(
        "{} で警告を受けました。\n理由: {}\n通算: {}件",
        guild_name, reason, total
    );
    let dm_ok = match UserId::new(target_id as u64).create_dm_channel(ctx).await {
        Ok(channel) => channel
            .send_message(ctx, CreateMessage::new().content(dm_text))
            .await
            .is_ok(),
        Err(_) => false,
    };

    let mut text = format!("{} に警告を記録しました（通算{}件）", target_name, total);
    if !dm_ok {
        text.push_str("（DMは送れませんでした）");
    }
    if let Some(label) = &escalation {
        text.push_str(&format!(" / エスカレーション: {}を適用しました", label));
    }
    super::followup_modal(ctx, interaction, &text, false).await
}

/// エスカレーションの適用（Python 版 _apply_escalation）。
/// 適用できたら表示名を返す。
async fn apply_escalation(
    ctx: &serenity::Context,
    guild_id: GuildId,
    target_id: i64,
    settings: &WarningsSettings,
    total: i64,
) -> Option<String> {
    let action = warnings::escalation_action_for(total, settings)?;
    let user_id = UserId::new(target_id as u64);
    let applied = if action == "kick" {
        guild_id.kick(ctx, user_id).await.is_ok()
    } else {
        let until = Timestamp::from_unix_timestamp(
            now_epoch_seconds() as i64 + settings.escalation_timeout_minutes * 60,
        )
        .ok()?;
        match guild_id.member(ctx, user_id).await {
            Ok(mut member) => member
                .edit(
                    ctx,
                    EditMember::new().disable_communication_until_datetime(until),
                )
                .await
                .is_ok(),
            Err(_) => false,
        }
    };
    if applied {
        Some(warnings::escalation_label(settings))
    } else {
        tracing::warn!(
            "エスカレーションを適用できませんでした: guild={}",
            guild_id.get()
        );
        None
    }
}

/// 警告のコンポーネント操作の振り分け（assist:warn:*）。
pub async fn handle_component(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) -> Result<(), Error> {
    if interaction.data.custom_id == MEMBER_SELECT_ID {
        return handle_member_select(ctx, data, interaction).await;
    }
    Ok(())
}
