//! 提案箱の Discord 配線。
//! 元: core/support/server_assist/features/suggestions.py
//!
//! 呼び出し形態は Python 版に合わせる:
//! - パネル（`panel_embed` / `panel_components`）の「提案する」ボタン
//!   → 投稿モーダル → 設定済みチャンネルへ提案メッセージを投稿。
//! - 提案メッセージの賛成/反対ボタンで投票（永続 View の custom_id
//!   assist:suggestion:* で振り分け）。投票の適用はロジック側。
//! - エントリは KVStore namespace `server_assist_suggestions` に
//!   メッセージ ID をキーとして保存する。
//!
//! TODO(未配線):
//! - 設定画面（提案先チャンネル選択・トグル・パネル送信）は
//!   /support パネル側の配線待ち。設定値は guild_settings ストアから
//!   読むため、Web ダッシュボード等で保存された設定はそのまま効く。

use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ChannelId, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed,
    CreateInputText, CreateInteractionResponse, CreateInteractionResponseMessage, CreateMessage,
    CreateModal, InputTextStyle, ModalInteraction,
};

use super::{from_assist, modal_value, respond_ephemeral};
use crate::features::{Data, Error};
use crate::logic::support::server_assist::suggestions::{self, EmbedData, VoteOutcome};
use crate::logic::support::server_assist::Json;

pub const CREATE_CUSTOM_ID: &str = "assist:suggestion:create";
pub const UP_CUSTOM_ID: &str = "assist:suggestion:up";
pub const DOWN_CUSTOM_ID: &str = "assist:suggestion:down";
pub const CREATE_MODAL_ID: &str = "assist:suggestion:create_modal";

const COLOR: u32 = 0xFFFFFF;

fn to_embed(data: &EmbedData) -> CreateEmbed {
    let mut embed = CreateEmbed::new()
        .title(data.title.clone())
        .description(data.description.clone())
        .color(COLOR);
    for (name, value, inline) in &data.fields {
        embed = embed.field(name.clone(), value.clone(), *inline);
    }
    if !data.footer.is_empty() {
        embed = embed.footer(serenity::CreateEmbedFooter::new(data.footer.clone()));
    }
    embed
}

/// パネル Embed（Python 版 build_panel_embed）。
pub fn panel_embed() -> CreateEmbed {
    to_embed(&suggestions::panel_embed())
}

/// パネルのコンポーネント（「提案する」ボタン）。
pub fn panel_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![CreateButton::new(
        CREATE_CUSTOM_ID,
    )
    .label("提案する")
    .style(ButtonStyle::Primary)])]
}

/// 提案 Embed（Python 版 build_embed）。
pub fn entry_embed(entry: &Json) -> CreateEmbed {
    to_embed(&suggestions::entry_embed(entry))
}

/// 投票ボタンのラベル（Python 版 SuggestionVoteView: "賛成 {up}" 等）。
pub fn vote_labels(entry: &Json) -> (String, String) {
    let count = |key: &str| match entry.get(key) {
        Some(Json::Arr(items)) => items.len(),
        _ => 0,
    };
    (
        format!("賛成 {}", count("up")),
        format!("反対 {}", count("down")),
    )
}

/// 提案メッセージのコンポーネント（賛成/反対ボタン、票数ラベル付き）。
pub fn vote_components(entry: &Json) -> Vec<CreateActionRow> {
    let (up_label, down_label) = vote_labels(entry);
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new(UP_CUSTOM_ID)
            .label(up_label)
            .style(ButtonStyle::Success),
        CreateButton::new(DOWN_CUSTOM_ID)
            .label(down_label)
            .style(ButtonStyle::Danger),
    ])]
}

