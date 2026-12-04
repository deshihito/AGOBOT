//! 音声トリガーの Discord 配線。
//! 元: core/vc/trigger.py（VoiceTriggerCog /
//!     VoiceTriggerRegisterView / VoiceTriggerManageView）
//!
//! 登録: チャンネルの直近メッセージから音声添付を選び、単語を入力すると
//! ffmpeg で 5 秒・24kHz モノラル WAV に変換して保存する。
//! 再生: メッセージに登録単語が含まれ、Bot が VC 接続中ならその WAV を
//! ライブ再生する（main.rs の Message フックから呼ばれる）。
//!
//! 既知の差分:
//! - Python 版は EnCodec（6kbps）で圧縮保存する。Rust 版に EnCodec は
//!   無いため WAV のまま保存する。meta.json の形式は Python 版と同じで、
//!   `ecdc` フィールドには WAV のパスが入る（Python 版の .ecdc ファイルは
//!   Rust 版では再生できない）。
//! - Python 版は共有ミキサーへ "trigger" ソースとして重ねる。Rust 版は
//!   Songbird の通常トラックとして再生する（音楽再生中はキューの都合で
//!   重ならない場合がある）。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::{
    CreateActionRow, CreateEmbed, CreateInputText, CreateModal, CreateSelectMenu,
    CreateSelectMenuKind, CreateSelectMenuOption, InputTextStyle,
};
use songbird::input::File as SongbirdFile;

use crate::features::{Context, Data, Error};
use crate::logic::vc::trigger::{
    is_audio_attachment, match_trigger, parse_pick_value, pick_value, size_kb, validate_word,
};

/// 登録メタ（meta.json の 1 件分。形式は Python 版と同一）。
#[derive(Debug, Clone)]
pub struct TriggerMeta {
    pub file: String,
    pub registered_by: u64,
    pub registered_at: f64,
}

/// トリガーの保存先ディレクトリ（元: VOICE_TRIGGER_DIR）。
pub fn trigger_dir() -> PathBuf {
    std::env::var("VOICE_TRIGGER_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("data/voice_triggers"))
}

/// ギルドごとのトリガー表（遅延ロード）。
pub struct TriggerStore {
    map: Mutex<HashMap<u64, HashMap<String, TriggerMeta>>>,
    loaded: Mutex<bool>,
}

impl TriggerStore {
    pub fn new() -> Self {
        Self {
            map: Mutex::new(HashMap::new()),
            loaded: Mutex::new(false),
        }
    }

    /// ディスクから読み込む（初回だけ。元: VoiceTriggerCog._load）。
    fn ensure_loaded(&self) {
        let mut loaded = self.loaded.lock().unwrap();
        if *loaded {
            return;
        }
        *loaded = true;
        let dir = trigger_dir();
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return;
        };
        let mut map = self.map.lock().unwrap();
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let Ok(guild_id) = entry.file_name().to_string_lossy().parse::<u64>() else {
                continue;
            };
            let meta_path = path.join("meta.json");
            let Ok(text) = std::fs::read_to_string(&meta_path) else {
                continue;
            };
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
                continue;
            };
            let mut triggers = HashMap::new();
            if let Some(obj) = value.as_object() {
                for (word, meta) in obj {
                    let file = meta
                        .get("ecdc")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string();
                    if file.is_empty() {
                        continue;
                    }
                    triggers.insert(
                        word.clone(),
                        TriggerMeta {
                            file,
                            registered_by: meta
                                .get("registered_by")
                                .and_then(|v| v.as_u64())
                                .unwrap_or(0),
                            registered_at: meta
                                .get("registered_at")
                                .and_then(|v| v.as_f64())
                                .unwrap_or(0.0),
                        },
                    );
                }
            }
            map.insert(guild_id, triggers);
        }
    }

    /// ギルドの単語一覧（登録順は保証しない）。
    pub fn words(&self, guild_id: u64) -> Vec<String> {
        self.ensure_loaded();
        self.map
            .lock()
            .unwrap()
            .get(&guild_id)
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default()
    }

    /// ギルドのトリガー表のコピー。
    pub fn triggers(&self, guild_id: u64) -> HashMap<String, TriggerMeta> {
        self.ensure_loaded();
        self.map
            .lock()
            .unwrap()
            .get(&guild_id)
            .cloned()
            .unwrap_or_default()
    }

    fn insert(&self, guild_id: u64, word: &str, meta: TriggerMeta) {
        self.ensure_loaded();
        self.map
            .lock()
            .unwrap()
            .entry(guild_id)
            .or_default()
            .insert(word.to_string(), meta);
        self.save(guild_id);
    }

    fn remove(&self, guild_id: u64, word: &str) -> Option<TriggerMeta> {
        self.ensure_loaded();
        let removed = self
            .map
            .lock()
            .unwrap()
            .get_mut(&guild_id)
            .and_then(|m| m.remove(word));
        if removed.is_some() {
            self.save(guild_id);
        }
        removed
    }

    /// meta.json を原子的に書き出す（元: _save）。
    fn save(&self, guild_id: u64) {
        let dir = trigger_dir().join(guild_id.to_string());
        if std::fs::create_dir_all(&dir).is_err() {
            return;
        }
        let map = self.map.lock().unwrap();
        let mut obj = serde_json::Map::new();
        if let Some(triggers) = map.get(&guild_id) {
            for (word, meta) in triggers {
                obj.insert(
                    word.clone(),
                    serde_json::json!({
                        "ecdc": meta.file,
                        "registered_by": meta.registered_by,
                        "registered_at": meta.registered_at,
                    }),
                );
            }
        }
        let path = dir.join("meta.json");
        let tmp = dir.join("meta.json.tmp");
        if std::fs::write(&tmp, serde_json::Value::Object(obj).to_string()).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
}

