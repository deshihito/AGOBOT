//! 文字起こしの Discord 配線。
//! 元: core/vc/transcription/entry.py（TranscriptionCog）と配下の
//!     session.py / sink.py / buffer.py
//!
//! 呼び出し形態は Python 版どおり /voice の studio（transcribe）から
//! start / stop。受信音声は receive 基盤が話者ごとの UserAudioBuffer
//! （ロジック側）へ流し、発話の区切りごとに 16kHz モノラル WAV 化して
//! Sarashina ASR（POST /audio/transcriptions）へ送る。結果は Python 版と
//! 同じく対象チャンネルの Webhook「STT-Transcriber」から、話者の名前と
//! アバターで投稿する。
//!
//! 既知の差分:
//! - VAD の speaking 判定は Songbird の VoiceTick に現れた話者を
//!   「発話中」として渡す（Python 版は discord.py の speaking 状態）。

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use poise::serenity_prelude as serenity;
use serenity::{ChannelId, CreateWebhook, ExecuteWebhook, GuildId, Webhook};

use crate::features::{Context, Data, Error};
use crate::logic::general::ai::sarashina;
use crate::logic::vc::transcription::{
    passes_transcription_gate, resample_48k_to_16k, UserAudioBuffer,
};
use crate::logic::vc::vc_feature_restore as feature_restore;
use crate::logic::vc::vc_feature_restore::Json as RestoreJson;
use crate::shared::http::{HttpRequest, HttpTransport, ReqwestTransport};

/// vc_feature_restore での機能名（元: voice_session の機能名 "transcribe"）。
const FEATURE: &str = "transcribe";

/// 文字起こしセッション（元: TranscriptionCog.sessions の dict）。
pub struct TranscriptionSession {
    pub buffers: Mutex<HashMap<u64, UserAudioBuffer>>,
    /// 話者の表示名（ユーザー ID → 名前）。
    pub names: Mutex<HashMap<u64, String>>,
    /// 話者のアバター URL。
    pub avatars: Mutex<HashMap<u64, Option<String>>>,
    /// 結果を送るテキストチャンネル。
    pub target_channel_id: u64,
    /// 結果送信用 Webhook。
    pub webhook: Webhook,
    /// 403 通知を送ったか（Python 版 premium_notice_sent）。
    pub notice_sent: Mutex<bool>,
    /// ワーカーの世代（停止時に古いワーカーを無効化する）。
    pub generation: u64,
}

impl TranscriptionSession {
    /// 受信基盤から 20ms フレームを受け取る（元: TranscriptionSink.write）。
    pub fn feed(&self, user_id: u64, frame: &[u8], now: f64) {
        let mut buffers = self.buffers.lock().unwrap();
        let buffer = buffers.entry(user_id).or_insert_with(|| {
            let name = self
                .names
                .lock()
                .unwrap()
                .get(&user_id)
                .cloned()
                .unwrap_or_else(|| user_id.to_string());
            UserAudioBuffer::new(user_id, &name, now)
        });
        buffer.append(frame, None, true, now);
    }
}

/// 16kHz モノラル 16bit WAV を組み立てる（元: sink.py の wav 化）。
pub fn wav_16k_mono(pcm16: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(44 + pcm16.len());
    let data_len = pcm16.len() as u32;
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&16_000u32.to_le_bytes());
    out.extend_from_slice(&32_000u32.to_le_bytes()); // byte rate
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(pcm16);
    out
}

/// 429 を返したキーのクールダウン（キー → 終了時刻、単調時計秒）。
/// 元: sarashina.py の _key_cooldown_until（メモリ内のみ）。
static KEY_COOLDOWN_UNTIL: Mutex<Option<HashMap<String, f64>>> = Mutex::new(None);

/// 単調時計の経過秒（クールダウン判定用。元: time.monotonic()）。
fn monotonic_now() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}

/// Sarashina ASR へ multipart で送る（元: sarashina.transcribe_audio）。
/// 戻り値: Ok(Some(text)) / Ok(None)=結果なし / Err(status) は HTTP エラー。
pub(crate) async fn transcribe_audio(wav: &[u8]) -> Result<Option<String>, u16> {
    let env = |key: &str| std::env::var(key).ok();
    let keys = sarashina::api_keys(&env);
    if keys.is_empty() {
        return Ok(None);
    }
    let transport = ReqwestTransport;
    // クールダウン表は写しを渡す（送信中に 429 記録で同じ Mutex を取るため）。
    let cooldowns = KEY_COOLDOWN_UNTIL.lock().unwrap().clone();
    transcribe_with_keys(
        &transport,
        &sarashina::base_url(&env),
        &sarashina::transcription_model(&env),
        &keys,
        cooldowns.as_ref(),
        monotonic_now(),
        wav,
    )
    .await
}

