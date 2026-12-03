//! 投票の Discord 配線。
//! 元: core/support/server_assist/features/polls.py
//!
//! 呼び出し形態は Python 版に合わせる:
//! - パネル（`panel_embed` / `panel_components`）の「投票を作成」ボタン
//!   → 作成モーダル → 設定済みチャンネルへ投票メッセージを投稿。
//! - 投票メッセージのセレクトで投票、ボタンで締め切り/表示更新。
//!   いずれも永続 View の custom_id（assist:poll:*）で振り分ける。
//! - エントリは KVStore namespace `server_assist_polls` に
//!   メッセージ ID をキーとして保存する。
//!
//! TODO(未配線):
//! - 設定画面（投稿先チャンネル選択・複数選択トグル・パネル送信）は
//!   /support パネル側の配線待ち。設定値は guild_settings ストアから
//!   読むため、Web ダッシュボード等で保存された設定はそのまま効く。

use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ChannelId, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed,
    CreateInputText, CreateInteractionResponse, CreateInteractionResponseMessage, CreateMessage,
    CreateModal, CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption, EditMessage,
    InputTextStyle, ModalInteraction,
};

use super::{from_assist, modal_value, respond_ephemeral, set_field};
use crate::features::{Data, Error};
use crate::logic::support::server_assist::polls::{
    self, PollEntry, CREATE_COOLDOWN, REFRESH_COOLDOWN, VOTE_COOLDOWN,
};
use crate::logic::support::server_assist::{has_manage_permission, Json};

pub const CREATE_CUSTOM_ID: &str = "assist:poll:create";
pub const VOTE_CUSTOM_ID: &str = "assist:poll:vote";
pub const CLOSE_CUSTOM_ID: &str = "assist:poll:close";
pub const REFRESH_CUSTOM_ID: &str = "assist:poll:refresh";
pub const CREATE_MODAL_ID: &str = "assist:poll:create_modal";

const COLOR: u32 = 0xFFFFFF;

/// パネル Embed（Python 版 build_panel_embed）。
pub fn panel_embed() -> CreateEmbed {
    CreateEmbed::new()
        .title("投票")
        .description(
            "作成した投票には、その場で投票できます。\
             \n締め切りは作成者か「サーバーの管理」権限を持つ人が操作できます。",
        )
        .color(COLOR)
}

/// パネルのコンポーネント（「投票を作成」ボタン）。
pub fn panel_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![CreateButton::new(
        CREATE_CUSTOM_ID,
    )
    .label("投票を作成")
    .style(ButtonStyle::Primary)])]
}

/// 投票 Embed の表示データ（タイトルは常に「投票」）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PollEmbedData {
    pub description: String,
    pub fields: Vec<(String, String, bool)>,
    pub footer: String,
}

/// 投票 Embed の表示データ組み立て（Python 版 build_embed）。
/// 集計と文面はロジック側 PollEntry を使う。
pub fn entry_embed_data(entry: &PollEntry) -> PollEmbedData {
    let (counts, total) = entry.tally();
    let maximum = counts.iter().copied().max().unwrap_or(0);
    let fields = entry
        .options
        .iter()
        .enumerate()
        .map(|(index, option)| {
            let count = counts.get(index).copied().unwrap_or(0);
            (
                PollEntry::field_name(index, option),
                PollEntry::field_value(count, maximum),
                false,
            )
        })
        .collect();
    PollEmbedData {
        description: entry.question_text(),
        fields,
        footer: entry.footer_text(total),
    }
}

/// 投票 Embed（Python 版 build_embed）。
pub fn entry_embed(entry: &PollEntry) -> CreateEmbed {
    let data = entry_embed_data(entry);
    let mut embed = CreateEmbed::new()
        .title("投票")
        .description(data.description)
        .color(COLOR);
    for (name, value, inline) in data.fields {
        embed = embed.field(name, value, inline);
    }
    embed.footer(serenity::CreateEmbedFooter::new(data.footer))
}

