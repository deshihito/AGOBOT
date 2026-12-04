//! ZetaModoki 配線（原本: src/core/game/zeta/entry.py + chat_ui.py +
//! custom_ui.py + store.py）。
//!
//! 登録シチュエーションは zetamodoki_custom.json に Python 版と同形式で
//! 保存する（{user_id: [entries]}）。会話状態（ペルソナ・履歴・失敗記録）は
//! Python 版どおりメモリ上のみ。
//! 生成は DeepAI Code（既定 muse-ember、env DEEPAI_ZETAMODOKI_MODEL で変更可）。
//! Python 版のストリーミング送信は非ストリーミング（全文生成後に分割送信）
//! で代替する。入力中表示（typing）も1回だけ送る。

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use poise::serenity_prelude as serenity;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use serenity::{
    AutoArchiveDuration, ButtonStyle, ChannelId, ChannelType, CreateActionRow, CreateButton,
    CreateEmbed, CreateInputText, CreateInteractionResponse, CreateInteractionResponseMessage,
    CreateMessage, CreateModal, CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption,
    CreateThread, CreateWebhook, ExecuteWebhook, InputTextStyle, Message, UserId,
};

use crate::features::game::lobby::{respond_ephemeral, start_ephemeral};
use crate::features::game::party::{modal_field, prompt_modal, respond_modal_ephemeral};
use crate::features::general::ai_client::AiFailure;
use crate::features::general::econ::{disable_components, wait_owner_action};
use crate::features::{Context, Data, Error};
use crate::logic::game::zeta::{
    clip, preset, validate_custom_fields, BotPersona, CustomEntry, CustomStore, PRESET_KEYS,
};
use crate::logic::general::ai::{obj as ai_obj, Json as AiJson};
use crate::logic::support::common::Json;
use crate::shared::json_store::{DirtyFlush, JsonStore};

const PURPLE: u32 = 0x800080;
const RED: u32 = 0xFF0000;
const WEBHOOK_NAME: &str = "ZetaModoki_Webhook";
const START_TIMEOUT: Duration = Duration::from_secs(120);
const MANAGE_TIMEOUT: Duration = Duration::from_secs(300);
const MAX_TOKENS: i64 = 6000;
const HISTORY_LIMIT: usize = 20;

/// ZetaModoki の実行時状態。
pub struct ZetaFeature {
    file: JsonStore,
    pub custom: CustomStore,
    pub personas: HashMap<u64, BotPersona>,
    pub histories: HashMap<u64, Vec<(String, String)>>,
    pub failed: HashMap<u64, (u64, String)>,
    pub delete_pending: HashMap<u64, u64>,
    pub model: String,
    rng: StdRng,
}

fn entry_to_json(entry: &CustomEntry) -> Json {
    Json::Obj(vec![
        ("id".to_string(), Json::Str(entry.id.clone())),
        ("name".to_string(), Json::Str(entry.name.clone())),
        ("persona".to_string(), Json::Str(entry.persona.clone())),
        ("situation".to_string(), Json::Str(entry.situation.clone())),
        (
            "first_message".to_string(),
            Json::Str(entry.first_message.clone()),
        ),
        ("icon_url".to_string(), Json::Str(entry.icon_url.clone())),
    ])
}

fn entry_from_json(value: &Json) -> Option<CustomEntry> {
    let text = |key: &str| match value.get(key) {
        Some(Json::Str(text)) => text.clone(),
        _ => String::new(),
    };
    let id = text("id");
    if id.is_empty() {
        return None;
    }
    Some(CustomEntry {
        id,
        name: text("name"),
        persona: text("persona"),
        situation: text("situation"),
        first_message: text("first_message"),
        icon_url: text("icon_url"),
    })
}

impl ZetaFeature {
    pub fn load_default() -> Self {
        let path = std::env::var("ZETAMODOKI_CUSTOM_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("data/zetamodoki_custom.json"));
        let model = std::env::var("DEEPAI_ZETAMODOKI_MODEL")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "muse-ember".to_string());
        Self::load_from(path, model, StdRng::from_entropy())
    }

    pub fn load_from(path: PathBuf, model: String, rng: StdRng) -> Self {
        let file = JsonStore::load_with(path, DirtyFlush::new(1, Duration::from_secs(0)));
        let mut entries: HashMap<String, Vec<CustomEntry>> = HashMap::new();
        if let Json::Obj(users) = file.state() {
            for (uid, list) in users {
                if let Json::Arr(items) = list {
                    let parsed: Vec<CustomEntry> =
                        items.iter().filter_map(entry_from_json).collect();
                    entries.insert(uid.clone(), parsed);
                }
            }
        }
        Self {
            file,
            custom: CustomStore::from_data(entries),
            personas: HashMap::new(),
            histories: HashMap::new(),
            failed: HashMap::new(),
            delete_pending: HashMap::new(),
            model,
            rng,
        }
    }

    fn sync_custom(&mut self) {
        let pairs: Vec<(String, Json)> = self
            .custom
            .data()
            .iter()
            .map(|(uid, entries)| {
                (
                    uid.clone(),
                    Json::Arr(entries.iter().map(entry_to_json).collect()),
                )
            })
            .collect();
        self.file.update(|slot| *slot = Json::Obj(pairs));
        self.file.flush();
    }

    fn new_entry_id(&mut self) -> String {
        format!("{:08x}", self.rng.gen::<u32>())
    }
}

/// ナレーション整形（Python 版 _format_narration）。
/// （）/() で囲まれた部分を `-# （...）` の薄文字行にする。
pub fn format_narration(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let (open, close) = match chars[i] {
            '（' => ('（', '）'),
            '(' => ('(', ')'),
            _ => {
                out.push(chars[i]);
                i += 1;
                continue;
            }
        };
        let mut j = i + 1;
        let mut found = None;
        while j < chars.len() {
            if chars[j] == close {
                found = Some(j);
                break;
            }
            j += 1;
        }
        match found {
            Some(end) => {
                let inner: String = chars[i + 1..end].iter().collect();
                out.push_str(&format!("\n-# {open}{inner}{close}\n"));
                i = end + 1;
            }
            None => {
                out.push(chars[i]);
                i += 1;
            }
        }
    }
    // Python 版 re.sub(r'\n+', '\n') + strip。
    let mut collapsed = String::new();
    let mut prev_newline = false;
    for c in out.chars() {
        if c == '\n' {
            if prev_newline {
                continue;
            }
            prev_newline = true;
        } else {
            prev_newline = false;
        }
        collapsed.push(c);
    }
    collapsed.trim().to_string()
}

