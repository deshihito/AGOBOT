//! 活動ログ / モデレーションログ / VCログの設定画面と実ログ送信。
//! 元: src/core/support/logs.py（ActivityLogSettingsView /
//!     VCLogSettingsView / LogSupportMixin のリスナー群）。
//!
//! /support パネルの dispatch 値 vc_log / message_log /
//! moderation_log から設定画面を開く（ephemeral、300秒）。
//! 実ログのリスナーは main.rs の各イベントから委譲される:
//! - VC 入退室: VoiceStateUpdate
//! - メッセージ編集: MessageUpdate
//! - タイムアウト: GuildMemberUpdate
//! - キック: GuildMemberRemoval（BAN の監査エントリがあれば除外）
//! - BAN: GuildBanAddition
//!
//! パネルは Components V2 ではなく Embed＋ボタン/セレクト
//! （AGOBOT の既定方針）。設定の保存先は guild_settings の
//! vc_log / message_log / moderation_log セクション。

use std::time::Duration;

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ChannelId, ChannelType, ComponentInteraction, CreateActionRow, CreateButton,
    CreateEmbed, CreateEmbedAuthor, CreateInteractionResponse, CreateInteractionResponseMessage,
    CreateMessage, CreateSelectMenu, CreateSelectMenuKind, GuildId, Member, Message, User,
    VoiceState,
};

use crate::features::{Data, Error};
use crate::logic::support::common::{
    get_activity_log_settings, get_vc_log_settings, mention_with_id, vc_log_embed_parts,
    ActivityLogSettings, UserLike, MESSAGE_LOG_SECTION, MODERATION_LOG_SECTION, VC_LOG_SECTION,
};
use crate::logic::support::logs as logic;
use crate::logic::support::messages::MANAGE_GUILD_REQUIRED;

const PANEL_TIMEOUT: Duration = Duration::from_secs(300);
const CHANNEL_ID: &str = "support:logs:channel";
const ON_ID: &str = "support:logs:on";
const OFF_ID: &str = "support:logs:off";
const TOGGLE_PREFIX: &str = "support:logs:toggle:";

/// セクションごとのタイトルと説明（entry.py の分岐どおり）。
fn section_meta(section: &str) -> (&'static str, &'static str) {
    match section {
        VC_LOG_SECTION => (
            "VC入退室履歴の設定",
            "VC入室・退出・VC間の移動を記録します。",
        ),
        MESSAGE_LOG_SECTION => (
            "メッセージ編集履歴の設定",
            "オンにすると、ユーザーのメッセージ編集前後をEmbedで記録します。",
        ),
        _ => (
            "モデレート履歴の設定",
            "オンにすると、TO・KICK・BANの実行者、対象者、詳細をEmbedで記録します。",
        ),
    }
}

// ---------------------------------------------------------------------
// 設定の読み書き
// ---------------------------------------------------------------------

fn load_settings(data: &Data, guild_id: i64, section: &str) -> ActivityLogSettings {
    let raw = data.guild_settings.get_raw_section(guild_id, section);
    if section == VC_LOG_SECTION {
        let vc = get_vc_log_settings(Some(&raw));
        ActivityLogSettings {
            enabled: vc.enabled,
            channel_id: vc.channel_id,
            timeout_enabled: None,
            kick_enabled: None,
            ban_enabled: None,
        }
    } else {
        get_activity_log_settings(Some(&raw), section)
    }
}

fn save_values(
    data: &Data,
    guild_id: i64,
    section: &str,
    values: &[(String, Option<crate::logic::support::common::Json>)],
) {
    data.guild_settings
        .update_raw_section(guild_id, section, values, data.monotonic_now());
}

// ---------------------------------------------------------------------
// 設定画面
// ---------------------------------------------------------------------

fn settings_embed(
    section: &str,
    settings: &ActivityLogSettings,
    notice: Option<&str>,
) -> CreateEmbed {
    let (title, description) = section_meta(section);
    let data = logic::log_settings_embed(section, title, description, settings, notice);
    CreateEmbed::new()
        .title(data.title)
        .description(data.description)
        .color(data.color)
}