/// モーダル送信時のエントリ組み立て（Python 版 SuggestionCreateModal
/// .on_submit の entry dict）。タイトル100文字・本文2000文字に切る。
pub fn build_entry(
    guild_id: i64,
    channel_id: i64,
    author_id: i64,
    author_name: &str,
    title_input: &str,
    body_input: &str,
) -> Json {
    let title: String = if title_input.is_empty() {
        "提案".to_string()
    } else {
        title_input.chars().take(100).collect()
    };
    let body: String = body_input.chars().take(2000).collect();
    Json::Obj(vec![
        ("guild_id".into(), Json::Int(guild_id)),
        ("channel_id".into(), Json::Int(channel_id)),
        ("author_id".into(), Json::Int(author_id)),
        ("author_name".into(), Json::Str(author_name.to_string())),
        ("title".into(), Json::Str(title)),
        ("body".into(), Json::Str(body)),
        ("up".into(), Json::Arr(Vec::new())),
        ("down".into(), Json::Arr(Vec::new())),
        ("status".into(), Json::Str("受付中".into())),
    ])
}

fn settings(data: &Data, guild_id: i64) -> suggestions::SuggestionsSettings {
    data.guild_settings.ensure_loaded(data.monotonic_now());
    suggestions::settings(&data.guild_settings.get_section(guild_id, suggestions::KEY))
}

/// 「提案する」ボタン: 設定を確認して投稿モーダルを開く
/// （Python 版 handle_create）。
pub async fn handle_create_component(
    http: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) -> Result<(), Error> {
    let Some(guild_id) = interaction.guild_id else {
        return respond_ephemeral(http, interaction, "サーバー内で実行してください。").await;
    };
    let current = settings(data, guild_id.get() as i64);
    if !current.enabled || current.channel_id.is_none() {
        return respond_ephemeral(http, interaction, "提案箱は現在オフです。").await;
    }
    let modal = CreateModal::new(CREATE_MODAL_ID, "提案を送信").components(vec![
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Short, "提案のタイトル", "title")
                .max_length(100)
                .required(true)
                .placeholder("例: 新しいイベントを追加してほしい"),
        ),
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Paragraph, "提案の内容", "body")
                .max_length(2000)
                .required(true)
                .placeholder("理由や具体的な案を書いてください。"),
        ),
    ]);
    interaction
        .create_response(http, CreateInteractionResponse::Modal(modal))
        .await?;
    Ok(())
}

/// 投稿モーダルの送信: 提案メッセージを投稿してエントリを保存する
/// （Python 版 SuggestionCreateModal.on_submit）。
pub async fn handle_create_submit(
    http: &serenity::Context,
    data: &Data,
    interaction: &ModalInteraction,
) -> Result<(), Error> {
    let reply_error = |content: &str| {
        let content = content.to_string();
        async move {
            interaction
                .create_response(
                    http,
                    CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new()
                            .content(content)
                            .ephemeral(true),
                    ),
                )
                .await?;
            Ok::<(), Error>(())
        }
    };
    let Some(guild_id) = interaction.guild_id else {
        return reply_error("サーバー内で実行してください。").await;
    };
    let guild_id_i = guild_id.get() as i64;
    let current = settings(data, guild_id_i);
    let Some(channel_id) = current.channel_id else {
        return reply_error("提案箱は現在オフです。").await;
    };
    if !current.enabled {
        return reply_error("提案箱は現在オフです。").await;
    }
    let channel = ChannelId::new(channel_id as u64);
    if channel.to_channel(http).await.is_err() {
        return reply_error("提案先のチャンネルが見つかりません。").await;
    }
    let author_name = super::display_name(&interaction.user, interaction.member.as_ref());
    let entry = build_entry(
        guild_id_i,
        channel_id,
        interaction.user.id.get() as i64,
        &author_name,
        &modal_value(interaction, "title"),
        &modal_value(interaction, "body"),
    );
    let message = channel
        .send_message(
            http,
            CreateMessage::new()
                .embed(entry_embed(&entry))
                .components(vote_components(&entry)),
        )
        .await;
    let message = match message {
        Ok(message) => message,
        Err(error) => {
            tracing::error!("提案を投稿できませんでした: guild={guild_id_i}: {error}");
            return reply_error("提案を投稿できませんでした。").await;
        }
    };
    data.assist
        .suggestions_entries
        .put(&message.id.get().to_string(), from_assist(&entry));
    interaction
        .create_response(
            http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new().content("提案を投稿しました。"),
            ),
        )
        .await?;
    Ok(())
}