/// 長文分割（Python 版 _split_long_message）。文境界を優先する。
pub fn split_long_message(text: &str, limit: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut chunks = Vec::new();
    let mut start = 0;
    while chars.len() - start > limit {
        let window = &chars[start..start + limit];
        let mut cut = 0usize;
        for mark in ['\n', '。', '！', '？', '!', '?'] {
            if let Some(pos) = window.iter().rposition(|c| *c == mark) {
                cut = cut.max(pos + 1);
            }
        }
        if cut < limit / 2 {
            cut = limit;
        }
        chunks.push(chars[start..start + cut].iter().collect());
        start += cut;
    }
    if start < chars.len() {
        chunks.push(chars[start..].iter().collect());
    }
    chunks
}

fn failure_text(failure: &AiFailure) -> String {
    match failure {
        AiFailure::Shown(message)
        | AiFailure::DeepAiAuth(message)
        | AiFailure::DeepAiGeneral(message) => message.clone(),
        AiFailure::Omni(_) => "OmniRush でエラーが発生しました。".to_string(),
        AiFailure::Failed => "AI の呼び出しに失敗しました。".to_string(),
    }
}

fn extract_content(data: &AiJson) -> Option<String> {
    let content = data
        .get("choices")
        .and_then(|c| c.as_arr())
        .and_then(|items| items.first())
        .and_then(|choice| choice.get("message"))
        .and_then(|message| message.get("content"))?;
    let text = match content {
        AiJson::Arr(parts) => parts
            .iter()
            .filter_map(|part| match part {
                AiJson::Obj(_) => part
                    .get("text")
                    .and_then(|t| t.as_str())
                    .map(|s| s.to_string()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n"),
        AiJson::Null => String::new(),
        AiJson::Str(text) => text.clone(),
        other => format!("{other:?}"),
    };
    let text = text.trim().to_string();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn chat_message(role: &str, content: &str) -> AiJson {
    ai_obj(vec![
        ("role", AiJson::Str(role.to_string())),
        ("content", AiJson::Str(content.to_string())),
    ])
}

/// 応答を生成する（Python 版 _generate_response）。エラー時も文を返す。
pub async fn generate_response(
    data: &Data,
    channel_id: u64,
    user_input: &str,
    requester_id: u64,
) -> String {
    let (persona, history, model) = {
        let zeta = data.zeta.lock().unwrap();
        let Some(persona) = zeta.personas.get(&channel_id).cloned() else {
            return "（エラーが発生しました: セッションが開始されていません）".to_string();
        };
        let history = zeta.histories.get(&channel_id).cloned().unwrap_or_default();
        (persona, history, zeta.model.clone())
    };
    let mut messages = vec![chat_message("system", &persona.build_system_instruction())];
    messages.push(chat_message("assistant", &persona.first_message));
    for (user, bot) in &history {
        messages.push(chat_message("user", user));
        messages.push(chat_message("assistant", bot));
    }
    messages.push(chat_message("user", user_input));
    let result = data
        .ai
        .clients
        .deepai_chat_completion(
            &model,
            &messages,
            MAX_TOKENS,
            None,
            None,
            Some(Duration::from_secs(120)),
        )
        .await;
    let reply = match result {
        Ok(payload) => extract_content(&payload),
        Err(failure) => {
            let mut zeta = data.zeta.lock().unwrap();
            zeta.failed
                .insert(channel_id, (requester_id, user_input.to_string()));
            return format!("（エラーが発生しました: {}）", failure_text(&failure));
        }
    };
    let Some(reply) = reply else {
        let mut zeta = data.zeta.lock().unwrap();
        zeta.failed
            .insert(channel_id, (requester_id, user_input.to_string()));
        return "（AIから返答がありませんでした。少し待ってからもう一度試してください。）"
            .to_string();
    };
    {
        let mut zeta = data.zeta.lock().unwrap();
        let history = zeta.histories.entry(channel_id).or_default();
        history.push((user_input.to_string(), reply.clone()));
        if history.len() > HISTORY_LIMIT {
            let excess = history.len() - HISTORY_LIMIT;
            history.drain(0..excess);
        }
        zeta.failed.remove(&channel_id);
    }
    reply
}

fn is_error_text(text: &str) -> bool {
    text.starts_with("（エラーが発生しました:")
        || text.starts_with("（AIから返答がありませんでした")
}

/// チャットボタン行（Python 版 ChatButtonView）。
fn chat_components(retry: bool, private_thread: bool) -> Vec<CreateActionRow> {
    let mut buttons = vec![CreateButton::new("zeta:reply")
        .label("返信する")
        .emoji(serenity::ReactionType::Unicode("💬".to_string()))
        .style(ButtonStyle::Primary)];
    if retry {
        buttons.push(
            CreateButton::new("zeta:retry")
                .label("再試行")
                .style(ButtonStyle::Secondary),
        );
    }
    if private_thread {
        buttons.push(
            CreateButton::new("zeta:delete")
                .label("このスレッドを削除")
                .style(ButtonStyle::Danger),
        );
    }
    vec![CreateActionRow::Buttons(buttons)]
}

async fn channel_parent_and_thread(
    http: &serenity::Context,
    channel_id: ChannelId,
) -> Option<(ChannelId, Option<ChannelId>, bool)> {
    let channel = channel_id.to_channel(http).await.ok()?;
    let guild = channel.guild()?;
    match guild.kind {
        ChannelType::PublicThread | ChannelType::PrivateThread | ChannelType::NewsThread => {
            let parent = guild.parent_id?;
            Some((
                parent,
                Some(channel_id),
                guild.kind == ChannelType::PrivateThread,
            ))
        }
        ChannelType::Text | ChannelType::News => Some((channel_id, None, false)),
        _ => None,
    }
}

async fn get_or_create_webhook(
    http: &serenity::Context,
    parent_id: ChannelId,
) -> Result<serenity::Webhook, String> {
    let webhooks = parent_id
        .webhooks(http)
        .await
        .map_err(|error| error.to_string())?;
    if let Some(found) = webhooks
        .into_iter()
        .find(|hook| hook.name.as_deref() == Some(WEBHOOK_NAME))
    {
        return Ok(found);
    }
    parent_id
        .create_webhook(http, CreateWebhook::new(WEBHOOK_NAME))
        .await
        .map_err(|error| error.to_string())
}

/// ペルソナとしてメッセージを送る（Python 版 _send_webhook_message）。
/// Webhook が使えなければ通常メッセージ＋ボタンへフォールバックする。
pub async fn send_as_persona(
    http: &serenity::Context,
    data: &Data,
    channel_id: u64,
    content: &str,
    retry: bool,
) {
    let persona = {
        let zeta = data.zeta.lock().unwrap();
        zeta.personas.get(&channel_id).cloned()
    };
    let Some(persona) = persona else { return };
    let target = ChannelId::new(channel_id);
    let resolved = channel_parent_and_thread(http, target).await;
    let parts = split_long_message(content, 1800);
    let total = parts.len();
    for (index, part) in parts.into_iter().enumerate() {
        let last = index + 1 == total;
        let components = if last {
            chat_components(
                retry,
                resolved.map(|(_, _, private)| private).unwrap_or(false),
            )
        } else {
            Vec::new()
        };
        let mut sent = false;
        if let Some((parent_id, thread_id, _)) = resolved {
            if let Ok(webhook) = get_or_create_webhook(http, parent_id).await {
                let mut builder = ExecuteWebhook::new()
                    .content(part.clone())
                    .username(persona.name.clone())
                    .avatar_url(persona.icon_url.clone())
                    .allowed_mentions(serenity::CreateAllowedMentions::new());
                if let Some(thread) = thread_id {
                    builder = builder.in_thread(thread);
                }
                if last && !components.is_empty() {
                    builder = builder.components(components.clone());
                }
                if webhook.execute(http, true, builder).await.is_ok() {
                    sent = true;
                }
            }
        }
        if !sent {
            let _ = target
                .send_message(
                    http,
                    CreateMessage::new()
                        .content(format!("**{}**: {part}", persona.name))
                        .components(components),
                )
                .await;
        }
    }
}

/// 生成して送信まで行う（Python 版 _send_streamed_response の非ストリーミング版）。
pub async fn run_generation(
    http: &serenity::Context,
    data: &Data,
    channel_id: u64,
    user_input: &str,
    requester_id: u64,
) {
    let _ = ChannelId::new(channel_id).broadcast_typing(http).await;
    let response = generate_response(data, channel_id, user_input, requester_id).await;
    let error = is_error_text(&response);
    send_as_persona(http, data, channel_id, &format_narration(&response), error).await;
}

// ---------------------------------------------------------------------------
// 会話開始（CharacterSelectView）
// ---------------------------------------------------------------------------

/// プリセットの選択肢メタデータ（chat_ui.py の CharacterSelect）。
/// プリセット1件: (id, 表示名, 説明, AI生成アイコンのヒント (名前, シード, スタイル))
type PresetOption = (
    &'static str,
    &'static str,
    &'static str,
    Option<(&'static str, u64, &'static str)>,
);

const PRESET_OPTIONS: [PresetOption; 8] = [
    (
        "luna",
        "るなち（〇〇しないと出られない部屋）",
        "条件をプレイヤーが決めるツンデレ幼馴染との閉じ込めシチュ",
        None,
    ),
    (
        "alice",
        "アリス（雨宿りの図書室）",
        "放課後の図書室で二人きりの雨宿りシチュ",
        Some(("book", 1564624329889681418, "📚")),
    ),
    (
        "emma",
        "エマ（崩壊したシェルター）",
        "アンドロイドのパートナーと過ごすサバイバルシチュ",
        None,
    ),
    (
        "yuki",
        "ユキ（雪の夜の駅）",
        "終電を逃した駅で始発を待つ、静かな夜",
        None,
    ),
    (
        "shion",
        "シオン（森の古代遺跡）",
        "見習い魔法使いと封印された遺跡を探索",
        None,
    ),
    (
        "nao",
        "ナオ（学園祭の前日）",
        "クラスメイトと学園祭の準備をする放課後",
        None,
    ),
    (
        "rei",
        "レイ（流星群の天文台）",
        "天文部員と星空を観測する山頂の夜",
        None,
    ),
    (
        "haru",
        "ハル（雨宿りの喫茶店）",
        "海辺の喫茶店で雨が止むのを待つ",
        None,
    ),
];

const PRESET_EMOJI: [&str; 8] = ["🚪", "", "🤖", "❄️", "✨", "🎨", "🌠", "☕"];

fn mode_select_embed(private_ok: bool) -> CreateEmbed {
    let mut lines = vec![
        "会話を行う場所を選んでください。".to_string(),
        String::new(),
        "**📢 公開チャンネル**".to_string(),
        "このチャンネルで会話します。他のメンバーにも見えます。".to_string(),
        String::new(),
        "**🔒 プライベートスレッド**".to_string(),
        "あなたとBotだけが見えるスレッドを作って会話します。".to_string(),
    ];
    if !private_ok {
        lines.push(String::new());
        lines.push(
            "-# ここは通常のテキストチャンネルではないため、プライベートスレッドは選べません。"
                .to_string(),
        );
    }
    CreateEmbed::new()
        .title("ZetaModoki — 会話モードの選択")
        .description(lines.join("\n"))
        .colour(PURPLE)
}

fn mode_components(private_ok: bool) -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new("zeta:start:public")
            .label("公開チャンネル")
            .emoji(serenity::ReactionType::Unicode("📢".to_string()))
            .style(ButtonStyle::Primary),
        CreateButton::new("zeta:start:private")
            .label("プライベートスレッド")
            .emoji(serenity::ReactionType::Unicode("🔒".to_string()))
            .style(ButtonStyle::Primary)
            .disabled(!private_ok),
    ])]
}