/// 投票セレクトの仕様（選択肢ラベルと最大選択数）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoteSelectSpec {
    /// 表示ラベル（"{n}. {選択肢}"、100文字まで）。
    pub labels: Vec<String>,
    pub max_values: u8,
}

/// Python 版 PollVoteSelect の仕様: 複数選択かつ選択肢が2つ以上の
/// ときだけ最大数が選択肢数になり、それ以外は1。
pub fn vote_select_spec(entry: &PollEntry) -> VoteSelectSpec {
    let labels = entry
        .options
        .iter()
        .enumerate()
        .map(|(index, label)| {
            format!("{}. {}", index + 1, label)
                .chars()
                .take(100)
                .collect()
        })
        .collect::<Vec<_>>();
    let multiple = entry.multiple && labels.len() > 1;
    VoteSelectSpec {
        max_values: if multiple { labels.len() as u8 } else { 1 },
        labels,
    }
}

/// 投票メッセージのコンポーネント（Python 版 PollVoteView）。
/// 締め切り済みは全体を無効化する。
pub fn vote_components(entry: &PollEntry, disabled: bool) -> Vec<CreateActionRow> {
    let spec = vote_select_spec(entry);
    let options: Vec<CreateSelectMenuOption> = spec
        .labels
        .iter()
        .enumerate()
        .map(|(index, label)| CreateSelectMenuOption::new(label.clone(), index.to_string()))
        .collect();
    let select = CreateSelectMenu::new(VOTE_CUSTOM_ID, CreateSelectMenuKind::String { options })
        .placeholder("選択肢を選んで投票")
        .min_values(0)
        .max_values(spec.max_values)
        .disabled(disabled);
    vec![
        CreateActionRow::SelectMenu(select),
        CreateActionRow::Buttons(vec![
            CreateButton::new(CLOSE_CUSTOM_ID)
                .label("締め切る")
                .style(ButtonStyle::Secondary)
                .disabled(disabled),
            CreateButton::new(REFRESH_CUSTOM_ID)
                .label("表示を更新")
                .style(ButtonStyle::Secondary)
                .disabled(disabled),
        ]),
    ]
}

/// 作成モーダル送信時のエントリ組み立て（Python 版 PollCreateModal.on_submit
/// の entry dict）。質問・選択肢の正規化はロジック側で行う。
pub fn build_entry(
    guild_id: i64,
    channel_id: i64,
    author_id: i64,
    author_name: &str,
    question_input: &str,
    options_input: &str,
    multiple: bool,
) -> Result<Json, String> {
    let options = polls::parse_options(options_input);
    polls::validate_options(&options)?;
    let votes = Json::Arr((0..options.len()).map(|_| Json::Arr(Vec::new())).collect());
    Ok(Json::Obj(vec![
        ("guild_id".into(), Json::Int(guild_id)),
        ("channel_id".into(), Json::Int(channel_id)),
        ("author_id".into(), Json::Int(author_id)),
        ("author_name".into(), Json::Str(author_name.to_string())),
        (
            "question".into(),
            Json::Str(polls::normalize_question(question_input)),
        ),
        (
            "options".into(),
            Json::Arr(options.into_iter().map(Json::Str).collect()),
        ),
        ("votes".into(), votes),
        ("multiple".into(), Json::Bool(multiple)),
        ("status".into(), Json::Str("open".into())),
    ]))
}

fn settings(data: &Data, guild_id: i64) -> polls::PollSettings {
    data.guild_settings.ensure_loaded(data.monotonic_now());
    polls::settings(&data.guild_settings.get_section(guild_id, polls::KEY))
}

/// 「投票を作成」ボタン: 設定を確認して作成モーダルを開く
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
        return respond_ephemeral(http, interaction, "投票は現在オフです。").await;
    }
    let modal = CreateModal::new(CREATE_MODAL_ID, "投票を作成").components(vec![
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Short, "質問", "question")
                .max_length(200)
                .required(true)
                .placeholder("例: 次のイベントはどれがいい？"),
        ),
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Paragraph, "選択肢（1行に1つ）", "options")
                .max_length(1000)
                .required(true)
                .placeholder("ラーメン\nカレー\n寿司"),
        ),
    ]);
    interaction
        .create_response(http, CreateInteractionResponse::Modal(modal))
        .await?;
    Ok(())
}