/// キー フェイルオーバーつきの送信本体（元: sarashina._with_key_failover）。
/// HTTP 429 のときだけ、そのキーをクールダウンに入れて次のキーで
/// 同じリクエストを再試行する。429 以外のエラーはそのまま返す
/// （設定ミス等を予備キーで隠さない）。クールダウンの記録は
/// note_key_429 がプロセス全体の表へ行う。
#[allow(clippy::too_many_arguments)]
async fn transcribe_with_keys(
    transport: &dyn HttpTransport,
    base_url: &str,
    model: &str,
    keys: &[String],
    cooldowns: Option<&HashMap<String, f64>>,
    now: f64,
    wav: &[u8],
) -> Result<Option<String>, u16> {
    let empty = HashMap::new();
    let order = sarashina::key_attempt_order(keys, cooldowns.unwrap_or(&empty), now);
    let boundary = "agobot-transcription-boundary";
    let mut body = Vec::new();
    let push_field = |body: &mut Vec<u8>, name: &str, value: &str| {
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
            )
            .as_bytes(),
        );
    };
    push_field(&mut body, "model", model);
    push_field(&mut body, "response_format", "json");
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"voice.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(wav);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    let url = format!("{base_url}/audio/transcriptions");
    let mut last_status = 0u16;
    for (pos, (index, key)) in order.iter().enumerate() {
        let request = HttpRequest {
            method: "POST".to_string(),
            url: url.clone(),
            headers: vec![
                ("Authorization".to_string(), format!("Bearer {key}")),
                (
                    "Content-Type".to_string(),
                    format!("multipart/form-data; boundary={boundary}"),
                ),
            ],
            body: Some(body.clone()),
            timeout: Duration::from_secs(90),
            follow_redirects: true,
        };
        let resp = transport.request(request).await.map_err(|_| 0u16)?;
        if resp.status == 429 {
            // 429 を返したキーをクールダウンに入れ、切替をキー番号だけで記録する。
            let retry_after = resp.header("Retry-After").map(|v| v.to_string());
            note_key_429(&order, pos, *index, key, retry_after.as_deref(), now);
            last_status = 429;
            continue;
        }
        if resp.status >= 400 {
            return Err(resp.status);
        }
        let json = resp.json().ok_or(0u16)?;
        return match json.get("text").and_then(|v| v.as_str()) {
            Some(text) => Ok(Some(text.trim().to_string())),
            None => Ok(None),
        };
    }
    Err(last_status)
}

/// 429 のキーをクールダウンへ記録する（元: sarashina._note_key_429）。
/// ログにはキー番号だけを出し、キー値は出さない。
fn note_key_429(
    order: &[(usize, String)],
    pos: usize,
    index: usize,
    key: &str,
    retry_after: Option<&str>,
    now: f64,
) {
    let cooldown = sarashina::retry_after_seconds(retry_after);
    {
        let mut map = KEY_COOLDOWN_UNTIL.lock().unwrap();
        map.get_or_insert_with(HashMap::new)
            .insert(key.to_string(), now + cooldown);
    }
    if let Some((next_index, _)) = order.get(pos + 1) {
        tracing::warn!(
            "Sarashina APIキー #{index} が HTTP 429 のため、キー #{next_index} へ切り替えます"
        );
    } else {
        tracing::warn!("Sarashina APIキーがすべて HTTP 429 を返しました（最後はキー #{index}）");
    }
}

