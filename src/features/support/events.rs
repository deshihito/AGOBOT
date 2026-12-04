//! イベント（events）の Discord 配線。
//! 元: core/support/server_assist/features/events.py
//!
//! 呼び出し形態は Python 版に合わせる:
//! - パネル（`panel_embed` / `panel_components`）の「イベントを作成」
//!   ボタン → 作成モーダル → 設定済みチャンネルへイベントを投稿。
//! - イベントメッセージのボタンで参加/不参加/未定・終了・表示更新。
//!   いずれも永続 View の custom_id（assist:event:*）で振り分ける。
//! - エントリは KVStore namespace `server_assist_events` に
//!   メッセージ ID をキーとして保存する。
//! - 公式イベント連携（sync_scheduled）がオンで日時が読める場合は
//!   Discord のスケジュールイベントも作成し、終了時に削除する。

use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ChannelId, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed,
    CreateEmbedFooter, CreateInputText, CreateInteractionResponse, CreateMessage, CreateModal,
    CreateScheduledEvent, EditMessage, EditScheduledEvent, GuildId, InputTextStyle,
    ModalInteraction, ScheduledEventId, ScheduledEventStatus, ScheduledEventType, Timestamp,
};

use super::{defer_component, followup_component, gen_id, modal_value};
use crate::features::{Data, Error};
use crate::logic::support::server_assist::events::{
    self, EventsSettings, CREATE_COOLDOWN, REFRESH_COOLDOWN, RSVP_COOLDOWN,
    SCHEDULED_DEFAULT_DURATION_SECONDS,
};
use crate::logic::support::server_assist::{truncate_chars, Json};

pub const CREATE_CUSTOM_ID: &str = "assist:event:create";
pub const CREATE_MODAL_ID: &str = "assist:event:create_modal";

const COLOR: u32 = 0xFFFFFF;

fn settings(data: &Data, guild_id: i64) -> EventsSettings {
    data.guild_settings.ensure_loaded(data.monotonic_now());
    events::settings(&data.guild_settings.get_section(guild_id, events::KEY))
}

/// パネル Embed（Python 版 build_panel_embed）。
pub fn panel_embed() -> CreateEmbed {
    let (title, description) = events::panel_embed();
    CreateEmbed::new()
        .title(title)
        .description(description)
        .color(COLOR)
}

/// パネルのコンポーネント（「イベントを作成」ボタン）。
pub fn panel_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![CreateButton::new(
        CREATE_CUSTOM_ID,
    )
    .label("イベントを作成")
    .style(ButtonStyle::Primary)])]
}

/// イベント Embed（Python 版 build_embed）。
pub fn entry_embed(entry: &Json) -> CreateEmbed {
    let data = events::event_embed(entry);
    let mut embed = CreateEmbed::new()
        .title(data.title)
        .description(data.description)
        .color(COLOR)
        .footer(CreateEmbedFooter::new(data.footer));
    for (name, value, inline) in data.fields {
        embed = embed.field(name, value, inline);
    }
    embed
}

/// 出欠ボタンのコンポーネント（Python 版 EventRsvpView）。
pub fn rsvp_components(disabled: bool) -> Vec<CreateActionRow> {
    let button = |action: &str, label: &str, style: ButtonStyle| {
        CreateButton::new(format!("assist:event:{action}"))
            .label(label)
            .style(style)
            .disabled(disabled)
    };
    vec![
        CreateActionRow::Buttons(vec![
            button("yes", "参加", ButtonStyle::Success),
            button("no", "不参加", ButtonStyle::Danger),
            button("maybe", "未定", ButtonStyle::Secondary),
        ]),
        CreateActionRow::Buttons(vec![
            button("close", "終了", ButtonStyle::Secondary),
            button("refresh", "表示を更新", ButtonStyle::Secondary),
        ]),
    ]
}

fn entry_closed(entry: &Json) -> bool {
    entry.get("status").and_then(|v| v.as_str()) == Some("closed")
}

