//! 自動翻訳の Discord 配線。
//! 元: src/core/general/translation.py（TranslationView /
//! TranslationMixin.on_message_translation）+
//! src/core/general/translation_settings.py（ユーザー単位設定の保存先）
//!
//! 設定は原本どおりユーザー単位で、共有 KV の
//! TRANSLATION_NAMESPACE（"translation_preferences"）に保存する
//! （ギルド設定ではない）。保存の読み書きは ai.rs の ai_preferences と
//! 同じく KvStore を都度開く形にする（Data への常駐フィールド追加は
//! 親の統合時に判断）。
//!
//! 既知の差分 / TODO:
//! - Webhook は原本同様チャンネルごとに名前で引く／無ければ作るが、
//!   原本のインスタンス内キャッシュ（_translation_webhooks）は持たない
//!   （毎回 webhooks() を引く。zeta.rs の get_or_create_webhook と同型）。
//! - アバターは原本の display_avatar（ギルドアバター優先）相当に
//!   メンバー経由で解決する。
//! - パネルは /general 本体の V2 パネルではなく、ephemeral の
//!   Embed + セレクト/ボタンで再描画する（panel.rs の既存パネルと同型）。

use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ChannelId, ChannelType, ComponentInteraction, CreateActionRow,
    CreateAllowedMentions, CreateAttachment, CreateButton, CreateEmbed, CreateInteractionResponse,
    CreateInteractionResponseMessage, CreateSelectMenu, CreateSelectMenuKind,
    CreateSelectMenuOption, CreateWebhook, ExecuteWebhook, Message, ReactionType,
};

use super::econ::{disable_components, wait_owner_action};
use crate::features::{Context, Data, Error};
use crate::logic::general::libretranslate::{
    interpret_response, resolve_config, translate_payload, translate_url, TranslateOutcome,
};
use crate::logic::general::translation as logic;
use crate::logic::general::translation_settings::{
    apply_settings_update, should_return_original, source_locale_flag, source_locale_label,
    source_locales, translation_settings, TranslationSettings, TRANSLATION_NAMESPACE,
};
use crate::logic::support::common::{parse_json, Json};
use crate::logic::support::localization::{
    locale_flag, locale_label, normalize_locale, LANGUAGE_SECTION, SUPPORTED_LOCALES,
};
use crate::shared::http::{HttpRequest, HttpTransport, ReqwestTransport};
use crate::shared::kv::KvStore;

/// Webhook 名（原本 _translation_webhook の "AGOBOT-Translate"）。
pub const WEBHOOK_NAME: &str = "AGOBOT-Translate";
const PANEL_TIMEOUT: Duration = Duration::from_secs(300);
const SOURCE_CUSTOM_ID: &str = "translation:source";
const TARGET_CUSTOM_ID: &str = "translation:target";
const TOGGLE_CUSTOM_ID: &str = "translation:toggle";

// ---------------------------------------------------------------------
// 設定の読み書き（KV: TRANSLATION_NAMESPACE、キーはユーザー ID）
// ---------------------------------------------------------------------

/// そのギルドの localization 言語（原本 localization.guild_locale）。
fn guild_locale(data: &Data, guild_id: i64) -> &'static str {
    let raw = data
        .guild_settings
        .get_raw_section(guild_id, LANGUAGE_SECTION);
    match raw.get("locale") {
        Some(Json::Str(text)) => normalize_locale(text),
        _ => normalize_locale(""),
    }
}

/// ユーザーの翻訳設定を読む（原本 translation.translation_settings）。
pub fn load_settings(data: &Data, user_id: u64, guild_id: Option<i64>) -> TranslationSettings {
    let store = KvStore::new(TRANSLATION_NAMESPACE);
    let map = store.load_local();
    let raw = map
        .get(&user_id.to_string())
        .cloned()
        .unwrap_or(Json::Obj(Vec::new()));
    let guild = guild_id.map(|gid| guild_locale(data, gid));
    translation_settings(&raw, guild)
}