fn character_options(data: &Data, owner: u64) -> Vec<CreateSelectMenuOption> {
    let mut options = Vec::new();
    for (index, key) in PRESET_KEYS.iter().enumerate() {
        let (_, label, description, custom) = &PRESET_OPTIONS[index];
        let mut option = CreateSelectMenuOption::new(*label, *key).description(*description);
        option = match custom {
            Some((name, id, _)) => option.emoji(serenity::ReactionType::Custom {
                animated: false,
                id: serenity::EmojiId::new(*id),
                name: Some(name.to_string()),
            }),
            None => option.emoji(serenity::ReactionType::Unicode(
                PRESET_EMOJI[index].to_string(),
            )),
        };
        options.push(option);
    }
    let customs = data.zeta.lock().unwrap().custom.list(owner);
    for entry in customs {
        options.push(
            CreateSelectMenuOption::new(
                clip(&format!("{}（登録）", entry.name), 100),
                format!("custom:{}", entry.id),
            )
            .description(clip(&entry.situation, 100))
            .emoji(serenity::ReactionType::Unicode("⭐".to_string())),
        );
    }
    options
}

fn character_select_embed(mode: &str) -> CreateEmbed {
    let label = if mode == "public" {
        "公開チャンネル"
    } else {
        "プライベートスレッド"
    };
    CreateEmbed::new()
        .title("ZetaModoki — キャラクターの選択")
        .description(format!(
"会話モード: **{label}**\n会話したいキャラクターを選んでください。選ぶとすぐに開始します。"
))
        .colour(PURPLE)
}

