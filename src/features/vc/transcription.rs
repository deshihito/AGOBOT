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
//! - Sarashina のキー フェイルオーバー（429 時の予備キー切替）は
//!   先頭キーのみ使う簡略版。403 のときだけ Python 版と同じく
//!   「文字起こしが利用できません。」を一度通知する。
//! - 再起動復旧（restore）は未配線。
//! - VAD の speaking 判定は Songbird の VoiceTick に現れた話者を
//!   「発話中」として渡す（Python 版は discord.py の speaking 状態）。

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::{ChannelId, CreateWebhook, ExecuteWebhook, Webhook};

use crate::features::{Context, Error};
use crate::logic::general::ai::sarashina;
use crate::logic::vc::transcription::{
    passes_transcription_gate, resample_48k_to_16k, UserAudioBuffer,
};
use crate::shared::http::{HttpRequest, HttpTransport, ReqwestTransport};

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

/// Sarashina ASR へ multipart で送る（元: sarashina.transcribe_audio）。
/// 戻り値: Ok(Some(text)) / Ok(None)=結果なし / Err(status) は HTTP エラー。
pub(crate) async fn transcribe_audio(wav: &[u8]) -> Result<Option<String>, u16> {
    let env = |key: &str| std::env::var(key).ok();
    let keys = sarashina::api_keys(&env);
    let Some(key) = keys.first() else {
        return Ok(None);
    };
    let boundary = "agobot-transcription-boundary";
    let model = sarashina::transcription_model(&env);
    let mut body = Vec::new();
    let push_field = |body: &mut Vec<u8>, name: &str, value: &str| {
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
            )
            .as_bytes(),
        );
    };
    push_field(&mut body, "model", &model);
    push_field(&mut body, "response_format", "json");
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"voice.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(wav);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    let url = format!("{}/audio/transcriptions", sarashina::base_url(&env));
    let request = HttpRequest {
        method: "POST".to_string(),
        url,
        headers: vec![
            ("Authorization".to_string(), format!("Bearer {key}")),
            (
                "Content-Type".to_string(),
                format!("multipart/form-data; boundary={boundary}"),
            ),
        ],
        body: Some(body),
        timeout: Duration::from_secs(90),
        follow_redirects: true,
    };
    let transport = ReqwestTransport;
    let resp = transport.request(request).await.map_err(|_| 0u16)?;
    if resp.status >= 400 {
        return Err(resp.status);
    }
    let json = resp.json().ok_or(0u16)?;
    match json.get("text").and_then(|v| v.as_str()) {
        Some(text) => Ok(Some(text.trim().to_string())),
        None => Ok(None),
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
    tokio::spawn(worker(
        ctx.serenity_context().clone(),
        ctx.data().vc.clone(),
        guild_id.get(),
        generation,
    ));
    ctx.say("🎙️ 文字起こしを開始しました。").await?;
    Ok(())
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