/// ユーザーの翻訳設定を更新して保存する
/// （原本 translation_settings_update / update_translation_settings）。
pub fn save_settings(
    user_id: u64,
    enabled: Option<bool>,
    source_locale: Option<&str>,
    target_locale: Option<&str>,
) -> TranslationSettings {
    let mut store = KvStore::new(TRANSLATION_NAMESPACE);
    let key = user_id.to_string();
    let current = store
        .load_local()
        .get(&key)
        .cloned()
        .unwrap_or(Json::Obj(Vec::new()));
    let updated = apply_settings_update(&current, enabled, source_locale, target_locale);
    if let Err(error) = store.set(&key, updated.clone()) {
        tracing::error!("翻訳設定を保存できませんでした: {error}");
    }
    translation_settings(&updated, None)
}

// ---------------------------------------------------------------------
// LibreTranslate 呼び出し（原本 translate_message の実呼び出し部）
// ---------------------------------------------------------------------

/// テキストを翻訳する。原文をそのまま返すべき条件はロジック側
/// should_return_original で先に判定する。失敗は Err（原本の
/// LibreTranslateError 相当の文言）。
pub async fn translate_text(
    text: &str,
    source_locale: &str,
    target_locale: &str,
) -> Result<String, String> {
    let (skip, source, target) = should_return_original(text, source_locale, target_locale);
    if skip {
        return Ok(text.to_string());
    }
    let config = resolve_config(
        None,
        None,
        std::env::var("LIBRETRANSLATE_URL").ok().as_deref(),
        std::env::var("LIBRETRANSLATE_API_KEY").ok().as_deref(),
    );
    let payload = translate_payload(&config, text, source, target, "text");
    let req = HttpRequest {
        method: "POST".to_string(),
        url: translate_url(&config),
        headers: vec![("Content-Type".to_string(), "application/json".to_string())],
        body: Some(payload.into_bytes()),
        timeout: Duration::from_secs(config.timeout_seconds as u64),
        follow_redirects: true,
    };
    let response = ReqwestTransport
        .request(req)
        .await
        .map_err(|_| crate::logic::general::libretranslate::unreachable_message(&config))?;
    let body_text = response.text();
    let parsed = parse_json(&body_text);
    let translated = match parsed.as_ref().and_then(|data| data.get("translatedText")) {
        Some(Json::Str(text)) => Some(text.as_str()),
        _ => None,
    };
    match interpret_response(response.status, translated, &body_text) {
        TranslateOutcome::Ok(text) => Ok(text),
        TranslateOutcome::Error(message) => Err(message),
    }
}

// ---------------------------------------------------------------------
// Webhook（原本 _translation_webhook）
// ---------------------------------------------------------------------

/// チャンネルの (Webhook 親チャンネル, スレッド ID) を解決する
/// （zeta.rs の channel_parent_and_thread と同型）。
async fn parent_and_thread(
    ctx: &serenity::Context,
    channel_id: ChannelId,
) -> Option<(ChannelId, Option<ChannelId>)> {
    let channel = channel_id.to_channel(ctx).await.ok()?;
    let guild = channel.guild()?;
    match guild.kind {
        ChannelType::PublicThread | ChannelType::PrivateThread | ChannelType::NewsThread => {
            Some((guild.parent_id?, Some(channel_id)))
        }
        ChannelType::Text | ChannelType::News => Some((channel_id, None)),
        _ => None,
    }
}

/// 名前で Webhook を引く／無ければ作る。
async fn get_or_create_webhook(
    ctx: &serenity::Context,
    parent_id: ChannelId,
) -> Result<serenity::Webhook, Error> {
    let webhooks = parent_id.webhooks(ctx).await?;
    if let Some(found) = webhooks
        .into_iter()
        .find(|hook| hook.name.as_deref() == Some(WEBHOOK_NAME))
    {
        return Ok(found);
    }
    Ok(parent_id
        .create_webhook(ctx, CreateWebhook::new(WEBHOOK_NAME))
        .await?)
}

/// Bot のそのチャンネルでの権限（support/settings.rs の
/// bot_channel_permissions と同型）。
async fn bot_permissions(
    ctx: &serenity::Context,
    channel_id: ChannelId,
) -> Option<serenity::Permissions> {
    let channel = ctx.http.get_channel(channel_id).await.ok()?;
    let serenity::Channel::Guild(guild_channel) = channel else {
        return None;
    };
    let guild = ctx.cache.guild(guild_channel.guild_id)?;
    let bot_id = ctx.cache.current_user().id;
    let bot_member = guild.members.get(&bot_id)?;
    Some(guild.user_permissions_in(&guild_channel, bot_member))
}

