//! 応募フォーム（applications）の Discord 配線。
//! 元: core/support/server_assist/features/applications.py
//!
//! 呼び出し形態は Python 版に合わせる:
//! - パネルの「応募する」ボタン → 応募モーダル → レビュー先へ投稿。
//! - レビュー先の応募メッセージのボタンで承認/保留/不承認を判定し、
//!   結果を応募者へ DM する。いずれも永続 View の custom_id
//!   （assist:application:*）で振り分ける。
//! - エントリは KVStore namespace `server_assist_applications` に
//!   レビューメッセージ ID をキーとして保存する。

use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ChannelId, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed,
    CreateEmbedFooter, CreateInputText, CreateInteractionResponse, CreateMessage, CreateModal,
    EditMessage, InputTextStyle, ModalInteraction, UserId,
};

use super::{defer_component, followup_component, gen_id, modal_value};
use crate::features::{Data, Error};
use crate::logic::support::server_assist::applications::{
    self, ApplicationsSettings, APPLY_COOLDOWN,
};
use crate::logic::support::server_assist::{truncate_chars, Json};

pub const CREATE_CUSTOM_ID: &str = "assist:application:create";
pub const CREATE_MODAL_ID: &str = "assist:application:create_modal";

const COLOR: u32 = 0xFFFFFF;

fn settings(data: &Data, guild_id: i64) -> ApplicationsSettings {
    data.guild_settings.ensure_loaded(data.monotonic_now());
    applications::settings(&data.guild_settings.get_section(guild_id, applications::KEY))
}

/// パネル Embed（Python 版 build_panel_embed）。
pub fn panel_embed() -> CreateEmbed {
    let (title, description) = applications::panel_embed();
    CreateEmbed::new()
        .title(title)
        .description(description)
        .color(COLOR)
}

/// パネルのコンポーネント（「応募する」ボタン）。
pub fn panel_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![CreateButton::new(
        CREATE_CUSTOM_ID,
    )
    .label("応募する")
    .style(ButtonStyle::Primary)])]
}

/// 応募 Embed（Python 版 build_application_embed）。
pub fn entry_embed(entry: &Json) -> CreateEmbed {
    let data = applications::application_embed(entry);
    let mut embed = CreateEmbed::new()
        .title("スタッフ応募")
        .description(data.description)
        .color(COLOR)
        .footer(CreateEmbedFooter::new(data.footer));
    for (name, value, inline) in data.fields {
        embed = embed.field(name, value, inline);
    }
    embed
}

/// 審査ボタンのコンポーネント（Python 版 ApplicationReviewView）。
pub fn review_components(disabled: bool) -> Vec<CreateActionRow> {
    let button = |action: &str, label: &str, style: ButtonStyle| {
        CreateButton::new(format!("assist:application:{action}"))
            .label(label)
            .style(style)
            .disabled(disabled)
    };
    vec![CreateActionRow::Buttons(vec![
        button("accept", "承認", ButtonStyle::Success),
        button("hold", "保留", ButtonStyle::Secondary),
        button("deny", "不承認", ButtonStyle::Danger),
    ])]
}

/// 「応募する」ボタン: 設定を確認して応募モーダルを開く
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
    if !current.enabled || current.review_channel_id.is_none() {
        return super::respond_ephemeral(ctx, interaction, "応募フォームは現在オフです。").await;
    }
    let text = |id: &str, label: &str, style: InputTextStyle, max: u16| {
        CreateActionRow::InputText(
            CreateInputText::new(style, label, id)
                .max_length(max)
                .required(true),
        )
    };
    let modal = CreateModal::new(CREATE_MODAL_ID, "スタッフ応募").components(vec![
        text("name", "名前 / 呼び名", InputTextStyle::Short, 100),
        text("reason", "応募理由", InputTextStyle::Paragraph, 1000),
        text(
            "experience",
            "経験・得意なこと",
            InputTextStyle::Paragraph,
            1000,
        ),
    ]);
    interaction
        .create_response(ctx, CreateInteractionResponse::Modal(modal))
        .await?;
    Ok(())
}

