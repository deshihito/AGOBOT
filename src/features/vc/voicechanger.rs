//! ボイスチェンジャーの Discord 配線。
//! 元: core/vc/voicechanger/entry.py（VoiceChangerCog）と
//!     session.py（_changer_impl / _start / _apply）/
//!     sink.py（VoiceChangerSink）/ source.py（WaitAndConnectAudioSource）/
//!     shifter.py（AdaptiveWSOLAPitchShifter）
//!
//! 仕組み: 開始した本人の音声だけを受信基盤（receive.rs）が
//! PitchShifter（logic::vc::voicechanger）で変換し、
//! WaitAndConnectSource のバッファ経由でライブフィード
//! （live.rs、キー "changer"）へ流す。
//!
//! 既知の差分:
//! - 本人の元の声は Discord の仕様上そのまま聞こえる（Python 版も同じ
//!   voice_recv ベースで、変換後の声が Bot 経由で重なる）。
//! - セッションの再起動復旧（restore.py）は未配線。

use std::sync::{Arc, Mutex};

use crate::features::{Context, Error};
use crate::logic::vc::voicechanger::{
    resolve_buffer, PitchShifter, WaitAndConnectSource, DEFAULT_TARGET_BUFFER_MS,
};

/// ボイスチェンジャーセッション（ギルドごと）。
pub struct ChangerSession {
    /// 開始したユーザー（変換対象）。
    pub target_user: u64,
    /// ピッチ（半音）。
    pub semitones: Mutex<f64>,
    shifter: Mutex<PitchShifter>,
    source: Mutex<WaitAndConnectSource>,
}

impl ChangerSession {
    pub fn new(target_user: u64, semitones: f64, target_ms: f64, max_ms: f64) -> Self {
        Self {
            target_user,
            semitones: Mutex::new(semitones),
            shifter: Mutex::new(PitchShifter::new()),
            source: Mutex::new(WaitAndConnectSource::new(target_ms, max_ms, 5.0, true)),
        }
    }

    /// 対象ユーザーの PCM を変換し、再生可能になった分を返す
    /// （受信基盤から呼ばれる。対象外ユーザーは None）。
    pub fn feed(&self, user_id: u64, pcm: &[u8]) -> Option<Vec<u8>> {
        if user_id != self.target_user {
            return None;
        }
        let semitones = *self.semitones.lock().unwrap();
        let processed = self.shifter.lock().unwrap().process(pcm, semitones);
        let mut source = self.source.lock().unwrap();
        source.feed(&processed);
        let chunk = source.read();
        if chunk.is_empty() {
            None
        } else {
            Some(chunk)
        }
    }

    /// 設定変更（元: _apply）。戻り値は表示行。
    pub fn apply(
        &self,
        pitch: Option<f64>,
        buffer_ms: Option<f64>,
        max_ms: Option<f64>,
    ) -> Result<Vec<String>, String> {
        let mut lines = Vec::new();
        if buffer_ms.is_some() || max_ms.is_some() {
            let (target, resolved_max) = {
                let source = self.source.lock().unwrap();
                resolve_buffer(source.target_buffer_ms, buffer_ms, max_ms)?
            };
            self.source
                .lock()
                .unwrap()
                .update_settings(Some(target), Some(resolved_max));
            lines.push(format!(
                "📦 バッファ: 目標 `{target:.0}` ms / 上限 `{resolved_max:.0}` ms"
            ));
        }
        if let Some(pitch) = pitch {
            *self.semitones.lock().unwrap() = pitch;
            lines.push(format!("🎵 ピッチ: `{pitch:+.1}` 半音"));
        }
        Ok(lines)
    }

    /// 状態表示用の (ピッチ, 目標バッファms, 上限バッファms)。
    pub fn settings(&self) -> (f64, f64, f64) {
        let source = self.source.lock().unwrap();
        (
            *self.semitones.lock().unwrap(),
            source.target_buffer_ms,
            source.max_buffer_ms,
        )
    }
}

