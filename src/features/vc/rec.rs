//! 録音の Discord 配線。
//! 元: core/vc/rec/entry.py（RecordingCog）と配下の
//!     session.py / sink.py / deliver.py / pitch.py
//!
//! 呼び出し形態は Python 版どおり /voice の studio（record）から
//! start / stop / status / pitch。受信音声は receive 基盤が
//! Songbird の VoiceTick から話者ごとの PCM（48kHz ステレオ）として流し、
//! ロジック側の RecordingStore に位置決めして蓄える。停止時に話者ごとの
//! WAV を、録音を始めたテキストチャンネルへ送る。
//!
//! 既知の差分:
//! - 録音中であることの VC チャンネルへの告知（Python 版 _announce_recording
//!   のチャンネルトピック変更等）は未配線。開始メッセージで告知する。
//! - 再起動復旧（restore）は未配線。
//! - やまびこ（echo）は未配線（/voice studio の echo は案内文を返す）。

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use poise::serenity_prelude as serenity;
use serenity::{ChannelId, CreateAttachment, CreateEmbed, CreateMessage};

use crate::features::{Context, Error};
use crate::logic::vc::rec::{
    analyze_pitch_layers, format_notes, format_time, pcm_to_wav, RecordingStore, MIN_SAVE_BYTES,
    RECORD_LIMIT_SECONDS,
};

/// 録音セッション（元: RecordingCog.sessions の dict）。
pub struct RecSession {
    pub store: Mutex<RecordingStore>,
    /// 開始時刻（VcState の単調時計）。
    pub started_at: f64,
    /// 録音している VC の名前。
    pub channel_name: String,
    /// 結果を送るテキストチャンネル。
    pub text_channel_id: u64,
    /// 話者ラベル（ユーザー ID → 表示名）。
    pub labels: Mutex<HashMap<u64, String>>,
}

impl RecSession {
    /// 受信基盤から PCM を受け取る（元: RecordingSink.write）。
    pub fn feed(&self, user_id: u64, pcm: &[u8], now: f64) {
        let label = {
            let labels = self.labels.lock().unwrap();
            labels
                .get(&user_id)
                .cloned()
                .unwrap_or_else(|| user_id.to_string())
        };
        let mut store = self.store.lock().unwrap();
        store.write_packet(user_id as i64, &label, None, pcm, now);
    }

    pub fn elapsed(&self, now: f64) -> f64 {
        now - self.started_at
    }
}