/// スケジュールイベントの作成（Python 版 _sync_create）。失敗時は None。
async fn sync_create(http: &serenity::Context, guild_id: GuildId, entry: &Json) -> Option<i64> {
    let when_text = entry.get("when_text").and_then(|v| v.as_str())?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let start = events::parse_start_time(when_text, now)?;
    let title = entry
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("イベント");
    let description = entry
        .get("description")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let location = entry
        .get("location")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("オンライン");
    let start_ts = Timestamp::from_unix_timestamp(start).ok()?;
    let end_ts = Timestamp::from_unix_timestamp(start + SCHEDULED_DEFAULT_DURATION_SECONDS).ok()?;
    let mut builder = CreateScheduledEvent::new(
        ScheduledEventType::External,
        truncate_chars(title, 100),
        start_ts,
    )
    .end_time(end_ts)
    .location(truncate_chars(location, 100));
    if !description.is_empty() {
        builder = builder.description(truncate_chars(description, 1000));
    }
    match http
        .http
        .create_scheduled_event(guild_id, &builder, None)
        .await
    {
        Ok(event) => Some(event.id.get() as i64),
        Err(error) => {
            tracing::debug!("Scheduled Event を作成できませんでした: guild={guild_id}: {error}");
            None
        }
    }
}

/// スケジュールイベントの削除（Python 版 _sync_delete）。
async fn sync_delete(http: &serenity::Context, guild_id: GuildId, entry: &Json) {
    let Some(scheduled_id) = entry.get("scheduled_event_id").and_then(|v| v.as_int()) else {
        return;
    };
    let event_id = ScheduledEventId::new(scheduled_id as u64);
    if http
        .http
        .delete_scheduled_event(guild_id, event_id)
        .await
        .is_err()
    {
        // 開始済み等で消せなければキャンセルを試みる。
        let _ = http
            .http
            .edit_scheduled_event(
                guild_id,
                event_id,
                &EditScheduledEvent::new().status(ScheduledEventStatus::Canceled),
                None,
            )
            .await;
    }
}

/// 「イベントを作成」ボタン: 設定を確認して作成モーダルを開く
/// （Python 版 handle_create）。
pub async fn handle_create_component(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) -> Result<(), Error> {
    let Some(guild_id) = interaction.guild_id else {
        return super::respond_ephemeral(ctx, interaction, "サーバー内で実行してください。").await;
    };
    let current = settings(data, guild_id.get() as i64);
    if !current.enabled || current.channel_id.is_none() {
        return super::respond_ephemeral(ctx, interaction, "イベント機能は現在オフです。").await;
    }
    let text = |id: &str, label: &str, style: InputTextStyle, max: u16, required: bool| {
        let mut input = CreateInputText::new(style, label, id)
            .max_length(max)
            .required(required);
        if id == "when" {
            input = input.placeholder("例: 10月30日 20:00〜");
        }
        if id == "location" {
            input = input.placeholder("例: ボイスチャンネル「雑談」");
        }
        CreateActionRow::InputText(input)
    };
    let modal = CreateModal::new(CREATE_MODAL_ID, "イベントを作成").components(vec![
        text("title", "タイトル", InputTextStyle::Short, 100, true),
        text("description", "説明", InputTextStyle::Paragraph, 1000, true),
        text("when", "日時", InputTextStyle::Short, 100, true),
        text("location", "場所", InputTextStyle::Short, 100, false),
    ]);
    interaction
        .create_response(ctx, CreateInteractionResponse::Modal(modal))
        .await?;
    Ok(())
}

