//! 匿名のつぶやきパネルの Discord 配線。
//! 元: src/core/general/whisper/cog.py（WhisperCog / WhisperView /
//! WhisperModal）
//!
//! 永続 View のボタン（custom_id = BUTTON_CUSTOM_ID
//! "whisper_button_panel"）は main.rs の InteractionCreate 振り分けから
//! handle_component を呼ぶ形で受ける。パネル設置は /general からの
//! open_panel と、単独コマンド whisper（原本 WhisperCog.whisper の
//! 呼び出し口）の両方を用意する。
//!
//! 既知の差分 / TODO:
//! - 原本の active_panels は Cog インスタンスのメモリ dict。Rust 版は
//!   Data にフィールドが無いため、プロセス内 static に
//!   logic 側 ActivePanels を保持する（再起動で消える点は原本も同じ）。
//!   Data へ移す場合は親の統合時に差し替えること。
//! - モーダルの custom_id は原本に無いため "whisper_modal" を使う。
//! - 原本はモーダル送信時に interaction.response.defer(ephemeral=True)
//!   してから投稿する。Rust 版はモーダル応答を投稿完了の応答に使う
//!   （投稿自体は同じチャンネルへの通常送信）。

use std::sync::{Mutex, OnceLock};

use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ChannelId, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed,
    CreateInputText, CreateInteractionResponse, CreateInteractionResponseMessage, CreateMessage,
    CreateModal, GuildId, InputTextStyle, Message,
};

use crate::features::game::party::{modal_field, prompt_modal};
use crate::features::{Context, Data, Error};
use crate::logic::general::whisper::{
    whisper_panel_embed, whisper_post_embed, ActivePanels, WhisperEmbed, BUTTON_CUSTOM_ID,
    BUTTON_LABEL, CONTENT_MAX_LENGTH, PANEL_COLOR,
};

/// モーダルの custom_id（原本に無いため Rust 版で付与）。
pub const MODAL_CUSTOM_ID: &str = "whisper_modal";
const MODAL_FIELD_ID: &str = "content";

/// プロセス内のアクティブパネル索引（原本 WhisperCog.active_panels）。
fn active_panels() -> &'static Mutex<ActivePanels> {
    static PANELS: OnceLock<Mutex<ActivePanels>> = OnceLock::new();
    PANELS.get_or_init(|| Mutex::new(ActivePanels::new()))
}

fn to_create_embed(embed: &WhisperEmbed) -> CreateEmbed {
    let mut builder = CreateEmbed::new().colour(embed.color);
    if let Some(title) = &embed.title {
        builder = builder.title(title.clone());
    }
    if let Some(description) = &embed.description {
        builder = builder.description(description.clone());
    }
    builder
}

/// つぶやきパネルのコンポーネント（永続ボタンの1行）。
pub fn panel_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![CreateButton::new(
        BUTTON_CUSTOM_ID,
    )
    .label(BUTTON_LABEL)
    .style(ButtonStyle::Primary)])]
}

/// 旧パネルがあれば削除する（原本の active_panels 差し替え前処理）。
async fn delete_old_panel(ctx: &serenity::Context, guild_id: u64) {
    let old = active_panels().lock().unwrap().get(guild_id as i64);
    if let Some((channel_id, message_id)) = old {
        let channel = ChannelId::new(channel_id as u64);
        if let Ok(old_message) = channel
            .message(ctx, serenity::MessageId::new(message_id as u64))
            .await
        {
            if let Err(error) = old_message.delete(ctx).await {
                tracing::debug!("Whisper: 旧パネルの削除に失敗しました: {error}");
            }
        }
    }
}