/// 録音を開始する（元: session.py の start_command）。
pub async fn start_impl(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let Some(user_channel) =
        super::user_voice_channel(ctx.serenity_context(), guild_id, ctx.author().id)
    else {
        ctx.send(
            poise::CreateReply::default()
                .content("先にボイスチャンネルに参加してください。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    };
    if ctx
        .data()
        .vc
        .rec
        .lock()
        .unwrap()
        .contains_key(&guild_id.get())
    {
        ctx.send(
            poise::CreateReply::default()
                .content("既にこのサーバーで録音中です。")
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
        "record",
        ctx.author().id.get(),
        &ctx.author().name,
        ctx.channel_id().get(),
    )
    .await
    {
        ctx.say(message).await?;
        return Ok(());
    }
    let channel_name = user_channel
        .name(ctx.serenity_context())
        .await
        .unwrap_or_else(|_| "ボイスチャンネル".to_string());
    // その場にいる人の表示名をラベルとして控える。
    let mut labels = HashMap::new();
    if let Some(guild) = ctx.serenity_context().cache.guild(guild_id) {
        for (user_id, voice_state) in &guild.voice_states {
            if voice_state.channel_id == Some(user_channel) {
                if let Some(member) = &voice_state.member {
                    labels.insert(user_id.get(), member.display_name().to_string());
                }
            }
        }
    }
    let now = ctx.data().vc.now();
    let session = Arc::new(RecSession {
        store: Mutex::new(RecordingStore::new(now)),
        started_at: now,
        channel_name: channel_name.clone(),
        text_channel_id: ctx.channel_id().get(),
        labels: Mutex::new(labels),
    });
    ctx.data()
        .vc
        .rec
        .lock()
        .unwrap()
        .insert(guild_id.get(), session);

    // 上限（30分）で自動停止するタスク（元: _stop_at_limit）。
    {
        let sctx = ctx.serenity_context().clone();
        let vc_state = ctx.data().vc.clone();
        let guild = guild_id.get();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(RECORD_LIMIT_SECONDS as u64)).await;
            let session = vc_state.rec.lock().unwrap().remove(&guild);
            if let Some(session) = session {
                deliver(&sctx, &vc_state, guild, &session, "limit").await;
            }
        });
    }

    ctx.say(format!(
        "🎙️ **{channel_name}** で録音を開始しました。\n⏱️ 録音は最長 {} 分です。超えると自動で停止してファイルを送ります。",
        RECORD_LIMIT_SECONDS / 60
    ))
    .await?;
    Ok(())
}

/// 録音結果をテキストチャンネルへ送る（元: deliver.py の _deliver）。
/// reason は stop_reason のキー（"stop" / "limit" など）。
pub async fn deliver(
    ctx: &serenity::Context,
    state: &Arc<super::VcState>,
    guild_id: u64,
    session: &RecSession,
    reason: &str,
) {
    let headline = crate::logic::vc::rec::stop_reason(reason);
    let elapsed = session.elapsed(state.now()) as i64;
    let channel = ChannelId::new(session.text_channel_id);
    let _ = channel
        .send_message(
            ctx,
            CreateMessage::new().embed(CreateEmbed::new().description(format!(
                "{headline}（録音時間: `{}`）。ファイルを生成中...",
                format_time(elapsed)
            ))),
        )
        .await;
    let snapshot = session.store.lock().unwrap().snapshot();
    if snapshot.is_empty() {
        let _ = channel
            .send_message(
                ctx,
                CreateMessage::new().embed(CreateEmbed::new().description(
                    "音声バッファが空でした。（発言が検知されなかったか、パケットが届いていません）",
                )),
            )
            .await;
        return;
    }
    // 話者ごとに WAV 化し、8MB（既定のファイル上限）を超えるものは送らない。
    const FILE_LIMIT: usize = 8 * 1024 * 1024;
    let mut files: Vec<CreateAttachment> = Vec::new();
    let mut skipped: Vec<(String, usize)> = Vec::new();
    let mut sorted = snapshot;
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    for (label, pcm) in &sorted {
        if pcm.len() < MIN_SAVE_BYTES {
            continue;
        }
        let wav = pcm_to_wav(pcm);
        if wav.len() > FILE_LIMIT {
            skipped.push((label.clone(), wav.len()));
            continue;
        }
        let safe_label: String = label
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        files.push(CreateAttachment::bytes(wav, format!("{safe_label}.wav")));
    }
    if files.is_empty() {
        let mut note = "送信可能な録音データがありませんでした。".to_string();
        for (name, size) in &skipped {
            note += &format!(
                "\n・`{name}` はファイルサイズ超過 ({:.1}MB) のため送信できません。",
                *size as f64 / 1024.0 / 1024.0
            );
        }
        let _ = channel
            .send_message(
                ctx,
                CreateMessage::new().embed(CreateEmbed::new().description(note)),
            )
            .await;
        return;
    }
    for chunk in files.chunks(10) {
        let mut message =
            CreateMessage::new().content(format!("🎵 **録音データ出力（{}件）**", chunk.len()));
        for file in chunk {
            message = message.add_file(file.clone());
        }
        let _ = channel.send_message(ctx, message).await;
    }
    if !skipped.is_empty() {
        let lines: Vec<String> = skipped
            .iter()
            .map(|(name, size)| format!("・`{name}` ({:.1}MB)", *size as f64 / 1024.0 / 1024.0))
            .collect();
        let _ = channel
            .send_message(
                ctx,
                CreateMessage::new().embed(CreateEmbed::new().description(format!(
                    "以下はサイズ超過のため送信できませんでした:\n{}",
                    lines.join("\n")
                ))),
            )
            .await;
    }
    let _ = guild_id;
}

/// 録音を停止する（元: session.py の stop_command）。
pub async fn stop_impl(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let session = ctx.data().vc.rec.lock().unwrap().remove(&guild_id.get());
    let Some(session) = session else {
        ctx.send(
            poise::CreateReply::default()
                .content("録音は開始されていません。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    };
    ctx.defer().await?;
    deliver(
        ctx.serenity_context(),
        &ctx.data().vc,
        guild_id.get(),
        &session,
        "stop",
    )
    .await;
    // 録音リースを返す（接続は他機能が使っていれば残る）。
    super::release_connection(
        ctx.serenity_context(),
        ctx.data(),
        guild_id.get(),
        Some("record"),
    )
    .await;
    Ok(())
}

/// 録音の状態（元: session.py の status_command）。
pub async fn status_impl(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let info = {
        let sessions = ctx.data().vc.rec.lock().unwrap();
        sessions.get(&guild_id.get()).map(|session| {
            let elapsed = session.elapsed(ctx.data().vc.now()) as i64;
            let packets = session.store.lock().unwrap().packet_count;
            (session.channel_name.clone(), elapsed, packets)
        })
    };
    match info {
        Some((channel_name, elapsed, packets)) => {
            ctx.say(format!(
                "🎙️ **{}** で録音中です（経過: `{}`、受信パケット: {}）。",
                channel_name,
                format_time(elapsed),
                packets
            ))
            .await?;
        }
        None => {
            ctx.say("録音は開始されていません。").await?;
        }
    }
    Ok(())
}

/// 音程解析（元: pitch.py の pitch_command）。
/// 録音中の各話者の直近0.5秒から音階を推定する。
pub async fn pitch_impl(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let session = ctx
        .data()
        .vc
        .rec
        .lock()
        .unwrap()
        .get(&guild_id.get())
        .cloned();
    let Some(session) = session else {
        ctx.send(
            poise::CreateReply::default()
                .content("現在録音中ではありません。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    };
    let snapshot = session.store.lock().unwrap().snapshot();
    if snapshot.is_empty() {
        ctx.send(
            poise::CreateReply::default()
                .content("音声データがまだ蓄積されていません。話してから実行してください。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let mut embed = CreateEmbed::new()
        .title("🎹 リアルタイム音階解析 (Pitch Detection)")
        .color(0x3498DB);
    let mut found_any = false;
    for (label, pcm) in snapshot.iter().take(25) {
        // 直近0.5秒分（192000 * 0.5 = 96000 バイト）。
        let recent = if pcm.len() > 96_000 {
            &pcm[pcm.len() - 96_000..]
        } else {
            pcm
        };
        let detected = analyze_pitch_layers(recent, 4);
        if !detected.is_empty() {
            found_any = true;
            let notes = format_notes(&detected)
                .iter()
                .map(|n| format!("`{n}`"))
                .collect::<Vec<_>>()
                .join(" / ");
            embed = embed.field(
                format!("🎙️ {label}"),
                format!("検出音階（層）: {notes}"),
                false,
            );
        }
    }
    if !found_any {
        embed = embed.description("現在明確なピッチ（音階）は検出されませんでした。");
    }
    ctx.send(poise::CreateReply::default().embed(embed)).await?;
    Ok(())
}

/// /voice studio の record 操作ディスパッチ（元: _record_impl）。
pub async fn record_impl(ctx: Context<'_>, action: &str) -> Result<(), Error> {
    match action {
        "start" => start_impl(ctx).await,
        "stop" => stop_impl(ctx).await,
        "pitch" => pitch_impl(ctx).await,
        _ => status_impl(ctx).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_feed_and_elapsed() {
        let session = RecSession {
            store: Mutex::new(RecordingStore::new(100.0)),
            started_at: 100.0,
            channel_name: "vc".to_string(),
            text_channel_id: 1,
            labels: Mutex::new(HashMap::from([(7u64, "alice".to_string())])),
        };
        let pcm = vec![0u8; 3840];
        session.feed(7, &pcm, 100.02);
        assert_eq!(session.store.lock().unwrap().packet_count, 1);
        assert!((session.elapsed(105.0) - 5.0).abs() < 1e-9);
    }
}