/// 表示名（メンバー nick → ユーザー表示名。原本 display_name）。
fn display_name(message: &Message) -> String {
    message
        .member
        .as_ref()
        .and_then(|member| member.nick.clone())
        .unwrap_or_else(|| message.author.display_name().to_string())
}

// ---------------------------------------------------------------------
// Message フック（原本 on_message_translation）
// main.rs の Message イベントから呼ぶ想定。
// ---------------------------------------------------------------------

pub async fn handle_message(
    ctx: &serenity::Context,
    message: &Message,
    data: &Data,
) -> Result<(), Error> {
    let Some(guild_id) = message.guild_id else {
        return Ok(());
    };
    let settings = load_settings(data, message.author.id.get(), Some(guild_id.get() as i64));
    if !logic::should_translate(
        true,
        message.author.bot,
        message.webhook_id.map(|id| id.get() as i64),
        &message.content,
        !message.attachments.is_empty(),
        settings.enabled,
    ) {
        return Ok(());
    }
    // 権限: メッセージ管理 + Webhook 管理（原本 permissions_for(me)）。
    let perms = bot_permissions(ctx, message.channel_id).await;
    let allowed = perms
        .map(|p| logic::has_required_permissions(p.manage_messages(), p.manage_webhooks()))
        .unwrap_or(false);
    if !allowed {
        tracing::warn!(
            "自動翻訳にはメッセージ管理とWebhook管理権限が必要です (guild={} channel={})",
            guild_id.get(),
            message.channel_id.get()
        );
        return Ok(());
    }

    // 添付は元メッセージ削除前にダウンロードする（原本 to_file(use_cached=True)）。
    let mut files: Vec<CreateAttachment> = Vec::new();
    for attachment in &message.attachments {
        match attachment.download().await {
            Ok(bytes) => files.push(CreateAttachment::bytes(bytes, attachment.filename.clone())),
            Err(error) => {
                tracing::warn!("自動翻訳: 添付の取得に失敗しました: {error}");
                return Ok(());
            }
        }
    }
    let translated = if message.content.trim().is_empty() {
        String::new()
    } else {
        match translate_text(
            &message.content,
            settings.source_locale,
            settings.target_locale,
        )
        .await
        {
            Ok(text) => text,
            Err(error) => {
                tracing::warn!(
                    "自動翻訳APIの呼び出しに失敗しました (guild={}): {error}",
                    guild_id.get()
                );
                return Ok(());
            }
        }
    };
    let Some((parent_id, thread_id)) = parent_and_thread(ctx, message.channel_id).await else {
        return Ok(());
    };
    let webhook = match get_or_create_webhook(ctx, parent_id).await {
        Ok(webhook) => webhook,
        Err(error) => {
            tracing::warn!("自動翻訳メッセージの削除または送信に失敗しました: {error}");
            return Ok(());
        }
    };
    // 原本は delete → webhook.send の順。
    if let Err(error) = message.delete(ctx).await {
        tracing::warn!("自動翻訳メッセージの削除または送信に失敗しました: {error}");
        return Ok(());
    }
    // 原本の display_avatar 相当: ギルドアバター優先で解決する
    // （メンバーを引けない場合はユーザーアバターへフォールバック）。
    let avatar_url = match message.guild_id {
        Some(guild_id) => guild_id
            .member(ctx, message.author.id)
            .await
            .map(|member| member.face())
            .unwrap_or_else(|_| message.author.face()),
        None => message.author.face(),
    };
    let mut builder = ExecuteWebhook::new()
        .username(logic::webhook_username(&display_name(message)))
        .avatar_url(avatar_url)
        .allowed_mentions(CreateAllowedMentions::new());
    if !translated.is_empty() {
        builder = builder.content(translated);
    }
    if !files.is_empty() {
        builder = builder.add_files(files);
    }
    if let Some(thread) = thread_id {
        builder = builder.in_thread(thread);
    }
    if let Err(error) = webhook.execute(ctx, false, builder).await {
        tracing::warn!("自動翻訳メッセージの削除または送信に失敗しました: {error}");
    }
    Ok(())
}

// ---------------------------------------------------------------------
// 設定パネル（/general dispatch 値: "translation_settings"）
// ---------------------------------------------------------------------

fn panel_embed(settings: &TranslationSettings) -> CreateEmbed {
    CreateEmbed::new()
        .title("自動翻訳設定")
        .description(logic::panel_description(settings))
        .colour(0x5865F2)
}