fn character_components(data: &Data, owner: u64) -> Vec<CreateActionRow> {
    vec![
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                "zeta:start:character",
                CreateSelectMenuKind::String {
                    options: character_options(data, owner),
                },
            )
            .placeholder("会話したいキャラクターを選択してください"),
        ),
        CreateActionRow::Buttons(vec![CreateButton::new("zeta:start:back")
            .label("会話モードを選び直す")
            .style(ButtonStyle::Secondary)]),
    ]
}

/// 起点インタラクションの応答メッセージ（ephemeral パネル）を編集する。
async fn edit_origin(
    http: &serenity::Context,
    origin: &serenity::ComponentInteraction,
    embed: CreateEmbed,
    components: Vec<CreateActionRow>,
) {
    let _ = origin
        .edit_response(
            http,
            serenity::EditInteractionResponse::new()
                .embed(embed)
                .components(components),
        )
        .await;
}

/// 会話開始フロー（Python 版 ZetaModoki.start + CharacterSelectView）。
/// /general の dispatch から、起点のインタラクションを受けて開く。
pub async fn open_start(
    ctx: &Context<'_>,
    data: &Data,
    interaction: &serenity::ComponentInteraction,
    owner: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let origin_channel = interaction.channel_id;
    let private_ok = match origin_channel.to_channel(http).await {
        Ok(channel) => channel
            .guild()
            .map(|g| g.kind == ChannelType::Text)
            .unwrap_or(false),
        Err(_) => false,
    };
    let message = start_ephemeral(http, interaction, "", mode_components(private_ok)).await?;
    // start_ephemeral は本文のみのため、Embed を後付けする。
    edit_origin(
        http,
        interaction,
        mode_select_embed(private_ok),
        mode_components(private_ok),
    )
    .await;
    let mut mode: Option<String> = None;
    loop {
        let Some(action) = wait_owner_action(http, &shard, &message, owner, START_TIMEOUT).await
        else {
            disable_components(http, &message).await;
            return Ok(());
        };
        match action.data.custom_id.as_str() {
            "zeta:start:public" | "zeta:start:private" => {
                mode = Some(
                    if action.data.custom_id.ends_with("public") {
                        "public"
                    } else {
                        "private"
                    }
                    .to_string(),
                );
                action
                    .create_response(
                        http,
                        CreateInteractionResponse::UpdateMessage(
                            CreateInteractionResponseMessage::new()
                                .embed(character_select_embed(mode.as_deref().unwrap()))
                                .components(character_components(data, owner)),
                        ),
                    )
                    .await?;
            }
            "zeta:start:back" => {
                mode = None;
                action
                    .create_response(
                        http,
                        CreateInteractionResponse::UpdateMessage(
                            CreateInteractionResponseMessage::new()
                                .embed(mode_select_embed(private_ok))
                                .components(mode_components(private_ok)),
                        ),
                    )
                    .await?;
            }
            "zeta:start:character" => {
                let Some(current_mode) = mode.clone() else {
                    respond_ephemeral(http, &action, "先に会話モードを選択してください。").await?;
                    continue;
                };
                let value = match &action.data.kind {
                    serenity::ComponentInteractionDataKind::StringSelect { values } => {
                        values.first().cloned()
                    }
                    _ => None,
                };
                let Some(value) = value else { continue };
                let persona = if let Some(entry_id) = value.strip_prefix("custom:") {
                    let entry = data.zeta.lock().unwrap().custom.get(owner, entry_id);
                    match entry {
                        Some(entry) => entry.to_persona(),
                        None => {
                            respond_ephemeral(
http,
&action,
"その登録が見つかりません。削除された可能性があります。もう一度 `/general` から開始してください。",
)
.await?;
                            continue;
                        }
                    }
                } else {
                    match preset(&value) {
                        Some(persona) => persona,
                        None => continue,
                    }
                };
                start_conversation(
                    ctx,
                    data,
                    &action,
                    &message,
                    owner,
                    persona,
                    &current_mode,
                    origin_channel,
                )
                .await?;
                return Ok(());
            }
            _ => {}
        }
    }
}