/// 作成モーダルの送信: 投票メッセージを投稿してエントリを保存する
/// （Python 版 PollCreateModal.on_submit）。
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
        return reply_error("投票は現在オフです。").await;
    };
    if !current.enabled {
        return reply_error("投票は現在オフです。").await;
    }
    let channel = ChannelId::new(channel_id as u64);
    if channel.to_channel(http).await.is_err() {
        return reply_error("投票先のチャンネルが見つかりません。").await;
    }
    let author_name = super::display_name(&interaction.user, interaction.member.as_ref());
    let entry = match build_entry(
        guild_id_i,
        channel_id,
        interaction.user.id.get() as i64,
        &author_name,
        &modal_value(interaction, "question"),
        &modal_value(interaction, "options"),
        current.multiple,
    ) {
        Ok(entry) => entry,
        Err(message) => return reply_error(&message).await,
    };
    let cooldown_key = (guild_id_i, interaction.user.id.get() as i64);
    // ガードは await の前に落とす（Send 制約のため判定だけ先に行う）
    let allowed = {
        let mut cooldowns = data.assist.poll_create_cooldowns.lock().unwrap();
        cooldowns.try_acquire(cooldown_key, data.monotonic_now(), CREATE_COOLDOWN)
    };
    if !allowed {
        return reply_error("連続で投票を作成できません。少し待ってください。").await;
    }
    interaction
        .create_response(
            http,
            CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
        )
        .await?;
    let poll_entry = PollEntry::from_json(&entry);
    let message = channel
        .send_message(
            http,
            CreateMessage::new()
                .embed(entry_embed(&poll_entry))
                .components(vote_components(&poll_entry, false)),
        )
        .await;
    let message = match message {
        Ok(message) => message,
        Err(error) => {
            tracing::error!("投票を投稿できませんでした: guild={guild_id_i}: {error}");
            interaction
                .create_followup(
                    http,
                    serenity::CreateInteractionResponseFollowup::new()
                        .content("投票を投稿できませんでした。")
                        .ephemeral(true),
                )
                .await?;
            return Ok(());
        }
    };
    data.assist
        .polls_entries
        .put_deferred(&message.id.get().to_string(), from_assist(&entry));
    interaction
        .create_followup(
            http,
            serenity::CreateInteractionResponseFollowup::new().content("投票を作成しました。"),
        )
        .await?;
    Ok(())
}

async fn followup_ephemeral(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
    content: &str,
) -> Result<(), Error> {
    interaction
        .create_followup(
            http,
            serenity::CreateInteractionResponseFollowup::new()
                .content(content)
                .ephemeral(true),
        )
        .await?;
    Ok(())
}