fn panel_components(settings: &TranslationSettings) -> Vec<CreateActionRow> {
    let source_options: Vec<CreateSelectMenuOption> = source_locales()
        .into_iter()
        .map(|locale| {
            let mut option =
                CreateSelectMenuOption::new(source_locale_label(locale).unwrap_or(locale), locale)
                    .default_selection(locale == settings.source_locale);
            if let Some(flag) = source_locale_flag(locale) {
                option = option.emoji(ReactionType::Unicode(flag.to_string()));
            }
            option
        })
        .collect();
    let target_options: Vec<CreateSelectMenuOption> = SUPPORTED_LOCALES
        .iter()
        .map(|locale| {
            let mut option =
                CreateSelectMenuOption::new(locale_label(locale).unwrap_or(locale), *locale)
                    .default_selection(*locale == settings.target_locale);
            if let Some(flag) = locale_flag(locale) {
                option = option.emoji(ReactionType::Unicode(flag.to_string()));
            }
            option
        })
        .collect();
    vec![
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                SOURCE_CUSTOM_ID,
                CreateSelectMenuKind::String {
                    options: source_options,
                },
            )
            .placeholder("翻訳前の言語を選択してください"),
        ),
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                TARGET_CUSTOM_ID,
                CreateSelectMenuKind::String {
                    options: target_options,
                },
            )
            .placeholder("翻訳後の言語を選択してください"),
        ),
        CreateActionRow::Buttons(vec![CreateButton::new(TOGGLE_CUSTOM_ID)
            .label(logic::toggle_label(settings.enabled))
            .style(if settings.enabled {
                ButtonStyle::Danger
            } else {
                ButtonStyle::Success
            })]),
    ]
}

/// /general パネルからの入口（dispatch 値 "translation_settings"）。
pub async fn open_panel(
    ctx: &Context<'_>,
    data: &Data,
    interaction: &ComponentInteraction,
    owner: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let guild_id = interaction.guild_id.map(|g| g.get() as i64);
    let mut settings = load_settings(data, owner, guild_id);
    interaction
        .create_response(
            http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .embed(panel_embed(&settings))
                    .components(panel_components(&settings))
                    .ephemeral(true),
            ),
        )
        .await?;
    let message = interaction.get_response(http).await?;
    let shard = http.shard.clone();
    loop {
        let Some(action) = wait_owner_action(http, &shard, &message, owner, PANEL_TIMEOUT).await
        else {
            disable_components(http, &message).await;
            return Ok(());
        };
        match action.data.custom_id.as_str() {
            SOURCE_CUSTOM_ID | TARGET_CUSTOM_ID => {
                let value = match &action.data.kind {
                    serenity::ComponentInteractionDataKind::StringSelect { values } => {
                        values.first().cloned()
                    }
                    _ => None,
                };
                if let Some(value) = value {
                    if action.data.custom_id == SOURCE_CUSTOM_ID {
                        save_settings(owner, None, Some(&value), None);
                    } else {
                        save_settings(owner, None, None, Some(&value));
                    }
                    // 保存後にギルド既定を再解決した表示へ寄せる。
                    settings = load_settings(data, owner, guild_id);
                }
            }
            TOGGLE_CUSTOM_ID => {
                settings = save_settings(owner, Some(!settings.enabled), None, None);
            }
            _ => continue,
        }
        action
            .create_response(
                http,
                CreateInteractionResponse::UpdateMessage(
                    CreateInteractionResponseMessage::new()
                        .embed(panel_embed(&settings))
                        .components(panel_components(&settings)),
                ),
            )
            .await?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_shape_matches_python() {
        let settings = translation_settings(&Json::Obj(Vec::new()), None);
        let embed = panel_embed(&settings);
        let _ = embed;
        let rows = panel_components(&settings);
        assert_eq!(rows.len(), 3);
        // 翻訳前セレクトは auto + 8 ロケール、翻訳後は 8 ロケール。
        assert_eq!(source_locales().len(), 9);
        assert_eq!(SUPPORTED_LOCALES.len(), 8);
    }

    #[test]
    fn translate_shortcut_returns_original() {
        // 同一言語（auto でない）は API を叩かず原文を返す。
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            assert_eq!(translate_text("hello", "en", "en").await.unwrap(), "hello");
            assert_eq!(translate_text("  ", "auto", "en").await.unwrap(), "  ");
        });
    }
}