fn settings_components(section: &str, settings: &ActivityLogSettings) -> Vec<CreateActionRow> {
    let select = CreateSelectMenu::new(
        CHANNEL_ID,
        CreateSelectMenuKind::Channel {
            channel_types: Some(vec![ChannelType::Text, ChannelType::News]),
            default_channels: settings
                .channel_id
                .map(|id| vec![ChannelId::new(id as u64)]),
        },
    )
    .placeholder("履歴を送るテキストチャンネルを選択")
    .min_values(1)
    .max_values(1);
    let mut rows = vec![
        CreateActionRow::SelectMenu(select),
        CreateActionRow::Buttons(vec![
            CreateButton::new(ON_ID)
                .label("履歴をオンにする")
                .style(ButtonStyle::Success),
            CreateButton::new(OFF_ID)
                .label("履歴をオフにする")
                .style(ButtonStyle::Secondary),
        ]),
    ];
    if section == MODERATION_LOG_SECTION {
        let toggles: [(&str, &str, Option<bool>); 3] = [
            ("timeout", "TO", settings.timeout_enabled),
            ("kick", "KICK", settings.kick_enabled),
            ("ban", "BAN", settings.ban_enabled),
        ];
        rows.push(CreateActionRow::Buttons(
            toggles
                .iter()
                .map(|(action, label, enabled)| {
                    CreateButton::new(format!("{TOGGLE_PREFIX}{action}"))
                        .label(logic::moderation_toggle_label(
                            label,
                            enabled == &Some(true),
                        ))
                        .style(ButtonStyle::Secondary)
                })
                .collect(),
        ));
    }
    rows
}