/// ワーカー: 発話の区切りを拾って ASR へ送り、Webhook へ投稿する
/// （元: sink.py の _run_transcription と session.py の _build_sender）。
pub(crate) async fn worker(
    ctx: serenity::Context,
    state: Arc<super::VcState>,
    guild_id: u64,
    generation: u64,
) {
    let mut interval = tokio::time::interval(Duration::from_millis(300));
    loop {
        interval.tick().await;
        let session = state.transcription.lock().unwrap().get(&guild_id).cloned();
        let Some(session) = session else {
            break;
        };
        if session.generation != generation {
            break;
        }
        let now = state.now();
        // 区切りが来た話者を取り出す。
        let mut ready: Vec<(u64, Vec<u8>, usize)> = Vec::new();
        {
            let mut buffers = session.buffers.lock().unwrap();
            let user_ids: Vec<u64> = buffers.keys().copied().collect();
            for user_id in user_ids {
                if let Some(buffer) = buffers.get_mut(&user_id) {
                    if buffer.should_transcribe(now) {
                        if let Some((pcm48, loud)) = buffer.pop_audio() {
                            ready.push((user_id, pcm48, loud));
                        }
                    }
                }
            }
        }
        for (user_id, pcm48, loud) in ready {
            let pcm16 = resample_48k_to_16k(&pcm48);
            if !passes_transcription_gate(loud, pcm48.len(), pcm16.len()) {
                continue;
            }
            let wav = wav_16k_mono(&pcm16);
            match transcribe_audio(&wav).await {
                Ok(Some(text)) if !text.is_empty() => {
                    let name = session
                        .names
                        .lock()
                        .unwrap()
                        .get(&user_id)
                        .cloned()
                        .unwrap_or_else(|| user_id.to_string());
                    let avatar = session
                        .avatars
                        .lock()
                        .unwrap()
                        .get(&user_id)
                        .cloned()
                        .flatten();
                    let mut execute = ExecuteWebhook::new().content(&text).username(&name);
                    if let Some(avatar) = avatar {
                        execute = execute.avatar_url(&avatar);
                    }
                    let _ = session.webhook.execute(&ctx, true, execute).await;
                }
                Ok(_) => {}
                Err(403) => {
                    let notify = {
                        let mut sent = session.notice_sent.lock().unwrap();
                        if *sent {
                            false
                        } else {
                            *sent = true;
                            true
                        }
                    };
                    if notify {
                        let _ = ChannelId::new(session.target_channel_id)
                            .say(&ctx, "文字起こしが利用できません。")
                            .await;
                    }
                }
                Err(status) => {
                    tracing::warn!("Sarashina transcription API returned HTTP {status}");
                }
            }
        }
    }
}

/// 対象チャンネルの Webhook「STT-Transcriber」を取得/作成する
/// （元: _get_or_create_webhook）。
pub(crate) async fn get_or_create_webhook(
    ctx: &serenity::Context,
    channel_id: ChannelId,
) -> Result<Webhook, Error> {
    let webhooks = channel_id.webhooks(ctx).await?;
    let bot_id = ctx.cache.current_user().id;
    for webhook in webhooks {
        if webhook.name.as_deref() == Some("STT-Transcriber")
            && webhook.user.as_ref().map(|u| u.id) == Some(bot_id)
        {
            return Ok(webhook);
        }
    }
    let webhook = channel_id
        .create_webhook(ctx, CreateWebhook::new("STT-Transcriber"))
        .await?;
    Ok(webhook)
}