/// 投票セレクトの操作（Python 版 handle_vote）。
pub async fn handle_vote(
    http: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    values: &[String],
) -> Result<(), Error> {
    let message_id = interaction.message.id.get();
    let user_id = interaction.user.id.get() as i64;
    let allowed = {
        let mut cooldowns = data.assist.poll_vote_cooldowns.lock().unwrap();
        cooldowns.try_acquire(
            (message_id as i64, user_id),
            data.monotonic_now(),
            VOTE_COOLDOWN,
        )
    };
    if !allowed {
        return respond_ephemeral(http, interaction, "少し待ってから投票してください。").await;
    }
    // ロック待ちや初回の読み込みより先に ACK する（Python 版の defer 相当）。
    interaction
        .create_response(http, CreateInteractionResponse::Acknowledge)
        .await?;
    let lock = data.assist.lock_for(&message_id.to_string());
    let _guard = lock.lock().await;
    let key = message_id.to_string();
    let Some(raw) = data.assist.polls_entries.get(&key) else {
        return followup_ephemeral(http, interaction, "この投票は見つかりません。").await;
    };
    let entry_json = super::to_assist(&raw);
    if entry_json.get("status").and_then(|v| v.as_str()) != Some("open") {
        return followup_ephemeral(http, interaction, "この投票は締め切られています。").await;
    }
    let mut entry = PollEntry::from_json(&entry_json);
    let value_refs: Vec<&str> = values.iter().map(|v| v.as_str()).collect();
    let chosen = polls::parse_chosen(&value_refs, entry.options.len());
    if let Err(polls::VoteError::VoterCap) =
        polls::apply_vote(&mut entry.votes, entry.multiple, user_id, &chosen)
    {
        return followup_ephemeral(http, interaction, "この選択肢は票の上限に達しています。").await;
    }
    let mut entry_json = entry_json;
    set_field(
        &mut entry_json,
        "votes",
        Json::Arr(
            entry
                .votes
                .iter()
                .map(|users| Json::Arr(users.iter().map(|u| Json::Int(*u)).collect()))
                .collect(),
        ),
    );
    data.assist
        .polls_entries
        .put_deferred(&key, from_assist(&entry_json));
    let edited = interaction
        .channel_id
        .edit_message(
            http,
            interaction.message.id,
            EditMessage::new()
                .embed(entry_embed(&entry))
                .components(vote_components(&entry, false)),
        )
        .await;
    if edited.is_err() {
        return followup_ephemeral(
            http,
            interaction,
            "投票は保存しましたが、表示を更新できませんでした。「表示を更新」を押してください。",
        )
        .await;
    }
    Ok(())
}

/// 締め切りボタン（Python 版 handle_close）。
pub async fn handle_close(
    http: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) -> Result<(), Error> {
    interaction
        .create_response(http, CreateInteractionResponse::Acknowledge)
        .await?;
    let message_id = interaction.message.id.get();
    let key = message_id.to_string();
    let lock = data.assist.lock_for(&key);
    let _guard = lock.lock().await;
    let Some(raw) = data.assist.polls_entries.get(&key) else {
        return followup_ephemeral(http, interaction, "この投票は見つかりません。").await;
    };
    let mut entry_json = super::to_assist(&raw);
    let user_id = interaction.user.id.get() as i64;
    let author_id = entry_json.get("author_id").and_then(|v| v.as_int_loose());
    let permissions = interaction
        .member
        .as_ref()
        .and_then(|member| member.permissions);
    let can_manage = match permissions {
        Some(permissions) => has_manage_permission(
            permissions.contains(serenity::Permissions::ADMINISTRATOR),
            permissions.contains(serenity::Permissions::MANAGE_GUILD),
        ),
        None => false,
    };
    if Some(user_id) != author_id && !can_manage {
        return followup_ephemeral(
            http,
            interaction,
            "締め切れるのは作成者か「サーバーの管理」権限を持つ人だけです。",
        )
        .await;
    }
    let mut changed = false;
    if entry_json.get("status").and_then(|v| v.as_str()) != Some("closed") {
        set_field(&mut entry_json, "status", Json::Str("closed".into()));
        set_field(&mut entry_json, "closed_by", Json::Int(user_id));
        data.assist
            .polls_entries
            .put_deferred(&key, from_assist(&entry_json));
        changed = true;
    }
    let entry = PollEntry::from_json(&entry_json);
    let edited = interaction
        .channel_id
        .edit_message(
            http,
            interaction.message.id,
            EditMessage::new()
                .embed(entry_embed(&entry))
                .components(vote_components(&entry, true)),
        )
        .await;
    if edited.is_err() {
        return followup_ephemeral(
            http,
            interaction,
            "締め切りは保存しましたが、表示を更新できませんでした。もう一度押してください。",
        )
        .await;
    }
    if changed {
        interaction
            .create_followup(
                http,
                serenity::CreateInteractionResponseFollowup::new()
                    .content("投票を締め切りました。"),
            )
            .await?;
    }
    Ok(())
}