/// 応募モーダルの送信（Python 版 ApplicationModal.on_submit）。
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
    if !current.enabled || current.review_channel_id.is_none() {
        return super::respond_ephemeral_modal(ctx, interaction, "応募フォームは現在オフです。")
            .await;
    }
    let review_channel = ChannelId::new(current.review_channel_id.unwrap() as u64);
    super::defer_modal(ctx, interaction, true).await?;

    let user_i64 = interaction.user.id.get() as i64;
    let lock = data
        .assist
        .lock_for(&format!("application:{guild_i64}:{user_i64}"));
    let _guard = lock.lock().await;
    // 連続応募クールダウン＋審査中の重複チェック。
    let acquired = {
        let mut cooldowns = data.assist.application_cooldowns.lock().unwrap();
        cooldowns.try_acquire((guild_i64, user_i64), data.monotonic_now(), APPLY_COOLDOWN)
    };
    if !acquired {
        return super::followup_modal(
            ctx,
            interaction,
            "連続で応募できません。少し待ってください。",
            true,
        )
        .await;
    }
    // 既存の審査中応募を探す（EntryStore は全件走査の口が無いため、
    // 応募者キーの索引は持たず、保存済みキー一覧から探す）。
    if has_pending_application(data, guild_i64, user_i64) {
        return super::followup_modal(
            ctx,
            interaction,
            "すでに審査中の応募があります。結果をお待ちください。",
            true,
        )
        .await;
    }

    let applicant_name = super::display_name(&interaction.user, interaction.member.as_ref());
    let entry = Json::Obj(vec![
        (
            "id".into(),
            Json::Str(format!("{}-{}", interaction.user.id.get(), gen_id(8))),
        ),
        ("guild_id".into(), Json::Int(guild_i64)),
        ("applicant_id".into(), Json::Int(user_i64)),
        ("applicant_name".into(), Json::Str(applicant_name)),
        (
            "name".into(),
            Json::Str(truncate_chars(&modal_value(interaction, "name"), 100)),
        ),
        (
            "reason".into(),
            Json::Str(truncate_chars(&modal_value(interaction, "reason"), 1000)),
        ),
        (
            "experience".into(),
            Json::Str(truncate_chars(
                &modal_value(interaction, "experience"),
                1000,
            )),
        ),
        ("status".into(), Json::Str("pending".into())),
        ("decided_by".into(), Json::Null),
    ]);
    let message = match review_channel
        .send_message(
            ctx,
            CreateMessage::new()
                .embed(entry_embed(&entry))
                .components(review_components(false)),
        )
        .await
    {
        Ok(message) => message,
        Err(error) => {
            tracing::error!("応募を投稿できませんでした: guild={guild_i64}: {error}");
            return super::followup_modal(ctx, interaction, "応募を投稿できませんでした。", true)
                .await;
        }
    };
    data.assist
        .applications_entries
        .put(&message.id.get().to_string(), super::from_assist(&entry));
    // 審査中チェック用の索引（応募者 → レビューメッセージ ID）。
    data.assist.applications_entries.put(
        &format!("pending:{guild_i64}:{user_i64}"),
        crate::logic::support::common::Json::Str(message.id.get().to_string()),
    );
    super::followup_modal(ctx, interaction, "応募を受け付けました。", true).await
}

/// 審査中の応募が既にあるか。EntryStore のキャッシュを直接見る代わりに、
/// 応募者ごとのキー索引（`pending:<guild>:<user>` → メッセージ ID）を
/// エントリ保存に相乗りさせる簡易索引で判定する。
fn has_pending_application(data: &Data, guild_id: i64, user_id: i64) -> bool {
    let index_key = format!("pending:{guild_id}:{user_id}");
    let Some(message_key) = data.assist.applications_entries.get(&index_key) else {
        return false;
    };
    let message_key = match message_key {
        crate::logic::support::common::Json::Str(s) => s,
        _ => return false,
    };
    let Some(entry) = data.assist.applications_entries.get(&message_key) else {
        return false;
    };
    let entry = super::to_assist(&entry);
    entry.get("status").and_then(|v| v.as_str()) == Some("pending")
}