fn vote_ids(entry: &Json, key: &str) -> Vec<i64> {
    match entry.get(key) {
        Some(Json::Arr(items)) => items.iter().filter_map(|v| v.as_int_loose()).collect(),
        _ => Vec::new(),
    }
}

/// 賛成/反対ボタン（Python 版 handle_vote）。
pub async fn handle_vote(
    http: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    action: &str,
) -> Result<(), Error> {
    let key = interaction.message.id.get().to_string();
    let Some(raw) = data.assist.suggestions_entries.get(&key) else {
        return respond_ephemeral(http, interaction, "この提案は見つかりません。").await;
    };
    let mut entry = super::to_assist(&raw);
    let user_id = interaction.user.id.get() as i64;
    let up = vote_ids(&entry, "up");
    let down = vote_ids(&entry, "down");
    match suggestions::apply_vote(&up, &down, user_id, action) {
        VoteOutcome::Rejected(message) => respond_ephemeral(http, interaction, message).await,
        VoteOutcome::Applied { up, down } => {
            super::set_field(
                &mut entry,
                "up",
                Json::Arr(up.iter().map(|u| Json::Int(*u)).collect()),
            );
            super::set_field(
                &mut entry,
                "down",
                Json::Arr(down.iter().map(|u| Json::Int(*u)).collect()),
            );
            data.assist
                .suggestions_entries
                .put(&key, from_assist(&entry));
            interaction
                .create_response(
                    http,
                    CreateInteractionResponse::UpdateMessage(
                        CreateInteractionResponseMessage::new()
                            .embed(entry_embed(&entry))
                            .components(vote_components(&entry)),
                    ),
                )
                .await?;
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::support::server_assist::Json as A;

    #[test]
    fn build_entry_truncates_and_defaults() {
        let entry = build_entry(1, 2, 3, "作者", "", "本文");
        assert_eq!(entry.get("title"), Some(&A::Str("提案".into())));
        assert_eq!(entry.get("status"), Some(&A::Str("受付中".into())));
        assert_eq!(entry.get("up"), Some(&A::Arr(vec![])));

        let long_title = "あ".repeat(150);
        let long_body = "い".repeat(2500);
        let entry = build_entry(1, 2, 3, "作者", &long_title, &long_body);
        match entry.get("title") {
            Some(A::Str(s)) => assert_eq!(s.chars().count(), 100),
            other => panic!("title: {other:?}"),
        }
        match entry.get("body") {
            Some(A::Str(s)) => assert_eq!(s.chars().count(), 2000),
            other => panic!("body: {other:?}"),
        }
    }

    #[test]
    fn vote_labels_include_counts() {
        let mut entry = build_entry(1, 2, 3, "作者", "題", "本文");
        assert_eq!(vote_labels(&entry), ("賛成 0".into(), "反対 0".into()));
        super::super::set_field(
            &mut entry,
            "up",
            A::Arr(vec![A::Int(1), A::Int(2), A::Int(3)]),
        );
        super::super::set_field(&mut entry, "down", A::Arr(vec![A::Int(4)]));
        assert_eq!(vote_labels(&entry), ("賛成 3".into(), "反対 1".into()));
        assert_eq!(vote_components(&entry).len(), 1);
        assert_eq!(panel_components().len(), 1);
    }

    #[test]
    fn vote_ids_reads_ints_only() {
        let entry = A::Obj(vec![(
            "up".into(),
            A::Arr(vec![
                A::Int(1),
                A::Str("x".into()),
                A::Bool(true),
                A::Num(2.5),
            ]),
        )]);
        // Python 版は保存値をそのまま比較するが、保存形式は int の列。
        // as_int_loose では bool が 1 として残る（保存側が int しか書かない）。
        assert_eq!(vote_ids(&entry, "up"), vec![1, 1]);
        assert_eq!(vote_ids(&entry, "down"), Vec::<i64>::new());
    }
}