impl Default for TriggerStore {
    fn default() -> Self {
        Self::new()
    }
}

/// 音声添付をダウンロードし、ffmpeg で WAV 化して登録する
/// （元: VoiceTriggerCog.register）。
#[allow(clippy::too_many_arguments)]
pub async fn register(
    data: &Data,
    guild_id: u64,
    raw_word: &str,
    attachment_url: &str,
    attachment_id: u64,
    filename: &str,
    user_id: u64,
    now: f64,
) -> Result<String, String> {
    let store = &data.vc.triggers;
    let existing = store.triggers(guild_id);
    let is_new = !existing.contains_key(raw_word.trim());
    let word = validate_word(raw_word, existing.len(), is_new)?;
    let dir = trigger_dir().join(guild_id.to_string());
    std::fs::create_dir_all(&dir).map_err(|e| format!("登録処理に失敗しました: {e}"))?;
    let src = dir.join(format!("tmp_{attachment_id}_{filename}"));
    let wav_tmp = dir.join(format!("tmp_{attachment_id}.wav"));
    let dest = dir.join(format!("{word}.wav"));

    let result = async {
        let bytes = reqwest::Client::new()
            .get(attachment_url)
            .send()
            .await
            .map_err(|e| format!("登録処理に失敗しました: {e}"))?
            .bytes()
            .await
            .map_err(|e| format!("登録処理に失敗しました: {e}"))?;
        std::fs::write(&src, &bytes).map_err(|e| format!("登録処理に失敗しました: {e}"))?;
        convert_to_wav(&src, &wav_tmp).await?;
        std::fs::rename(&wav_tmp, &dest).map_err(|e| format!("登録処理に失敗しました: {e}"))?;
        Ok::<(), String>(())
    }
    .await;
    let _ = std::fs::remove_file(&src);
    let _ = std::fs::remove_file(&wav_tmp);
    result?;

    store.insert(
        guild_id,
        &word,
        TriggerMeta {
            file: dest.to_string_lossy().to_string(),
            registered_by: user_id,
            registered_at: now,
        },
    );
    Ok(format!("「{word}」を登録しました。"))
}

/// ffmpeg で 5 秒・24kHz モノラル WAV へ変換する（元: _trim_to_wav）。
async fn convert_to_wav(src: &Path, dst: &Path) -> Result<(), String> {
    let output = tokio::process::Command::new("ffmpeg")
        .args([
            "-y",
            "-i",
            &src.to_string_lossy(),
            "-t",
            "5",
            "-ar",
            "24000",
            "-ac",
            "1",
            "-f",
            "wav",
            &dst.to_string_lossy(),
        ])
        .output()
        .await
        .map_err(|e| format!("登録処理に失敗しました: {e}"))?;
    if !output.status.success() {
        return Err("音声の変換に失敗しました。対応形式か確認してください。".to_string());
    }
    Ok(())
}