/// チャンネルへ新しいパネルを設置し、索引を差し替える。
pub async fn install_panel(
    ctx: &serenity::Context,
    channel_id: ChannelId,
    guild_id: Option<GuildId>,
) -> Result<Message, Error> {
    if let Some(guild_id) = guild_id {
        delete_old_panel(ctx, guild_id.get()).await;
    }
    let message = channel_id
        .send_message(
            ctx,
            CreateMessage::new()
                .embed(to_create_embed(&whisper_panel_embed()))
                .components(panel_components()),
        )
        .await?;
    if let Some(guild_id) = guild_id {
        active_panels().lock().unwrap().replace(
            guild_id.get() as i64,
            channel_id.get() as i64,
            message.id.get() as i64,
        );
    }
    Ok(message)
}

/// /general パネルからの入口（パネル設置）。
pub async fn open_panel(
    ctx: &Context<'_>,
    _data: &Data,
    interaction: &ComponentInteraction,
    _owner: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    interaction
        .create_response(
            http,
            CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
        )
        .await?;
    install_panel(http, interaction.channel_id, interaction.guild_id).await?;
    Ok(())
}

/// パネル設置コマンド（原本 WhisperCog.whisper の呼び出し口）。
#[poise::command(slash_command)]
pub async fn whisper(ctx: Context<'_>) -> Result<(), Error> {
    ctx.defer_ephemeral().await?;
    install_panel(ctx.serenity_context(), ctx.channel_id(), ctx.guild_id()).await?;
    Ok(())
}

/// 永続ボタンの処理（main.rs の InteractionCreate 振り分け用）。
/// custom_id が BUTTON_CUSTOM_ID のときだけ処理し、処理したら true。
/// モーダルを開き、送信されたら匿名 Embed を投稿してパネルを
/// 差し替える（原本 WhisperModal.on_submit）。
pub async fn handle_component(
    ctx: &serenity::Context,
    _data: &Data,
    interaction: &ComponentInteraction,
) -> Result<bool, Error> {
    if interaction.data.custom_id != BUTTON_CUSTOM_ID {
        return Ok(false);
    }
    let modal = CreateModal::new(MODAL_CUSTOM_ID, "匿名のつぶやき").components(vec![
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Paragraph, "内容", MODAL_FIELD_ID)
                .placeholder("つぶやきたい内容を入力してください")
                .max_length(CONTENT_MAX_LENGTH as u16)
                .required(true),
        ),
    ]);
    let shard = ctx.shard.clone();
    let Some(submit) = prompt_modal(
        ctx,
        &shard,
        interaction,
        modal,
        MODAL_CUSTOM_ID,
        interaction.user.id.get(),
        300,
    )
    .await
    else {
        return Ok(true);
    };
    let content = modal_field(&submit, MODAL_FIELD_ID);
    // モーダル応答は ephemeral の defer（原本 defer(ephemeral=True)）。
    submit
        .create_response(
            ctx,
            CreateInteractionResponse::Defer(
                CreateInteractionResponseMessage::new().ephemeral(true),
            ),
        )
        .await?;
    let channel_id = submit.channel_id;
    channel_id
        .send_message(
            ctx,
            CreateMessage::new().embed(to_create_embed(&whisper_post_embed(&content))),
        )
        .await?;
    // 旧パネルを消して新しいパネルを設置する（原本 on_submit 後段）。
    install_panel(ctx, channel_id, submit.guild_id).await?;
    Ok(true)
}

/// パネル色が原本どおりか（PANEL_COLOR の参照を兼ねる）。
pub fn panel_color() -> u32 {
    PANEL_COLOR
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_shape_matches_python() {
        let embed = to_create_embed(&whisper_panel_embed());
        let _ = embed;
        let rows = panel_components();
        assert_eq!(rows.len(), 1);
        assert_eq!(BUTTON_CUSTOM_ID, "whisper_button_panel");
        assert_eq!(panel_color(), 0x3498DB);
    }

    #[test]
    fn post_embed_shape() {
        let post = whisper_post_embed("テスト");
        assert_eq!(post.title, None);
        assert_eq!(post.description.as_deref(), Some("テスト"));
        assert_eq!(post.color, PANEL_COLOR);
    }
}