/// 審査ボタン（Python 版 handle_review）。
async fn handle_review(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    action: &str,
) -> Result<(), Error> {
    if !super::can_manage_member(interaction.member.as_ref()) {
        return super::respond_ephemeral(
            ctx,
            interaction,
            "応募の判定には「サーバーの管理」権限が必要です。",
        )
        .await;
    }
    let status = match action {
        "accept" => "accepted",
        "deny" => "denied",
        "hold" => "on_hold",
        _ => {
            return super::respond_ephemeral(ctx, interaction, "不明な操作です。").await;
        }
    };
    defer_component(ctx, interaction, false).await?;
    let message_id = interaction.message.id.get();
    let key = message_id.to_string();
    let lock = data.assist.lock_for(&format!("application:{message_id}"));
    let _guard = lock.lock().await;
    let Some(raw) = data.assist.applications_entries.get(&key) else {
        return followup_component(ctx, interaction, "この応募は見つかりません。", true).await;
    };
    let mut entry = super::to_assist(&raw);
    let already = entry.get("status").and_then(|v| v.as_str()) != Some("pending");
    if !already {
        super::set_field(&mut entry, "status", Json::Str(status.into()));
        super::set_field(
            &mut entry,
            "decided_by",
            Json::Int(interaction.user.id.get() as i64),
        );
        super::set_field(&mut entry, "notified", Json::Bool(false));
        data.assist
            .applications_entries
            .put(&key, super::from_assist(&entry));
    }
    let notified = entry.get("notified").map(|v| v.truthy()).unwrap_or(false);
    let mut message = interaction.message.clone();
    let edited = message
        .edit(
            ctx,
            EditMessage::new()
                .embed(entry_embed(&entry))
                .components(review_components(notified)),
        )
        .await
        .is_ok();
    if !edited {
        followup_component(
            ctx,
            interaction,
            "判定は保存しましたが、表示を更新できませんでした。もう一度押すと再表示します。",
            true,
        )
        .await?;
    }
    // 応募者への結果 DM（Python 版 _notify_applicant）。
    notify_applicant(ctx, data, interaction, &key).await;
    if already && edited {
        return followup_component(
            ctx,
            interaction,
            "この応募はすでに判定済みです。表示を更新しました。",
            true,
        )
        .await;
    }
    Ok(())
}

/// 判定結果を応募者へ DM し、届いたら notified を立ててボタンを閉じる。
async fn notify_applicant(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    key: &str,
) {
    let lock = data.assist.lock_for(&format!("application-dm:{key}"));
    let _guard = lock.lock().await;
    let Some(raw) = data.assist.applications_entries.get(key) else {
        return;
    };
    let mut entry = super::to_assist(&raw);
    let status = entry
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if !applications::is_decided(&status) || entry.get("notified").map(|v| v.truthy()) == Some(true)
    {
        return;
    }
    let applicant_id = entry.get("applicant_id").and_then(|v| v.as_int());
    let delivered = match applicant_id {
        None => true, // ユーザー ID が無い応募は再試行できないため完了扱い。
        Some(applicant_id) => {
            let user_id = UserId::new(applicant_id as u64);
            let text = format!(
                "スタッフ応募の結果: **{}**",
                applications::status_label(&status)
            );
            match user_id.create_dm_channel(ctx).await {
                Ok(channel) => channel
                    .send_message(ctx, CreateMessage::new().content(text))
                    .await
                    .is_ok(),
                Err(_) => false,
            }
        }
    };
    if !delivered {
        return;
    }
    super::set_field(&mut entry, "notified", Json::Bool(true));
    data.assist
        .applications_entries
        .put(key, super::from_assist(&entry));
    let mut message = interaction.message.clone();
    let _ = message
        .edit(
            ctx,
            EditMessage::new()
                .embed(entry_embed(&entry))
                .components(review_components(true)),
        )
        .await;
}

/// 応募フォームのコンポーネント操作の振り分け（assist:application:*）。
pub async fn handle_component(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) -> Result<(), Error> {
    match interaction.data.custom_id.as_str() {
        CREATE_CUSTOM_ID => handle_create_component(ctx, data, interaction).await,
        "assist:application:accept" => handle_review(ctx, data, interaction, "accept").await,
        "assist:application:hold" => handle_review(ctx, data, interaction, "hold").await,
        "assist:application:deny" => handle_review(ctx, data, interaction, "deny").await,
        _ => Ok(()),
    }
}