/// 作成モーダルの送信（Python 版 EventCreateModal.on_submit）。
pub async fn handle_create_submit(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ModalInteraction,
) -> Result<(), Error> {
    let Some(guild_id) = interaction.guild_id else {
        return super::respond_ephemeral_modal(ctx, interaction, "サーバー内で実行してください。")
            .await;
    };
    let guild_i64 = guild_id.get() as i64;
    let current = settings(data, guild_i64);
    if !current.enabled || current.channel_id.is_none() {
        return super::respond_ephemeral_modal(ctx, interaction, "イベント機能は現在オフです。")
            .await;
    }
    let channel_id = ChannelId::new(current.channel_id.unwrap() as u64);
    // 作成クールダウン（Python 版 CREATE_COOLDOWN）。
    let acquired = {
        let mut cooldowns = data.assist.event_create_cooldowns.lock().unwrap();
        cooldowns.try_acquire(
            (guild_i64, interaction.user.id.get() as i64),
            data.monotonic_now(),
            CREATE_COOLDOWN,
        )
    };
    if !acquired {
        return super::respond_ephemeral_modal(
            ctx,
            interaction,
            "連続でイベントを作成できません。少し待ってください。",
        )
        .await;
    }
    super::defer_modal(ctx, interaction, false).await?;

    let author_name = super::display_name(&interaction.user, interaction.member.as_ref());
    let mut entry = Json::Obj(vec![
        ("id".into(), Json::Str(gen_id(12))),
        ("guild_id".into(), Json::Int(guild_i64)),
        ("channel_id".into(), Json::Int(channel_id.get() as i64)),
        (
            "author_id".into(),
            Json::Int(interaction.user.id.get() as i64),
        ),
        ("author_name".into(), Json::Str(author_name)),
        (
            "title".into(),
            Json::Str(truncate_chars(&modal_value(interaction, "title"), 100)),
        ),
        (
            "description".into(),
            Json::Str(truncate_chars(
                &modal_value(interaction, "description"),
                1000,
            )),
        ),
        (
            "when_text".into(),
            Json::Str(truncate_chars(&modal_value(interaction, "when"), 100)),
        ),
        (
            "location".into(),
            Json::Str(truncate_chars(&modal_value(interaction, "location"), 100)),
        ),
        ("yes".into(), Json::Arr(Vec::new())),
        ("no".into(), Json::Arr(Vec::new())),
        ("maybe".into(), Json::Arr(Vec::new())),
        ("status".into(), Json::Str("open".into())),
    ]);
    // タイトルの既定値（Python 版は空なら「イベント」）。
    if entry.get("title").and_then(|v| v.as_str()) == Some("") {
        super::set_field(&mut entry, "title", Json::Str("イベント".into()));
    }

    let message = match channel_id
        .send_message(
            ctx,
            CreateMessage::new()
                .embed(entry_embed(&entry))
                .components(rsvp_components(false)),
        )
        .await
    {
        Ok(message) => message,
        Err(error) => {
            tracing::error!("イベントを投稿できませんでした: guild={guild_i64}: {error}");
            return super::followup_modal(
                ctx,
                interaction,
                "イベントを投稿できませんでした。",
                true,
            )
            .await;
        }
    };
    let key = message.id.get().to_string();
    data.assist
        .events_entries
        .put(&key, super::from_assist(&entry));

    // 公式イベント連携。
    if current.sync_scheduled {
        if let Some(scheduled_id) = sync_create(ctx, guild_id, &entry).await {
            super::set_field(&mut entry, "scheduled_event_id", Json::Int(scheduled_id));
            data.assist
                .events_entries
                .put(&key, super::from_assist(&entry));
            let mut edited = message.clone();
            let _ = edited
                .edit(
                    ctx,
                    EditMessage::new()
                        .embed(entry_embed(&entry))
                        .components(rsvp_components(false)),
                )
                .await;
        }
    }
    super::followup_modal(ctx, interaction, "イベントを作成しました。", false).await
}

/// 出欠ボタン（Python 版 _handle_rsvp）。
async fn handle_rsvp(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    choice: &str,
) -> Result<(), Error> {
    let message_id = interaction.message.id.get();
    let user_id = interaction.user.id.get() as i64;
    let acquired = {
        let mut cooldowns = data.assist.event_rsvp_cooldowns.lock().unwrap();
        cooldowns.try_acquire(
            (message_id as i64, user_id),
            data.monotonic_now(),
            RSVP_COOLDOWN,
        )
    };
    if !acquired {
        return super::respond_ephemeral(ctx, interaction, "少し待ってから回答してください。")
            .await;
    }
    defer_component(ctx, interaction, false).await?;
    let lock = data.assist.lock_for(&format!("event:{message_id}"));
    let _guard = lock.lock().await;
    let key = message_id.to_string();
    let Some(raw) = data.assist.events_entries.get(&key) else {
        return followup_component(ctx, interaction, "このイベントは見つかりません。", true).await;
    };
    let mut entry = super::to_assist(&raw);
    if entry_closed(&entry) {
        return followup_component(ctx, interaction, "このイベントは終了しています。", true).await;
    }
    if !events::CHOICES.contains(&choice) {
        return followup_component(ctx, interaction, "不明な回答です。", true).await;
    }
    let already = events::users(&entry, choice).contains(&user_id);
    for field in events::CHOICES {
        let kept: Vec<Json> = events::users(&entry, field)
            .into_iter()
            .filter(|id| *id != user_id)
            .map(Json::Int)
            .collect();
        super::set_field(&mut entry, field, Json::Arr(kept));
    }
    if !already {
        let mut chosen = events::users(&entry, choice);
        chosen.push(user_id);
        super::set_field(
            &mut entry,
            choice,
            Json::Arr(chosen.into_iter().map(Json::Int).collect()),
        );
    }
    data.assist
        .events_entries
        .put(&key, super::from_assist(&entry));
    let mut message = interaction.message.clone();
    if message
        .edit(
            ctx,
            EditMessage::new()
                .embed(entry_embed(&entry))
                .components(rsvp_components(false)),
        )
        .await
        .is_err()
    {
        return followup_component(
            ctx,
            interaction,
            "回答は保存しましたが、表示を更新できませんでした。「表示を更新」を押してください。",
            true,
        )
        .await;
    }
    Ok(())
}