/// 表示更新ボタン（Python 版 handle_refresh）。
pub async fn handle_refresh(
    http: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) -> Result<(), Error> {
    let message_id = interaction.message.id.get();
    let allowed = {
        let mut cooldowns = data.assist.poll_refresh_cooldowns.lock().unwrap();
        cooldowns.try_acquire(message_id as i64, data.monotonic_now(), REFRESH_COOLDOWN)
    };
    if !allowed {
        return respond_ephemeral(http, interaction, "少し待ってから更新してください。").await;
    }
    interaction
        .create_response(http, CreateInteractionResponse::Acknowledge)
        .await?;
    let key = message_id.to_string();
    let lock = data.assist.lock_for(&key);
    let _guard = lock.lock().await;
    let Some(raw) = data.assist.polls_entries.get(&key) else {
        return followup_ephemeral(http, interaction, "この投票は見つかりません。").await;
    };
    let entry = PollEntry::from_json(&super::to_assist(&raw));
    let edited = interaction
        .channel_id
        .edit_message(
            http,
            interaction.message.id,
            EditMessage::new()
                .embed(entry_embed(&entry))
                .components(vote_components(&entry, entry.closed)),
        )
        .await;
    if edited.is_err() {
        return followup_ephemeral(http, interaction, "表示を更新できませんでした。").await;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::support::server_assist::Json as A;

    #[test]
    fn build_entry_normalizes_inputs() {
        let entry = build_entry(1, 2, 3, "作者", "", "ラーメン\nカレー\n寿司", false).unwrap();
        assert_eq!(entry.get("question"), Some(&A::Str("投票".into())));
        assert_eq!(
            entry.get("options"),
            Some(&A::Arr(vec![
                A::Str("ラーメン".into()),
                A::Str("カレー".into()),
                A::Str("寿司".into())
            ]))
        );
        assert_eq!(
            entry.get("votes"),
            Some(&A::Arr(vec![
                A::Arr(vec![]),
                A::Arr(vec![]),
                A::Arr(vec![])
            ]))
        );
        assert_eq!(entry.get("status"), Some(&A::Str("open".into())));
        assert_eq!(entry.get("multiple"), Some(&A::Bool(false)));
    }

    #[test]
    fn build_entry_rejects_too_few_options() {
        let err = build_entry(1, 2, 3, "作者", "質問", "1つだけ", false).unwrap_err();
        assert_eq!(err, "選択肢を2つ以上入力してください。");
    }

    #[test]
    fn entry_embed_data_uses_logic_texts() {
        let entry_json = build_entry(1, 2, 3, "作者", "どれ？", "A\nB", true).unwrap();
        let entry = PollEntry::from_json(&entry_json);
        let data = entry_embed_data(&entry);
        assert_eq!(data.description, "どれ？");
        assert_eq!(
            data.fields,
            vec![
                ("1. A".to_string(), "0票".to_string(), false),
                ("2. B".to_string(), "0票".to_string(), false),
            ]
        );
        assert_eq!(data.footer, "受付中 / 複数選択 / 投票者 0人 / 作成: 作者");
    }

    #[test]
    fn vote_select_spec_follows_python() {
        // 複数選択＋選択肢3つ → 最大3
        let entry_json = build_entry(1, 2, 3, "作者", "どれ？", "A\nB\nC", true).unwrap();
        let entry = PollEntry::from_json(&entry_json);
        let spec = vote_select_spec(&entry);
        assert_eq!(spec.labels, vec!["1. A", "2. B", "3. C"]);
        assert_eq!(spec.max_values, 3);
        // 1つ選択 → 最大1
        let entry_json = build_entry(1, 2, 3, "作者", "どれ？", "A\nB", false).unwrap();
        let entry = PollEntry::from_json(&entry_json);
        assert_eq!(vote_select_spec(&entry).max_values, 1);
        // コンポーネントは2行（セレクト＋ボタン行）で組まれる
        assert_eq!(vote_components(&entry, false).len(), 2);
        assert_eq!(vote_components(&entry, true).len(), 2);
        assert_eq!(panel_components().len(), 1);
    }
}