/// 開始/設定変更（元: _changer_impl）。
pub async fn changer_impl(
    ctx: Context<'_>,
    action: &str,
    pitch: Option<f64>,
    buffer_ms: Option<f64>,
    max_ms: Option<f64>,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let existing = ctx
        .data()
        .vc
        .changer
        .lock()
        .unwrap()
        .get(&guild_id.get())
        .cloned();
    match action {
        "stop" => return stop_impl(ctx).await,
        "status" if pitch.is_none() && buffer_ms.is_none() && max_ms.is_none() => {
            return status_impl(ctx).await
        }
        _ => {}
    }
    if let Some(session) = &existing {
        // 動作中: パラメータがあれば設定変更、無ければ案内。
        if pitch.is_none() && buffer_ms.is_none() && max_ms.is_none() {
            ctx.send(
                poise::CreateReply::default()
                    .content("既にボイスチェンジャーが実行中です。設定を変えるときは `pitch` や `buffer_ms` を付けてください。")
                    .ephemeral(true),
            )
            .await?;
            return Ok(());
        }
        match session.apply(pitch, buffer_ms, max_ms) {
            Ok(lines) => {
                ctx.say(format!(
                    "🎛️ ボイスチェンジャーの設定を変更しました。\n{}",
                    lines.join("\n")
                ))
                .await?;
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
        return Ok(());
    }
    start_impl(ctx, pitch, buffer_ms, max_ms).await
}

/// 開始（元: _start）。
async fn start_impl(
    ctx: Context<'_>,
    pitch: Option<f64>,
    buffer_ms: Option<f64>,
    max_ms: Option<f64>,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let pitch = pitch.unwrap_or(0.0);
    let (target, resolved_max) = match resolve_buffer(DEFAULT_TARGET_BUFFER_MS, buffer_ms, max_ms) {
        Ok(pair) => pair,
        Err(message) => {
            ctx.send(
                poise::CreateReply::default()
                    .content(message)
                    .ephemeral(true),
            )
            .await?;
            return Ok(());
        }
    };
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
    ctx.defer().await?;
    if let Err(message) = super::acquire_connection(
        ctx.serenity_context(),
        ctx.data(),
        guild_id.get(),
        user_channel.get(),
        "changer",
        ctx.author().id.get(),
        &ctx.author().name,
        ctx.channel_id().get(),
    )
    .await
    {
        ctx.say(message).await?;
        return Ok(());
    }
    if super::live::start_feed(
        ctx.serenity_context(),
        &ctx.data().vc,
        guild_id.get(),
        "changer",
    )
    .await
    .is_none()
    {
        ctx.say("ボイスチェンジャーの再生を開始できませんでした。")
            .await?;
        return Ok(());
    }
    ctx.data().vc.changer.lock().unwrap().insert(
        guild_id.get(),
        Arc::new(ChangerSession::new(
            ctx.author().id.get(),
            pitch,
            target,
            resolved_max,
        )),
    );
    ctx.say(format!(
        "🎛️ ボイスチェンジャーを開始しました。\n🎵 ピッチ: `{pitch:+.1}` 半音\n📦 バッファ: 目標 `{target:.0}` ms / 上限 `{resolved_max:.0}` ms"
    ))
    .await?;
    Ok(())
}

/// 停止（元: _changer_impl の stop）。
pub async fn stop_impl(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    if ctx
        .data()
        .vc
        .changer
        .lock()
        .unwrap()
        .remove(&guild_id.get())
        .is_none()
    {
        ctx.send(
            poise::CreateReply::default()
                .content("ボイスチェンジャーは動作していません。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    super::live::stop_feed(&ctx.data().vc, guild_id.get(), "changer");
    super::release_connection(
        ctx.serenity_context(),
        ctx.data(),
        guild_id.get(),
        Some("changer"),
    )
    .await;
    ctx.say("🛑 ボイスチェンジャーを停止しました。").await?;
    Ok(())
}

/// 状態表示（元: _changer_impl の status）。
pub async fn status_impl(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let session = ctx
        .data()
        .vc
        .changer
        .lock()
        .unwrap()
        .get(&guild_id.get())
        .cloned();
    match session {
        Some(session) => {
            let (pitch, target, max) = session.settings();
            ctx.say(format!(
                "🎛️ **ボイスチェンジャー動作中**\n🎵 ピッチ: `{pitch:+.1}` 半音\n📦 バッファ: 目標 `{target:.0}` ms / 上限 `{max:.0}` ms"
            ))
            .await?;
        }
        None => {
            ctx.say("⏸️ ボイスチェンジャー停止中").await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changer_ignores_other_users() {
        let session = ChangerSession::new(42, 12.0, 20.0, 40.0);
        assert!(session.feed(99, &[0u8; 3840]).is_none());
    }

    #[test]
    fn changer_apply_updates_pitch() {
        let session = ChangerSession::new(42, 0.0, 20.0, 40.0);
        let lines = session.apply(Some(3.0), None, None).unwrap();
        assert_eq!(lines.len(), 1);
        assert_eq!(session.settings().0, 3.0);
    }
}