/// キャラクター決定後の開始処理（CharacterSelect.callback の後半）。
#[allow(clippy::too_many_arguments)]
async fn start_conversation(
    ctx: &Context<'_>,
    data: &Data,
    action: &serenity::ComponentInteraction,
    panel_message: &Message,
    owner: u64,
    persona: BotPersona,
    mode: &str,
    origin_channel: ChannelId,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let mut target = origin_channel;
    let mut is_private_thread = false;
    if mode == "private" {
        let name = clip(&format!("{}との会話", persona.name), 100);
        let created = origin_channel
            .create_thread(
                http,
                CreateThread::new(name)
                    .kind(ChannelType::PrivateThread)
                    .invitable(false)
                    .auto_archive_duration(AutoArchiveDuration::OneDay),
            )
            .await;
        match created {
            Ok(thread) => {
                let _ = thread.id.add_thread_member(http, UserId::new(owner)).await;
                is_private_thread = true;
                target = thread.id;
            }
            Err(_) => {
                action
.create_response(
http,
CreateInteractionResponse::UpdateMessage(
CreateInteractionResponseMessage::new()
.embed(
CreateEmbed::new()
.title("プライベートスレッドを作成できませんでした")
.description("Botに「プライベートスレッドの作成」「スレッドの管理」権限があるか確認してください。")
.colour(RED),
)
.components(Vec::new()),
),
)
.await?;
                return Ok(());
            }
        }
    }
    let target_id = target.get();
    {
        let mut zeta = data.zeta.lock().unwrap();
        zeta.personas.insert(target_id, persona.clone());
        zeta.histories.insert(target_id, Vec::new());
        zeta.failed.remove(&target_id);
    }
    let mode_text = if is_private_thread {
        "プライベートスレッド"
    } else {
        "公開チャンネル"
    };
    action
        .create_response(
            http,
            CreateInteractionResponse::UpdateMessage(
                CreateInteractionResponseMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .title(format!("【{}】で会話を開始します", persona.name))
                            .description(format!("会話先: <#{}>（{mode_text}）", target_id))
                            .colour(PURPLE),
                    )
                    .components(Vec::new()),
            ),
        )
        .await?;
    let _ = panel_message;
    let _ = target
        .send_message(
            http,
            CreateMessage::new().embed(
                CreateEmbed::new()
                    .title(format!("【{}】との会話を開始しました！", persona.name))
                    .description(format!(
"**シチュエーション:**\n{}\n\n-# 下の「返信する」ボタンから入力して対話を進めてください",
persona.situation
))
                    .colour(PURPLE),
            ),
        )
        .await;
    let first = format_narration(&persona.first_message);
    send_as_persona(http, data, target_id, &first, false).await;
    Ok(())
}

// ---------------------------------------------------------------------------
// 登録・管理（custom_ui.py）
// ---------------------------------------------------------------------------

fn custom_modal(custom_id: &str, title: &str, entry: Option<&CustomEntry>) -> CreateModal {
    let field = |id: &str,
                 label: &str,
                 style: InputTextStyle,
                 placeholder: &str,
                 max: u16,
                 required: bool,
                 default: Option<String>| {
        let mut input = CreateInputText::new(style, label, id)
            .placeholder(placeholder)
            .max_length(max)
            .required(required);
        if let Some(default) = default {
            if !default.is_empty() {
                input = input.value(default);
            }
        }
        CreateActionRow::InputText(input)
    };
    let get = |key: &str| {
        entry.map(|e| match key {
            "name" => e.name.clone(),
            "persona" => e.persona.clone(),
            "situation" => e.situation.clone(),
            "first_message" => e.first_message.clone(),
            _ => e.icon_url.clone(),
        })
    };
    CreateModal::new(custom_id, title).components(vec![
        field(
            "name",
            "キャラクター名",
            InputTextStyle::Short,
            "例: ミオ",
            32,
            true,
            get("name"),
        ),
        field(
            "persona",
            "ペルソナ（性格・背景・口調）",
            InputTextStyle::Paragraph,
            "例: 世話焼きな幼馴染。一人称は「わたし」。素直になれず…",
            1000,
            true,
            get("persona"),
        ),
        field(
            "situation",
            "シチュエーション（現在の状況）",
            InputTextStyle::Paragraph,
            "例: 夏祭りの帰り道、二人で人気のない神社の石段に座っている。",
            1000,
            true,
            get("situation"),
        ),
        field(
            "first_message",
            "最初のセリフ",
            InputTextStyle::Paragraph,
            "例: （浴衣の袖をいじりながら）「……ねぇ、もう少しだけ、ここにいてもいい？」",
            1000,
            true,
            get("first_message"),
        ),
        field(
            "icon_url",
            "アイコン画像URL（任意）",
            InputTextStyle::Short,
            "https://… 空欄ならデフォルト画像",
            500,
            false,
            get("icon_url"),
        ),
    ])
}

/// モーダル送信値の検証（validate_custom_fields）。
fn modal_fields(
    submit: &serenity::ModalInteraction,
) -> Result<crate::logic::game::zeta::CustomFields, String> {
    validate_custom_fields(
        &modal_field(submit, "name"),
        &modal_field(submit, "persona"),
        &modal_field(submit, "situation"),
        &modal_field(submit, "first_message"),
        &modal_field(submit, "icon_url"),
    )
}

/// 新規登録フォームを開く（Python 版 ZetaModoki.register）。
pub async fn open_register(
    ctx: &Context<'_>,
    data: &Data,
    interaction: &serenity::ComponentInteraction,
    owner: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let over_limit = {
        let zeta = data.zeta.lock().unwrap();
        zeta.custom.list(owner).len() >= crate::logic::game::zeta::MAX_CUSTOM_PER_USER
    };
    if over_limit {
        respond_ephemeral(
            http,
            interaction,
            &format!(
                "登録できるのは1人{}個までです。「登録を管理」から不要な登録を削除してください。",
                crate::logic::game::zeta::MAX_CUSTOM_PER_USER
            ),
        )
        .await?;
        return Ok(());
    }
    let modal = custom_modal("zeta:register_modal", "シチュエーションを登録", None);
    let Some(submit) = prompt_modal(
        http,
        &shard,
        interaction,
        modal,
        "zeta:register_modal",
        owner,
        300,
    )
    .await
    else {
        return Ok(());
    };
    let fields = match modal_fields(&submit) {
        Ok(fields) => fields,
        Err(error) => {
            respond_modal_ephemeral(http, &submit, &error).await?;
            return Ok(());
        }
    };
    let saved = {
        let mut zeta = data.zeta.lock().unwrap();
        let id = zeta.new_entry_id();
        let result = zeta.custom.add(owner, fields, id);
        if result.is_ok() {
            zeta.sync_custom();
        }
        result
    };
    match saved {
        Ok(entry) => {
            respond_modal_ephemeral(
                http,
                &submit,
                &format!(
                    "「{}」を登録しました。`ZetaModoki` の「会話を開始」から選べます。",
                    entry.name
                ),
            )
            .await?;
        }
        Err(error) => {
            respond_modal_ephemeral(http, &submit, &error).await?;
        }
    }
    Ok(())
}