/// 登録解除（元: unregister）。
pub fn unregister(data: &Data, guild_id: u64, word: &str) -> Result<String, String> {
    let removed = data.vc.triggers.remove(guild_id, word);
    match removed {
        Some(meta) => {
            let _ = std::fs::remove_file(&meta.file);
            Ok(format!("「{word}」の登録を解除しました。"))
        }
        None => Err("その単語は登録されていません。".to_string()),
    }
}

/// メッセージ監視（元: on_message）。main.rs の Message フックから呼ばれる。
pub async fn handle_message(ctx: &serenity::Context, msg: &serenity::Message, data: &Data) {
    if msg.author.bot {
        return;
    }
    let Some(guild_id) = msg.guild_id else {
        return;
    };
    let triggers = data.vc.triggers.triggers(guild_id.get());
    if triggers.is_empty() {
        return;
    }
    let words: Vec<&str> = triggers.keys().map(|w| w.as_str()).collect();
    let Some(word) = match_trigger(&words, &msg.content) else {
        return;
    };
    let Some(meta) = triggers.get(word) else {
        return;
    };
    // Bot が VC に接続中のときだけ再生する（Python 版 _play と同じ）。
    let Some(manager) = super::songbird(ctx).await else {
        return;
    };
    let Some(call) = manager.get(guild_id) else {
        return;
    };
    let connected = {
        let handler = call.lock().await;
        handler.current_channel().is_some()
    };
    if !connected {
        return;
    }
    let input = SongbirdFile::new(meta.file.clone());
    let mut handler = call.lock().await;
    handler.play_input(input.into());
}

// ---------------------------------------------------------------- パネル