/// 設定画面を開く（/support パネル dispatch から）。
pub async fn open_settings(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    section: &str,
) -> Result<(), Error> {
    let Some(guild_id) = interaction.guild_id else {
        return super::respond_ephemeral(ctx, interaction, "この設定はサーバー内で利用できます。")
            .await;
    };
    let guild_key = guild_id.get() as i64;
    let owner = interaction.user.id;
    let mut settings = load_settings(data, guild_key, section);
    interaction
        .create_response(
            ctx,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .embed(settings_embed(section, &settings, None))
                    .components(settings_components(section, &settings))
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
        let custom_id = action.data.custom_id.clone();
        if custom_id == CHANNEL_ID {
            let selected = match &action.data.kind {
                serenity::ComponentInteractionDataKind::ChannelSelect { values } => {
                    values.first().copied()
                }
                _ => None,
            };
            if let Some(channel_id) = selected {
                save_values(
                    data,
                    guild_key,
                    section,
                    &[(
                        "channel_id".to_string(),
                        Some(crate::logic::support::common::Json::Int(
                            channel_id.get() as i64
                        )),
                    )],
                );
                settings = load_settings(data, guild_key, section);
                let _ = action
                    .create_response(
                        ctx,
                        CreateInteractionResponse::UpdateMessage(
                            CreateInteractionResponseMessage::new()
                                .embed(settings_embed(
                                    section,
                                    &settings,
                                    Some("送信先を設定しました。"),
                                ))
                                .components(settings_components(section, &settings)),
                        ),
                    )
                    .await;
            }
        } else if custom_id == ON_ID || custom_id == OFF_ID {
            let enabled = custom_id == ON_ID;
            if let Some(guard_message) = logic::enable_guard(&settings, enabled) {
                let _ = super::respond_ephemeral(ctx, &action, guard_message).await;
                continue;
            }
            save_values(
                data,
                guild_key,
                section,
                &[(
                    "enabled".to_string(),
                    Some(crate::logic::support::common::Json::Bool(enabled)),
                )],
            );
            settings = load_settings(data, guild_key, section);
            let _ = action
                .create_response(
                    ctx,
                    CreateInteractionResponse::UpdateMessage(
                        CreateInteractionResponseMessage::new()
                            .embed(settings_embed(
                                section,
                                &settings,
                                Some(&logic::set_enabled_notice(enabled)),
                            ))
                            .components(settings_components(section, &settings)),
                    ),
                )
                .await;
        } else if let Some(action_name) = custom_id.strip_prefix(TOGGLE_PREFIX) {
            let current = match action_name {
                "timeout" => settings.timeout_enabled,
                "kick" => settings.kick_enabled,
                "ban" => settings.ban_enabled,
                _ => None,
            };
            let (next, notice) = logic::toggle_action_result(action_name, current == Some(true));
            save_values(
                data,
                guild_key,
                section,
                &[(
                    format!("{action_name}_enabled"),
                    Some(crate::logic::support::common::Json::Bool(next)),
                )],
            );
            settings = load_settings(data, guild_key, section);
            let _ = action
                .create_response(
                    ctx,
                    CreateInteractionResponse::UpdateMessage(
                        CreateInteractionResponseMessage::new()
                            .embed(settings_embed(section, &settings, Some(&notice)))
                            .components(settings_components(section, &settings)),
                    ),
                )
                .await;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------
// 実ログの送信
// ---------------------------------------------------------------------

/// 送信先チャンネルを解決する（同一ギルドのチャンネルだけ許可）。
async fn activity_target(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: i64,
    section: &str,
) -> Option<ChannelId> {
    let settings = load_settings(data, guild_id, section);
    if !settings.enabled {
        return None;
    }
    let channel_id = settings.channel_id?;
    let channel = ChannelId::new(channel_id as u64)
        .to_channel(ctx)
        .await
        .ok()?;
    let channel_guild = match &channel {
        serenity::Channel::Guild(guild_channel) => Some(guild_channel.guild_id.get() as i64),
        _ => None,
    };
    if channel_guild != Some(guild_id) {
        return None;
    }
    Some(ChannelId::new(channel_id as u64))
}

async fn send_activity(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: i64,
    section: &str,
    embed: CreateEmbed,
) {
    if let Some(target) = activity_target(ctx, data, guild_id, section).await {
        let _ = target
            .send_message(ctx, CreateMessage::new().embed(embed))
            .await;
    }
}

fn user_like(user: &User) -> UserLike {
    UserLike {
        mention: Some(format!("<@{}>", user.id.get())),
        name: Some(user.name.clone()),
        repr: user.name.clone(),
        id: Some(user.id.get() as i64),
    }
}

/// VC 入退室ログ（on_voice_state_update）。
pub async fn handle_voice_state_update(
    ctx: &serenity::Context,
    data: &Data,
    old: Option<&VoiceState>,
    new: &VoiceState,
) {
    let Some(member) = &new.member else {
        return;
    };
    if member.user.bot {
        return;
    }
    let Some(guild_id) = new.guild_id else {
        return;
    };
    let old_channel = old.and_then(|state| state.channel_id);
    let new_channel = new.channel_id;
    if old_channel == new_channel {
        return;
    }
    let guild_key = guild_id.get() as i64;
    let settings = load_settings(data, guild_key, VC_LOG_SECTION);
    if !settings.enabled || settings.channel_id.is_none() {
        return;
    }
    let Some(target) = activity_target(ctx, data, guild_key, VC_LOG_SECTION).await else {
        return;
    };
    let send_one = |channel_id: ChannelId, joined: bool| {
        let ctx = ctx.clone();
        let member = member.clone();
        async move {
            let Ok(channel) = channel_id.to_channel(&ctx).await else {
                return;
            };
            let channel_name = match &channel {
                serenity::Channel::Guild(guild_channel) => guild_channel.name.clone(),
                _ => String::new(),
            };
            let parts = vc_log_embed_parts(
                &format!("<@{}>", member.user.id.get()),
                member.display_name(),
                member.user.avatar_url().as_deref(),
                &channel_name,
                joined,
            );
            let mut embed = CreateEmbed::new()
                .title(parts.title)
                .description(parts.description)
                .color(parts.color)
                .timestamp(serenity::Timestamp::now());
            let mut author = CreateEmbedAuthor::new(parts.author_name);
            if let Some(icon) = parts.author_icon_url {
                author = author.icon_url(icon);
            }
            embed = embed.author(author);
            let _ = target
                .send_message(&ctx, CreateMessage::new().embed(embed))
                .await;
        }
    };
    if let Some(old_id) = old_channel {
        send_one(old_id, false).await;
    }
    if let Some(new_id) = new_channel {
        send_one(new_id, true).await;
    }
}

/// メッセージ編集ログ（on_message_edit）。
/// 編集前は serenity の FullEvent::MessageUpdate が渡す
/// old_if_available（キャッシュの旧メッセージ）を使う。キャッシュに
/// 無い場合は Python 版でも取得できないケースに相当し、記録しない。
pub async fn handle_message_update(
    ctx: &serenity::Context,
    data: &Data,
    old: Option<&Message>,
    new: Option<&Message>,
    event: &serenity::MessageUpdateEvent,
) {
    let Some(guild_id) = event.guild_id else {
        return;
    };
    let Some(before) = old else {
        return;
    };
    if before.author.bot {
        return;
    }
    let after_content = match new {
        Some(message) => message.content.clone(),
        None => match &event.content {
            Some(content) => content.clone(),
            None => return,
        },
    };
    if before.content == after_content {
        return;
    }
    let jump_url = format!(
        "https://discord.com/channels/{}/{}/{}",
        guild_id.get(),
        event.channel_id.get(),
        event.id.get()
    );
    let fields = logic::message_edit_fields(
        &format!("<@{}>", before.author.id.get()),
        before.author.id.get(),
        &format!("<#{}>", event.channel_id.get()),
        event.channel_id.get(),
        Some(&before.content),
        Some(&after_content),
        &jump_url,
    );
    let mut author = CreateEmbedAuthor::new(before.author.name.clone());
    if let Some(url) = before.author.avatar_url() {
        author = author.icon_url(url);
    }
    let mut embed = CreateEmbed::new()
        .title("メッセージ編集")
        .color(0xF1C40F)
        .timestamp(serenity::Timestamp::now())
        .author(author);
    for (name, value) in fields {
        embed = embed.field(name, value, false);
    }
    send_activity(ctx, data, guild_id.get() as i64, MESSAGE_LOG_SECTION, embed).await;
}

/// 監査ログから直近の対象エントリを探す（_recent_audit_entry）。
struct AuditHit {
    executor: Option<User>,
    reason: Option<String>,
}

async fn recent_audit_entry(
    ctx: &serenity::Context,
    guild_id: GuildId,
    action: serenity::model::guild::audit_log::Action,
    target_id: u64,
) -> Option<AuditHit> {
    let logs = guild_id
        .audit_logs(ctx, Some(action), None, None, Some(10))
        .await
        .ok()?;
    for entry in &logs.entries {
        if entry.target_id.map(|id| id.get()) != Some(target_id) {
            continue;
        }
        let created_ms = (entry.id.get() >> 22) + 1_420_070_400_000;
        let age_seconds =
            (serenity::Timestamp::now().unix_timestamp() as f64) - (created_ms as f64 / 1000.0);
        if !logic::is_recent_audit_entry(age_seconds) {
            continue;
        }
        let executor = logs
            .users
            .values()
            .find(|user| user.id == entry.user_id)
            .cloned();
        return Some(AuditHit {
            executor,
            reason: entry.reason.clone(),
        });
    }
    None
}

fn moderation_embed(
    title: &str,
    target: &User,
    hit: Option<&AuditHit>,
    detail: &str,
) -> CreateEmbed {
    let executor_like = hit.and_then(|h| h.executor.as_ref()).map(user_like);
    let fields = logic::moderation_fields(
        &mention_with_id(executor_like.as_ref()),
        &mention_with_id(Some(&user_like(target))),
        detail,
        hit.and_then(|h| h.reason.as_deref()),
    );
    let mut embed = CreateEmbed::new()
        .title(title)
        .color(0xE74C3C)
        .timestamp(serenity::Timestamp::now());
    for (index, (name, value)) in fields.iter().enumerate() {
        embed = embed.field(name.clone(), value.clone(), index < 2);
    }
    if let Some(executor) = hit.and_then(|h| h.executor.as_ref()) {
        let mut author = CreateEmbedAuthor::new(executor.name.clone());
        if let Some(url) = executor.avatar_url() {
            author = author.icon_url(url);
        }
        embed = embed.author(author);
    }
    embed
}

fn moderation_enabled(data: &Data, guild_id: i64, action: &str) -> bool {
    let settings = load_settings(data, guild_id, MODERATION_LOG_SECTION);
    logic::moderation_action_enabled(&settings, action)
}

/// タイムアウトの記録（on_member_update）。
pub async fn handle_member_update(
    ctx: &serenity::Context,
    data: &Data,
    old: Option<&Member>,
    new: Option<&Member>,
) {
    let Some(new) = new else {
        return;
    };
    let old_until = old.and_then(|member| member.communication_disabled_until);
    let new_until = new.communication_disabled_until;
    if old_until == new_until {
        return;
    }
    let guild_key = new.guild_id.get() as i64;
    if !moderation_enabled(data, guild_key, "timeout") {
        return;
    }
    let hit = recent_audit_entry(
        ctx,
        new.guild_id,
        serenity::model::guild::audit_log::Action::Member(
            serenity::model::guild::audit_log::MemberAction::Update,
        ),
        new.user.id.get(),
    )
    .await;
    let (title, detail) = logic::timeout_log_title_detail(new_until.map(|t| t.unix_timestamp()));
    let embed = moderation_embed(&title, &new.user, hit.as_ref(), &detail);
    send_activity(ctx, data, guild_key, MODERATION_LOG_SECTION, embed).await;
}

/// キックの記録（on_member_remove）。BAN の監査エントリがあれば
/// キックとしては記録しない（Python 版どおり）。
pub async fn handle_member_removal(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: GuildId,
    user: &User,
) {
    if user.bot {
        return;
    }
    let guild_key = guild_id.get() as i64;
    if !moderation_enabled(data, guild_key, "kick") {
        return;
    }
    let ban_hit = recent_audit_entry(
        ctx,
        guild_id,
        serenity::model::guild::audit_log::Action::Member(
            serenity::model::guild::audit_log::MemberAction::BanAdd,
        ),
        user.id.get(),
    )
    .await;
    if ban_hit.is_some() {
        return;
    }
    let hit = recent_audit_entry(
        ctx,
        guild_id,
        serenity::model::guild::audit_log::Action::Member(
            serenity::model::guild::audit_log::MemberAction::Kick,
        ),
        user.id.get(),
    )
    .await;
    if let Some(hit) = hit {
        let embed = moderation_embed("KICK", user, Some(&hit), "サーバーからキック");
        send_activity(ctx, data, guild_key, MODERATION_LOG_SECTION, embed).await;
    }
}

/// BAN の記録（on_member_ban）。
pub async fn handle_ban_addition(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: GuildId,
    user: &User,
) {
    let guild_key = guild_id.get() as i64;
    if !moderation_enabled(data, guild_key, "ban") {
        return;
    }
    let hit = recent_audit_entry(
        ctx,
        guild_id,
        serenity::model::guild::audit_log::Action::Member(
            serenity::model::guild::audit_log::MemberAction::BanAdd,
        ),
        user.id.get(),
    )
    .await;
    let embed = moderation_embed("BAN", user, hit.as_ref(), "サーバーからBAN");
    send_activity(ctx, data, guild_key, MODERATION_LOG_SECTION, embed).await;
}