/// 終了ボタン（Python 版 handle_close）。
async fn handle_close(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) -> Result<(), Error> {
    defer_component(ctx, interaction, false).await?;
    let message_id = interaction.message.id.get();
    let lock = data.assist.lock_for(&format!("event:{message_id}"));
    let _guard = lock.lock().await;
    let key = message_id.to_string();
    let Some(raw) = data.assist.events_entries.get(&key) else {
        return followup_component(ctx, interaction, "このイベントは見つかりません。", true).await;
    };
    let mut entry = super::to_assist(&raw);
    let author_id = entry.get("author_id").and_then(|v| v.as_int());
    if author_id != Some(interaction.user.id.get() as i64)
        && !super::can_manage_member(interaction.member.as_ref())
    {
        return followup_component(
            ctx,
            interaction,
            "終了できるのは作成者か「サーバーの管理」権限を持つ人だけです。",
            true,
        )
        .await;
    }
    let changed = !entry_closed(&entry);
    if changed {
        super::set_field(&mut entry, "status", Json::Str("closed".into()));
        super::set_field(
            &mut entry,
            "closed_by",
            Json::Int(interaction.user.id.get() as i64),
        );
        data.assist
            .events_entries
            .put(&key, super::from_assist(&entry));
    }
    let mut message = interaction.message.clone();
    let edited = message
        .edit(
            ctx,
            EditMessage::new()
                .embed(entry_embed(&entry))
                .components(rsvp_components(true)),
        )
        .await
        .is_ok();
    if changed {
        if let Some(guild_id) = interaction.guild_id {
            sync_delete(ctx, guild_id, &entry).await;
        }
    }
    if !edited {
        return followup_component(
            ctx,
            interaction,
            "終了は保存しましたが、表示を更新できませんでした。もう一度押してください。",
            true,
        )
        .await;
    }
    Ok(())
}

/// 表示更新ボタン（Python 版 handle_refresh）。
async fn handle_refresh(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) -> Result<(), Error> {
    let message_id = interaction.message.id.get();
    let acquired = {
        let mut cooldowns = data.assist.event_rsvp_cooldowns.lock().unwrap();
        cooldowns.try_acquire(
            (message_id as i64, 0),
            data.monotonic_now(),
            REFRESH_COOLDOWN,
        )
    };
    if !acquired {
        return super::respond_ephemeral(ctx, interaction, "少し待ってから更新してください。")
            .await;
    }
    defer_component(ctx, interaction, false).await?;
    let lock = data.assist.lock_for(&format!("event:{message_id}"));
    let _guard = lock.lock().await;
    let key = message_id.to_string();
    let Some(raw) = data.assist.events_entries.get(&key) else {
        return followup_component(ctx, interaction, "このイベントは見つかりません。", true).await;
    };
    let entry = super::to_assist(&raw);
    let closed = entry_closed(&entry);
    let mut message = interaction.message.clone();
    if message
        .edit(
            ctx,
            EditMessage::new()
                .embed(entry_embed(&entry))
                .components(rsvp_components(closed)),
        )
        .await
        .is_err()
    {
        return followup_component(ctx, interaction, "表示を更新できませんでした。", true).await;
    }
    Ok(())
}

/// イベントのコンポーネント操作の振り分け（assist:event:*）。
pub async fn handle_component(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) -> Result<(), Error> {
    match interaction.data.custom_id.as_str() {
        CREATE_CUSTOM_ID => handle_create_component(ctx, data, interaction).await,
        "assist:event:yes" => handle_rsvp(ctx, data, interaction, "yes").await,
        "assist:event:no" => handle_rsvp(ctx, data, interaction, "no").await,
        "assist:event:maybe" => handle_rsvp(ctx, data, interaction, "maybe").await,
        "assist:event:close" => handle_close(ctx, data, interaction).await,
        "assist:event:refresh" => handle_refresh(ctx, data, interaction).await,
        _ => Ok(()),
    }
}