fn manage_embed(
    data: &Data,
    owner: u64,
    selected_id: Option<&str>,
    notice: Option<&str>,
) -> CreateEmbed {
    let entries = data.zeta.lock().unwrap().custom.list(owner);
    let mut lines: Vec<String> = Vec::new();
    if let Some(notice) = notice {
        lines.push(format!(
            "{} {notice}",
            crate::logic::support::emojis::SUCCESS
        ));
        lines.push(String::new());
    }
    if entries.is_empty() {
        lines.push(
            "まだ登録がありません。「新規登録」からキャラクターとシチュエーションを作成できます。"
                .to_string(),
        );
    }
    for entry in &entries {
        let mark = if Some(entry.id.as_str()) == selected_id {
            "▶ "
        } else {
            ""
        };
        lines.push(format!("**{mark}{}**", clip(&entry.name, 60)));
        lines.push(clip(&format!("状況: {}", entry.situation), 300));
        lines.push(String::new());
    }
    lines.push(
        "-# 登録したシチュエーションは、あなたの「会話を開始」の選択肢に追加されます。".to_string(),
    );
    CreateEmbed::new()
        .title(format!(
            "登録済みシチュエーション（{}/{}）",
            entries.len(),
            crate::logic::game::zeta::MAX_CUSTOM_PER_USER
        ))
        .description(lines.join("\n"))
        .colour(PURPLE)
}

fn manage_components(data: &Data, owner: u64, selected_id: Option<&str>) -> Vec<CreateActionRow> {
    let entries = data.zeta.lock().unwrap().custom.list(owner);
    let mut rows = Vec::new();
    if !entries.is_empty() {
        let options: Vec<CreateSelectMenuOption> = entries
            .iter()
            .map(|entry| {
                CreateSelectMenuOption::new(clip(&entry.name, 100), entry.id.clone())
                    .description(clip(&entry.situation, 100))
                    .emoji(serenity::ReactionType::Unicode("⭐".to_string()))
                    .default_selection(Some(entry.id.as_str()) == selected_id)
            })
            .collect();
        rows.push(CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                "zeta:manage:select",
                CreateSelectMenuKind::String { options },
            )
            .placeholder("編集・削除する登録を選択"),
        ));
    }
    let full = entries.len() >= crate::logic::game::zeta::MAX_CUSTOM_PER_USER;
    rows.push(CreateActionRow::Buttons(vec![
        CreateButton::new("zeta:manage:register")
            .label("新規登録")
            .style(ButtonStyle::Success)
            .disabled(full),
        CreateButton::new("zeta:manage:edit")
            .label("編集")
            .style(ButtonStyle::Primary)
            .disabled(selected_id.is_none()),
        CreateButton::new("zeta:manage:delete")
            .label("削除")
            .style(ButtonStyle::Danger)
            .disabled(selected_id.is_none()),
    ]));
    rows
}

/// 登録管理画面（Python 版 ZetaModoki.manage + CustomManageView）。
pub async fn open_manage(
    ctx: &Context<'_>,
    data: &Data,
    interaction: &serenity::ComponentInteraction,
    owner: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let mut selected_id: Option<String> = data
        .zeta
        .lock()
        .unwrap()
        .custom
        .list(owner)
        .first()
        .map(|entry| entry.id.clone());
    let mut notice: Option<String> = None;
    let message = start_ephemeral(
        http,
        interaction,
        "",
        manage_components(data, owner, selected_id.as_deref()),
    )
    .await?;
    edit_origin(
        http,
        interaction,
        manage_embed(data, owner, selected_id.as_deref(), notice.as_deref()),
        manage_components(data, owner, selected_id.as_deref()),
    )
    .await;
    loop {
        let Some(action) = wait_owner_action(http, &shard, &message, owner, MANAGE_TIMEOUT).await
        else {
            disable_components(http, &message).await;
            return Ok(());
        };
        match action.data.custom_id.as_str() {
            "zeta:manage:select" => {
                if let serenity::ComponentInteractionDataKind::StringSelect { values } =
                    &action.data.kind
                {
                    selected_id = values.first().cloned();
                }
                action
                    .create_response(
                        http,
                        CreateInteractionResponse::UpdateMessage(
                            CreateInteractionResponseMessage::new()
                                .embed(manage_embed(
                                    data,
                                    owner,
                                    selected_id.as_deref(),
                                    notice.as_deref(),
                                ))
                                .components(manage_components(data, owner, selected_id.as_deref())),
                        ),
                    )
                    .await?;
            }
            "zeta:manage:register" | "zeta:manage:edit" => {
                let editing = action.data.custom_id == "zeta:manage:edit";
                let entry = if editing {
                    let zeta = data.zeta.lock().unwrap();
                    selected_id
                        .as_ref()
                        .and_then(|id| zeta.custom.get(owner, id))
                } else {
                    None
                };
                if editing && entry.is_none() {
                    respond_ephemeral(http, &action, "編集する登録を選択してください。").await?;
                    continue;
                }
                if !editing {
                    let over_limit = {
                        let zeta = data.zeta.lock().unwrap();
                        zeta.custom.list(owner).len()
                            >= crate::logic::game::zeta::MAX_CUSTOM_PER_USER
                    };
                    if over_limit {
                        respond_ephemeral(
                            http,
                            &action,
                            &format!(
                                "登録できるのは1人{}個までです。",
                                crate::logic::game::zeta::MAX_CUSTOM_PER_USER
                            ),
                        )
                        .await?;
                        continue;
                    }
                }
                let modal_id = if editing {
                    "zeta:manage:edit_modal"
                } else {
                    "zeta:manage:register_modal"
                };
                let title = if editing {
                    "シチュエーションを編集"
                } else {
                    "シチュエーションを登録"
                };
                let modal = custom_modal(modal_id, title, entry.as_ref());
                let Some(submit) =
                    prompt_modal(http, &shard, &action, modal, modal_id, owner, 300).await
                else {
                    continue;
                };
                let fields = match modal_fields(&submit) {
                    Ok(fields) => fields,
                    Err(error) => {
                        respond_modal_ephemeral(http, &submit, &error).await?;
                        continue;
                    }
                };
                let saved = {
                    let mut zeta = data.zeta.lock().unwrap();
                    let result = if editing {
                        zeta.custom
                            .update(owner, selected_id.as_deref().unwrap_or(""), fields)
                    } else {
                        let id = zeta.new_entry_id();
                        zeta.custom.add(owner, fields, id)
                    };
                    if result.is_ok() {
                        zeta.sync_custom();
                    }
                    result
                };
                match saved {
                    Ok(entry) => {
                        selected_id = Some(entry.id.clone());
                        notice = Some(format!(
                            "「{}」を{}しました。",
                            entry.name,
                            if editing { "更新" } else { "登録" }
                        ));
                        respond_modal_ephemeral(http, &submit, notice.as_deref().unwrap()).await?;
                    }
                    Err(error) => {
                        respond_modal_ephemeral(http, &submit, &error).await?;
                        continue;
                    }
                }
                edit_origin(
                    http,
                    interaction,
                    manage_embed(data, owner, selected_id.as_deref(), notice.as_deref()),
                    manage_components(data, owner, selected_id.as_deref()),
                )
                .await;
            }
            "zeta:manage:delete" => {
                let entry = {
                    let zeta = data.zeta.lock().unwrap();
                    selected_id
                        .as_ref()
                        .and_then(|id| zeta.custom.get(owner, id))
                };
                let Some(entry) = entry else {
                    respond_ephemeral(http, &action, "削除する登録を選択してください。").await?;
                    continue;
                };
                action
                    .create_response(
                        http,
                        CreateInteractionResponse::UpdateMessage(
                            CreateInteractionResponseMessage::new()
                                .embed(
                                    CreateEmbed::new()
                                        .title("登録の削除")
                                        .description(format!(
                                            "「{}」を削除しますか？この操作は取り消せません。",
                                            entry.name
                                        ))
                                        .colour(RED),
                                )
                                .components(vec![CreateActionRow::Buttons(vec![
                                    CreateButton::new("zeta:manage:delete_confirm")
                                        .label("削除する")
                                        .style(ButtonStyle::Danger),
                                    CreateButton::new("zeta:manage:delete_cancel")
                                        .label("キャンセル")
                                        .style(ButtonStyle::Secondary),
                                ])]),
                        ),
                    )
                    .await?;
            }
            "zeta:manage:delete_confirm" | "zeta:manage:delete_cancel" => {
                if action.data.custom_id == "zeta:manage:delete_confirm" {
                    if let Some(id) = selected_id.clone() {
                        let removed = {
                            let mut zeta = data.zeta.lock().unwrap();
                            let result = zeta.custom.delete(owner, &id);
                            if result.is_ok() {
                                zeta.sync_custom();
                            }
                            result
                        };
                        notice = Some(match removed {
                            Ok(entry) => format!("「{}」を削除しました。", entry.name),
                            Err(error) => error,
                        });
                        selected_id = data
                            .zeta
                            .lock()
                            .unwrap()
                            .custom
                            .list(owner)
                            .first()
                            .map(|entry| entry.id.clone());
                    }
                }
                action
                    .create_response(
                        http,
                        CreateInteractionResponse::UpdateMessage(
                            CreateInteractionResponseMessage::new()
                                .embed(manage_embed(
                                    data,
                                    owner,
                                    selected_id.as_deref(),
                                    notice.as_deref(),
                                ))
                                .components(manage_components(data, owner, selected_id.as_deref())),
                        ),
                    )
                    .await?;
            }
            _ => {}
        }
    }
}