/// 文字起こしを開始する（元: session.py の _start_once）。
pub async fn start_impl(ctx: Context<'_>, target_channel: Option<ChannelId>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    // API キーが無ければ利用不可（Python 版と同じ）。
    let env = |key: &str| std::env::var(key).ok();
    if sarashina::api_keys(&env).is_empty() {
        ctx.send(
            poise::CreateReply::default()
                .content("この機能は現在利用できません。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let Some(user_channel) =
        super::user_voice_channel(ctx.serenity_context(), guild_id, ctx.author().id)
    else {
        ctx.send(
            poise::CreateReply::default()
                .content("先にボイスチャンネルに参加してから実行してください。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    };
    if ctx
        .data()
        .vc
        .transcription
        .lock()
        .unwrap()
        .contains_key(&guild_id.get())
    {
        ctx.send(
            poise::CreateReply::default()
                .content("既に文字起こしが実行中です。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    ctx.defer().await?;
    if let Err(message) = super::acquire_connection(
        ctx.serenity_context(),
        ctx.data(),
        guild_id.get(),
        user_channel.get(),
        "transcribe",
        ctx.author().id.get(),
        &ctx.author().name,
        ctx.channel_id().get(),
    )
    .await
    {
        ctx.say(message).await?;
        return Ok(());
    }
    let send_channel = target_channel.unwrap_or_else(|| ctx.channel_id());
    let webhook = match get_or_create_webhook(ctx.serenity_context(), send_channel).await {
        Ok(webhook) => webhook,
        Err(e) => {
            super::release_connection(
                ctx.serenity_context(),
                ctx.data(),
                guild_id.get(),
                Some("transcribe"),
            )
            .await;
            ctx.say(format!(
                "Webhookの取得に失敗しました（Botに「ウェブフックの管理」権限が必要な場合があります）: {e}"
            ))
            .await?;
            return Ok(());
        }
    };
    // その場にいる人の表示名とアバターを控える。
    let mut names = HashMap::new();
    let mut avatars = HashMap::new();
    if let Some(guild) = ctx.serenity_context().cache.guild(guild_id) {
        for (user_id, voice_state) in &guild.voice_states {
            if voice_state.channel_id == Some(user_channel) {
                if let Some(member) = &voice_state.member {
                    names.insert(user_id.get(), member.display_name().to_string());
                    avatars.insert(
                        user_id.get(),
                        Some(
                            member
                                .user
                                .avatar_url()
                                .unwrap_or_else(|| member.user.default_avatar_url()),
                        ),
                    );
                }
            }
        }
    }
    let author_display = names.get(&ctx.author().id.get()).cloned();
    let generation = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let session = Arc::new(TranscriptionSession {
        buffers: Mutex::new(HashMap::new()),
        names: Mutex::new(names),
        avatars: Mutex::new(avatars),
        target_channel_id: send_channel.get(),
        webhook,
        notice_sent: Mutex::new(false),
        generation,
    });
    ctx.data()
        .vc
        .transcription
        .lock()
        .unwrap()
        .insert(guild_id.get(), session);
    // 再開用スナップショットを保存する（元: _save_resume_snapshot）。
    save_resume_snapshot(
        guild_id.get(),
        user_channel.get(),
        ctx.channel_id().get(),
        ctx.author().id.get(),
        author_display.as_deref(),
        &ctx.author().name,
        send_channel.get(),
    );
    tokio::spawn(worker(
        ctx.serenity_context().clone(),
        ctx.data().vc.clone(),
        guild_id.get(),
        generation,
    ));
    ctx.say("🎙️ 文字起こしを開始しました。").await?;
    Ok(())
}

/// 再開用スナップショットを保存する（元: transcription/restore.py の
/// _save_resume_snapshot）。発話中の音声バッファは保存しない。
#[allow(clippy::too_many_arguments)]
fn save_resume_snapshot(
    guild_id: u64,
    voice_channel_id: u64,
    text_channel_id: u64,
    user_id: u64,
    user_display_name: Option<&str>,
    user_name: &str,
    target_channel_id: u64,
) {
    let entry = feature_restore::build_entry(
        Some(voice_channel_id),
        Some(text_channel_id),
        Some(feature_restore::EntryUser {
            id: Some(user_id),
            display_name: user_display_name,
            name: Some(user_name),
        }),
        RestoreJson::Obj(vec![(
            "target_channel_id".to_string(),
            RestoreJson::Int(target_channel_id as i64),
        )]),
    );
    feature_restore::save_feature(FEATURE, guild_id as i64, &entry);
}

/// 指定チャンネルに Bot 以外の人がいるか（元: vc_feature_restore.has_humans）。
fn channel_has_humans(ctx: &serenity::Context, guild_id: u64, channel_id: u64) -> bool {
    let Some(guild) = ctx.cache.guild(GuildId::new(guild_id)) else {
        return false;
    };
    guild.voice_states.values().any(|state| {
        state.channel_id == Some(ChannelId::new(channel_id))
            && state
                .member
                .as_ref()
                .map(|member| !member.user.bot)
                .unwrap_or(false)
    })
}

/// Bot 再起動後に文字起こしを自動再開する（元: restore_after_restart）。
/// 保存済みエントリごとに、人が VC に残っていれば同じ送信先で新規
/// セッションとして再開する。復旧できないギルドはスナップショットを
/// 掃除する。main.rs の起動フックから呼ばれる想定。
pub async fn restore_after_restart(ctx: &serenity::Context, data: &Data) {
    let env = |key: &str| std::env::var(key).ok();
    let has_key = !sarashina::api_keys(&env).is_empty();
    for (guild_id, entry) in feature_restore::load_feature_entries(FEATURE) {
        let restored = has_key && restore_session(ctx, data, guild_id as u64, &entry).await;
        if !restored {
            feature_restore::clear_feature(FEATURE, guild_id);
        }
    }
}

/// 1ギルド分の再開（元: _restore_session）。
async fn restore_session(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: u64,
    entry: &RestoreJson,
) -> bool {
    let Some(voice_channel_id) = feature_restore::entry_id(entry, "voice_channel_id") else {
        return false;
    };
    if ctx.cache.guild(GuildId::new(guild_id)).is_none() {
        return false;
    }
    if !channel_has_humans(ctx, guild_id, voice_channel_id) {
        return false;
    }
    let settings = entry.get("settings");
    if let Some(settings) = settings {
        if !settings.is_obj() {
            return false; // settings が壊れているスナップショットは復旧対象にしない
        }
    }
    let target_channel_id = settings
        .and_then(|s| feature_restore::entry_id(s, "target_channel_id"))
        .or_else(|| feature_restore::entry_id(entry, "text_channel_id"));
    let Some(target_channel_id) = target_channel_id else {
        return false;
    };
    if ChannelId::new(target_channel_id)
        .to_channel(ctx)
        .await
        .is_err()
    {
        return false;
    }
    let notice_channel_id =
        feature_restore::entry_id(entry, "text_channel_id").unwrap_or(target_channel_id);
    if data
        .vc
        .transcription
        .lock()
        .unwrap()
        .contains_key(&guild_id)
    {
        return false;
    }
    let user_id = feature_restore::entry_id(entry, "user_id").unwrap_or(0);
    let user_name =
        feature_restore::fallback_user_name(feature_restore::entry_str(entry, "user_name"))
            .to_string();
    if super::acquire_connection(
        ctx,
        data,
        guild_id,
        voice_channel_id,
        FEATURE,
        user_id,
        &user_name,
        notice_channel_id,
    )
    .await
    .is_err()
    {
        return false;
    }
    let webhook = match get_or_create_webhook(ctx, ChannelId::new(target_channel_id)).await {
        Ok(webhook) => webhook,
        Err(_) => {
            super::release_connection(ctx, data, guild_id, Some(FEATURE)).await;
            return false;
        }
    };
    // その場にいる人の表示名とアバターを控える（開始時と同じ）。
    let mut names = HashMap::new();
    let mut avatars = HashMap::new();
    if let Some(guild) = ctx.cache.guild(GuildId::new(guild_id)) {
        for (member_id, voice_state) in &guild.voice_states {
            if voice_state.channel_id == Some(ChannelId::new(voice_channel_id)) {
                if let Some(member) = &voice_state.member {
                    names.insert(member_id.get(), member.display_name().to_string());
                    avatars.insert(
                        member_id.get(),
                        Some(
                            member
                                .user
                                .avatar_url()
                                .unwrap_or_else(|| member.user.default_avatar_url()),
                        ),
                    );
                }
            }
        }
    }
    let generation = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let session = Arc::new(TranscriptionSession {
        buffers: Mutex::new(HashMap::new()),
        names: Mutex::new(names),
        avatars: Mutex::new(avatars),
        target_channel_id,
        webhook,
        notice_sent: Mutex::new(false),
        generation,
    });
    data.vc
        .transcription
        .lock()
        .unwrap()
        .insert(guild_id, session);
    save_resume_snapshot(
        guild_id,
        voice_channel_id,
        notice_channel_id,
        user_id,
        feature_restore::entry_str(entry, "user_name"),
        &user_name,
        target_channel_id,
    );
    tokio::spawn(worker(ctx.clone(), data.vc.clone(), guild_id, generation));
    let _ = ChannelId::new(notice_channel_id)
        .say(ctx, "🎙️ 文字起こしを再開しました。")
        .await;
    true
}

/// 文字起こしを停止する（元: _transcribe_impl の stop）。
pub async fn stop_impl(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let removed = ctx
        .data()
        .vc
        .transcription
        .lock()
        .unwrap()
        .remove(&guild_id.get());
    if removed.is_none() {
        ctx.send(
            poise::CreateReply::default()
                .content("文字起こしは開始されていません。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    feature_restore::clear_feature(FEATURE, guild_id.get() as i64);
    super::release_connection(
        ctx.serenity_context(),
        ctx.data(),
        guild_id.get(),
        Some("transcribe"),
    )
    .await;
    ctx.say("🛑 文字起こしを停止しました。").await?;
    Ok(())
}

/// /voice studio の transcribe 操作ディスパッチ（元: _transcribe_impl）。
pub async fn transcribe_impl(
    ctx: Context<'_>,
    action: &str,
    target_channel: Option<ChannelId>,
) -> Result<(), Error> {
    match action {
        "start" => start_impl(ctx, target_channel).await,
        "stop" => stop_impl(ctx).await,
        _ => {
            let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
            let running = ctx
                .data()
                .vc
                .transcription
                .lock()
                .unwrap()
                .contains_key(&guild_id.get());
            ctx.say(if running {
                "🎙️ 文字起こし実行中"
            } else {
                "⏸️ 文字起こし停止中"
            })
            .await?;
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::http::{HttpResponse, MockTransport};

    fn response(status: u16, body: &str) -> Result<HttpResponse, crate::shared::http::HttpError> {
        Ok(HttpResponse {
            status,
            headers: vec![("Retry-After".to_string(), "120".to_string())],
            body: body.as_bytes().to_vec(),
        })
    }

    #[tokio::test]
    async fn failover_switches_key_on_429() {
        // オラクル: sarashina._with_key_failover（429 のときだけ次のキーで再試行）
        let transport = MockTransport::new(vec![
            response(429, ""),
            response(200, r#"{"text":" こんにちは "}"#),
        ]);
        let keys = vec!["cool-k1".to_string(), "cool-k2".to_string()];
        let result = transcribe_with_keys(
            &transport,
            "https://example.invalid/v1",
            "model",
            &keys,
            None,
            1_000.0,
            b"wav",
        )
        .await;
        assert_eq!(result, Ok(Some("こんにちは".to_string())));
        let requests = transport.requests.lock().unwrap();
        assert_eq!(requests.len(), 2);
        assert_eq!(
            requests[0].headers[0],
            ("Authorization".to_string(), "Bearer cool-k1".to_string())
        );
        assert_eq!(
            requests[1].headers[0],
            ("Authorization".to_string(), "Bearer cool-k2".to_string())
        );
        // 429 のキーはクールダウンに入る（Retry-After 120 秒）。
        let cooldowns = KEY_COOLDOWN_UNTIL.lock().unwrap();
        let until = cooldowns
            .as_ref()
            .and_then(|map| map.get("cool-k1"))
            .copied()
            .unwrap_or(0.0);
        assert!((until - 1_120.0).abs() < 1e-9);
    }

    #[tokio::test]
    async fn failover_does_not_retry_other_errors() {
        // 403 は予備キーで隠さずそのまま返す。
        let transport = MockTransport::new(vec![response(403, "")]);
        let keys = vec!["k1".to_string(), "k2".to_string()];
        let result = transcribe_with_keys(
            &transport,
            "https://example.invalid/v1",
            "model",
            &keys,
            None,
            0.0,
            b"wav",
        )
        .await;
        assert_eq!(result, Err(403));
        assert_eq!(transport.requests.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn failover_all_keys_429_returns_429() {
        let transport = MockTransport::new(vec![response(429, ""), response(429, "")]);
        let keys = vec!["k1".to_string(), "k2".to_string()];
        let result = transcribe_with_keys(
            &transport,
            "https://example.invalid/v1",
            "model",
            &keys,
            None,
            0.0,
            b"wav",
        )
        .await;
        assert_eq!(result, Err(429));
        assert_eq!(transport.requests.lock().unwrap().len(), 2);
    }

    #[test]
    fn wav_header_is_16k_mono() {
        let wav = wav_16k_mono(&[0u8; 320]);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 16_000);
        assert_eq!(u16::from_le_bytes(wav[22..24].try_into().unwrap()), 1);
        assert_eq!(wav.len(), 44 + 320);
    }

    #[test]
    fn session_feed_creates_buffer() {
        let session = TranscriptionSession {
            buffers: Mutex::new(HashMap::new()),
            names: Mutex::new(HashMap::from([(7u64, "alice".to_string())])),
            avatars: Mutex::new(HashMap::new()),
            target_channel_id: 1,
            webhook: serde_json::from_value(serde_json::json!({
                "id": "1",
                "type": 1,
                "channel_id": "1",
                "token": "test-token"
            }))
            .unwrap(),
            notice_sent: Mutex::new(false),
            generation: 0,
        };
        let frame = vec![0u8; 3840];
        session.feed(7, &frame, 1.0);
        assert!(session.buffers.lock().unwrap().contains_key(&7));
    }
}