/// 一覧・削除パネル（元: VoiceTriggerManageView）。
pub async fn open_panel(ctx: Context<'_>) -> Result<(), Error> {
    use poise::futures_util::StreamExt;
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let triggers = ctx.data().vc.triggers.triggers(guild_id.get());
    if triggers.is_empty() {
        ctx.send(
            poise::CreateReply::default()
                .content("音声トリガーはまだ登録されていません。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let mut words: Vec<&String> = triggers.keys().collect();
    words.sort();
    let description = words
        .iter()
        .map(|w| format!("- 「{w}」"))
        .collect::<Vec<_>>()
        .join("\n");
    let delete_menu = CreateSelectMenu::new(
        "trigger:delete",
        CreateSelectMenuKind::String {
            options: words
                .iter()
                .map(|w| CreateSelectMenuOption::new(format!("「{w}」を削除"), w.as_str()))
                .collect(),
        },
    )
    .placeholder("削除する単語を選んでください");
    let reply = ctx
        .send(
            poise::CreateReply::default()
                .embed(
                    CreateEmbed::new()
                        .title("🔊 音声トリガー一覧")
                        .description(description),
                )
                .components(vec![CreateActionRow::SelectMenu(delete_menu)])
                .ephemeral(true),
        )
        .await?;
    let message = reply.into_message().await?;
    let shard = ctx.serenity_context().shard.clone();
    let mut stream = Box::pin(
        message
            .await_component_interactions(&shard)
            .author_id(ctx.author().id)
            .timeout(Duration::from_secs(300))
            .stream(),
    );
    if let Some(interaction) = stream.next().await {
        let _ = interaction
            .create_response(
                ctx.serenity_context(),
                serenity::CreateInteractionResponse::Acknowledge,
            )
            .await;
        if let serenity::ComponentInteractionDataKind::StringSelect { values } =
            &interaction.data.kind
        {
            if let Some(word) = values.first() {
                let message = match unregister(ctx.data(), guild_id.get(), word) {
                    Ok(message) => message,
                    Err(message) => message,
                };
                let _ = ctx.say(message).await;
            }
        }
    }
    Ok(())
}

/// 登録フロー（元: VoiceTriggerRegisterView）。
/// このチャンネルの直近の音声添付を選ぶ → 単語モーダル → 登録。
pub async fn register_flow(ctx: Context<'_>) -> Result<(), Error> {
    use poise::futures_util::StreamExt;
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let channel_id = ctx.channel_id();
    // 直近 100 件から音声添付を集める（元: _scan_recent_audios）。
    let messages = channel_id
        .messages(
            ctx.serenity_context(),
            serenity::GetMessages::new().limit(100),
        )
        .await?;
    let mut options = Vec::new();
    let mut attachments_by_value: HashMap<String, (String, String)> = HashMap::new();
    for message in &messages {
        for attachment in &message.attachments {
            if !is_audio_attachment(attachment.content_type.as_deref(), &attachment.filename) {
                continue;
            }
            let value = pick_value(
                channel_id.get() as i64,
                message.id.get() as i64,
                attachment.id.get() as i64,
            );
            options.push(
                CreateSelectMenuOption::new(attachment.filename.clone(), value.clone())
                    .description(format!(
                        "{} KB / {}",
                        size_kb(attachment.size as u64),
                        message.author.name
                    )),
            );
            attachments_by_value
                .insert(value, (attachment.url.clone(), attachment.filename.clone()));
            if options.len() >= 25 {
                break;
            }
        }
        if options.len() >= 25 {
            break;
        }
    }
    if options.is_empty() {
        ctx.send(
            poise::CreateReply::default()
                .content("このチャンネルの直近のメッセージに音声添付が見つかりませんでした。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let menu = CreateSelectMenu::new("trigger:pick", CreateSelectMenuKind::String { options })
        .placeholder("トリガーにする音声を選んでください");
    let reply = ctx
        .send(
            poise::CreateReply::default()
                .content("トリガーにする音声を選んでください。")
                .components(vec![CreateActionRow::SelectMenu(menu)])
                .ephemeral(true),
        )
        .await?;
    let message = reply.into_message().await?;
    let shard = ctx.serenity_context().shard.clone();
    let mut stream = Box::pin(
        message
            .await_component_interactions(&shard)
            .author_id(ctx.author().id)
            .timeout(Duration::from_secs(300))
            .stream(),
    );
    let Some(interaction) = stream.next().await else {
        return Ok(());
    };
    let serenity::ComponentInteractionDataKind::StringSelect { values } = &interaction.data.kind
    else {
        return Ok(());
    };
    let Some(value) = values.first() else {
        return Ok(());
    };
    let Some((_, _, attachment_id)) = parse_pick_value(value) else {
        return Ok(());
    };
    let Some((url, filename)) = attachments_by_value.get(value).cloned() else {
        return Ok(());
    };
    // 単語モーダル（元: VoiceTriggerWordModal）。
    let modal = CreateModal::new("trigger:word", "トリガー単語を入力").components(vec![
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Short, "単語", "word")
                .required(true)
                .max_length(50),
        ),
    ]);
    let Some(submit) = crate::features::game::lobby::prompt_modal(
        ctx.serenity_context(),
        &shard,
        &interaction,
        modal,
        "trigger:word",
        ctx.author().id.get(),
        Duration::from_secs(300),
    )
    .await
    else {
        return Ok(());
    };
    let word = match &submit.data.components[0].components[0] {
        serenity::ActionRowComponent::InputText(input) => input.value.clone().unwrap_or_default(),
        _ => String::new(),
    };
    let _ = submit
        .create_response(
            ctx.serenity_context(),
            serenity::CreateInteractionResponse::Acknowledge,
        )
        .await;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    match register(
        ctx.data(),
        guild_id.get(),
        &word,
        &url,
        attachment_id as u64,
        &filename,
        ctx.author().id.get(),
        now,
    )
    .await
    {
        Ok(message) => {
            ctx.say(format!("🔊 {message}")).await?;
        }
        Err(message) => {
            ctx.send(
                poise::CreateReply::default()
                    .content(message)
                    .ephemeral(true),
            )
            .await?;
        }
    }
    Ok(())
}

/// /voice trigger の振り分け（元: hub.voice_trigger）。
pub async fn dispatch(ctx: Context<'_>, operation: &str) -> Result<(), Error> {
    match operation {
        "register" => register_flow(ctx).await,
        _ => open_panel(ctx).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trigger_store_meta_roundtrip() {
        // 一時ディレクトリへ保存して読み直す。
        let dir = std::env::temp_dir().join(format!("agobot-trigger-test-{}", std::process::id()));
        std::env::set_var("VOICE_TRIGGER_DIR", &dir);
        let store = TriggerStore::new();
        store.insert(
            123,
            "テスト",
            TriggerMeta {
                file: dir
                    .join("123")
                    .join("テスト.wav")
                    .to_string_lossy()
                    .to_string(),
                registered_by: 9,
                registered_at: 1.5,
            },
        );
        assert_eq!(store.words(123), vec!["テスト".to_string()]);
        let store2 = TriggerStore::new();
        let loaded = store2.triggers(123);
        assert_eq!(loaded["テスト"].registered_by, 9);
        let removed = store2.remove(123, "テスト");
        assert!(removed.is_some());
        assert!(store2.words(123).is_empty());
        std::env::remove_var("VOICE_TRIGGER_DIR");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