/// 会話履歴リセット（Python 版 ZetaModoki.reset）。
pub async fn do_reset(
    http: &serenity::Context,
    data: &Data,
    interaction: &serenity::ComponentInteraction,
) -> Result<(), Error> {
    let channel_id = interaction.channel_id.get();
    let had = {
        let mut zeta = data.zeta.lock().unwrap();
        match zeta.histories.entry(channel_id) {
            std::collections::hash_map::Entry::Occupied(mut entry) => {
                entry.insert(Vec::new());
                zeta.failed.remove(&channel_id);
                true
            }
            std::collections::hash_map::Entry::Vacant(_) => false,
        }
    };
    respond_ephemeral(
        http,
        interaction,
        if had {
            "このチャンネルの会話履歴をリセットしました。"
        } else {
            "リセットする会話履歴がありません。"
        },
    )
    .await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// 永続ボタン・モーダル（main.rs ルーティング）
// ---------------------------------------------------------------------------

/// チャットボタン（zeta:reply / zeta:retry / zeta:delete*）を main.rs から受ける。
pub async fn handle_component(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &serenity::ComponentInteraction,
) -> Result<(), Error> {
    let channel_id = interaction.channel_id.get();
    match interaction.data.custom_id.as_str() {
        "zeta:reply" => {
            let has_persona = data.zeta.lock().unwrap().personas.contains_key(&channel_id);
            if !has_persona {
                respond_ephemeral(
ctx,
interaction,
"このチャンネルではセッションが開始されていません。`/general` の「ZetaModoki」から会話を開始してください。",
)
.await?;
                return Ok(());
            }
            let modal =
                CreateModal::new("zeta:response_modal", "メッセージを入力").components(vec![
                    CreateActionRow::InputText(
                        CreateInputText::new(
                            InputTextStyle::Paragraph,
                            "発言や行動を入力してください",
                            "input",
                        )
                        .placeholder("例: 『手をつなぎ続けないと出られない』って書いてあるよ")
                        .max_length(500)
                        .required(true),
                    ),
                ]);
            interaction
                .create_response(ctx, CreateInteractionResponse::Modal(modal))
                .await?;
        }
        "zeta:retry" => {
            let failed = data.zeta.lock().unwrap().failed.get(&channel_id).cloned();
            let Some((failed_user, input)) = failed else {
                respond_ephemeral(
                    ctx,
                    interaction,
                    "再試行できる失敗した発言が見つかりません。",
                )
                .await?;
                return Ok(());
            };
            if failed_user != interaction.user.id.get() {
                respond_ephemeral(
                    ctx,
                    interaction,
                    "この発言を送信したユーザーだけが再試行できます。",
                )
                .await?;
                return Ok(());
            }
            let private_thread = matches!(
                channel_parent_and_thread(ctx, interaction.channel_id).await,
                Some((_, Some(_), true))
            );
            interaction
                .create_response(
                    ctx,
                    CreateInteractionResponse::UpdateMessage(
                        CreateInteractionResponseMessage::new()
                            .components(chat_components(false, private_thread)),
                    ),
                )
                .await?;
            run_generation(ctx, data, channel_id, &input, interaction.user.id.get()).await;
        }
        "zeta:delete" => {
            let is_private_thread = match interaction.channel_id.to_channel(ctx).await {
                Ok(channel) => channel
                    .guild()
                    .map(|g| g.kind == ChannelType::PrivateThread)
                    .unwrap_or(false),
                Err(_) => false,
            };
            if !is_private_thread {
                respond_ephemeral(
                    ctx,
                    interaction,
                    "このボタンはプライベートスレッド内でのみ使えます。",
                )
                .await?;
                return Ok(());
            }
            data.zeta
                .lock()
                .unwrap()
                .delete_pending
                .insert(channel_id, interaction.user.id.get());
            interaction
.create_response(
ctx,
CreateInteractionResponse::Message(
CreateInteractionResponseMessage::new()
.embed(
CreateEmbed::new()
.title("プライベートスレッドの削除")
.description("このプライベートスレッドと会話履歴を削除しますか？この操作は取り消せません。")
.colour(RED),
)
.components(vec![CreateActionRow::Buttons(vec![
CreateButton::new("zeta:delete_confirm")
.label("削除する")
.style(ButtonStyle::Danger),
CreateButton::new("zeta:delete_cancel")
.label("キャンセル")
.style(ButtonStyle::Secondary),
])])
.ephemeral(true),
),
)
.await?;
        }
        "zeta:delete_confirm" => {
            let requester = data
                .zeta
                .lock()
                .unwrap()
                .delete_pending
                .get(&channel_id)
                .copied();
            if requester != Some(interaction.user.id.get()) {
                respond_ephemeral(
                    ctx,
                    interaction,
                    "削除を確認したユーザーだけが操作できます。",
                )
                .await?;
                return Ok(());
            }
            interaction
                .create_response(
                    ctx,
                    CreateInteractionResponse::Defer(
                        CreateInteractionResponseMessage::new().ephemeral(true),
                    ),
                )
                .await?;
            match interaction.channel_id.delete(ctx).await {
                Ok(_) => {
                    {
                        let mut zeta = data.zeta.lock().unwrap();
                        zeta.personas.remove(&channel_id);
                        zeta.histories.remove(&channel_id);
                        zeta.failed.remove(&channel_id);
                        zeta.delete_pending.remove(&channel_id);
                    }
                    let _ = interaction
                        .create_followup(
                            ctx,
                            serenity::CreateInteractionResponseFollowup::new()
                                .embed(
                                    CreateEmbed::new()
                                        .title("プライベートスレッドを削除しました")
                                        .colour(PURPLE),
                                )
                                .ephemeral(true),
                        )
                        .await;
                }
                Err(_) => {
                    let _ = interaction
                        .create_followup(
                            ctx,
                            serenity::CreateInteractionResponseFollowup::new()
                                .embed(
                                    CreateEmbed::new()
                                        .title("スレッドを削除できませんでした")
                                        .description("Botのスレッド管理権限を確認してください。")
                                        .colour(RED),
                                )
                                .ephemeral(true),
                        )
                        .await;
                }
            }
        }
        "zeta:delete_cancel" => {
            let requester = data
                .zeta
                .lock()
                .unwrap()
                .delete_pending
                .get(&channel_id)
                .copied();
            if requester != Some(interaction.user.id.get()) {
                respond_ephemeral(
                    ctx,
                    interaction,
                    "削除を確認したユーザーだけが操作できます。",
                )
                .await?;
                return Ok(());
            }
            interaction
                .create_response(
                    ctx,
                    CreateInteractionResponse::UpdateMessage(
                        CreateInteractionResponseMessage::new()
                            .embed(
                                CreateEmbed::new()
                                    .title("削除をキャンセルしました")
                                    .colour(PURPLE),
                            )
                            .components(Vec::new()),
                    ),
                )
                .await?;
        }
        _ => {}
    }
    Ok(())
}

/// 返信モーダル（zeta:response_modal）を main.rs から受ける。
pub async fn handle_modal(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &serenity::ModalInteraction,
) -> Result<(), Error> {
    if interaction.data.custom_id != "zeta:response_modal" {
        return Ok(());
    }
    let channel_id = interaction.channel_id.get();
    let user_text = modal_field(interaction, "input").trim().to_string();
    interaction
        .create_response(
            ctx,
            CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
        )
        .await?;
    if user_text.is_empty() {
        return Ok(());
    }
    let display_name = interaction
        .member
        .as_ref()
        .and_then(|member| member.nick.clone())
        .unwrap_or_else(|| interaction.user.name.clone());
    let _ = interaction
        .channel_id
        .send_message(
            ctx,
            CreateMessage::new().content(format!("**{display_name}**: {user_text}")),
        )
        .await;
    run_generation(ctx, data, channel_id, &user_text, interaction.user.id.get()).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narration_formatting() {
        assert_eq!(
            format_narration("（照れながら）「うん」"),
            "-# （照れながら）\n「うん」"
        );
        assert_eq!(format_narration("普通の文"), "普通の文");
        assert_eq!(format_narration("a (test) b"), "a \n-# (test)\n b");
    }

    #[test]
    fn split_long_message_respects_limit() {
        let text = "あ".repeat(2000);
        let parts = split_long_message(&text, 1800);
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0].chars().count(), 1800);
        assert_eq!(parts[1].chars().count(), 200);
        let sentence = "。".repeat(100);
        let parts = split_long_message(&sentence, 50);
        assert!(parts.iter().all(|p| p.chars().count() <= 50));
    }

    #[test]
    fn zeta_custom_roundtrip() {
        let path =
            std::env::temp_dir().join(format!("agobot-zeta-test-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut feature = ZetaFeature::load_from(
            path.clone(),
            "muse-ember".to_string(),
            StdRng::seed_from_u64(2),
        );
        let fields = validate_custom_fields("ミオ", "性格", "状況", "最初のセリフ", "").unwrap();
        feature
            .custom
            .add(42, fields, "abcd1234".to_string())
            .unwrap();
        feature.sync_custom();
        let reloaded = ZetaFeature::load_from(
            path.clone(),
            "muse-ember".to_string(),
            StdRng::seed_from_u64(2),
        );
        let entries = reloaded.custom.list(42);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "ミオ");
        let _ = std::fs::remove_file(&path);
    }
}
