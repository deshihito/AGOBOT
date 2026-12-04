//! やまびこ（エコー）の Discord 配線。
//! 元: core/vc/rec/echo.py（EchoMixin の _echo_impl / _echo_start）
//!
//! 仕組み: 受信基盤（receive.rs）が全員の音声をミックスして遅延キューへ
//! 入れ、期限が来た分をライブフィード（live.rs、キー "echo"）へ流す。
//! Python 版は RecordingSink が受けた音声を遅延再生する。
//!
//! 既知の差分:
//! - Python 版の遅延は sink 内のバッファで厳密に管理される。Rust 版は
//!   VoiceTick（20ms）単位の遅延キューで近似する。
//! - セッションの再起動復旧（vc_feature_restore）は未配線。

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use crate::features::{Context, Error};

/// 既定の遅延（秒。元: _echo_impl の delay 既定 2.0）。
pub const DEFAULT_DELAY: f64 = 2.0;

/// やまびこセッション（ギルドごと）。
pub struct EchoSession {
    /// 開始したユーザー。
    pub owner_id: u64,
    /// 遅延（秒）。
    pub delay: Mutex<f64>,
    /// (再生予定時刻, PCM) の遅延キュー。
    queue: Mutex<VecDeque<(f64, Vec<u8>)>>,
}

impl EchoSession {
    pub fn new(owner_id: u64, delay: f64) -> Self {
        Self {
            owner_id,
            delay: Mutex::new(delay),
            queue: Mutex::new(VecDeque::new()),
        }
    }

    pub fn delay(&self) -> f64 {
        *self.delay.lock().unwrap()
    }

    pub fn set_delay(&self, delay: f64) {
        *self.delay.lock().unwrap() = delay;
    }

    /// ミックス済み PCM を遅延キューへ入れる（受信基盤から呼ばれる）。
    pub fn feed(&self, pcm: &[u8], now: f64) {
        let at = now + self.delay();
        self.queue.lock().unwrap().push_back((at, pcm.to_vec()));
    }

    /// 再生時刻が来た PCM を取り出す（受信基盤から呼ばれる）。
    pub fn drain_due(&self, now: f64) -> Vec<u8> {
        let mut queue = self.queue.lock().unwrap();
        let mut out = Vec::new();
        while let Some((at, _)) = queue.front() {
            if *at > now {
                break;
            }
            let (_, pcm) = queue.pop_front().unwrap();
            out.extend_from_slice(&pcm);
        }
        out
    }
}

/// やまびこの開始（元: _echo_start）。
pub async fn start_impl(ctx: Context<'_>, delay: Option<f64>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let delay = delay.unwrap_or(DEFAULT_DELAY);
    if delay <= 0.0 {
        ctx.send(
            poise::CreateReply::default()
                .content("遅延時間は 0 秒より大きく設定してください。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    if ctx
        .data()
        .vc
        .echo
        .lock()
        .unwrap()
        .contains_key(&guild_id.get())
    {
        ctx.send(
            poise::CreateReply::default()
                .content("既にやまびこが実行中です。")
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
        "echo",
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
        "echo",
    )
    .await
    .is_none()
    {
        ctx.say("やまびこの再生を開始できませんでした。").await?;
        return Ok(());
    }
    ctx.data().vc.echo.lock().unwrap().insert(
        guild_id.get(),
        Arc::new(EchoSession::new(ctx.author().id.get(), delay)),
    );
    ctx.say(format!(
        "🗣️ やまびこを開始しました（遅延 `{delay}` 秒）。話した声が遅れて返ってきます。"
    ))
    .await?;
    Ok(())
}

/// やまびこの停止（元: _echo_impl の stop）。
pub async fn stop_impl(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    if ctx
        .data()
        .vc
        .echo
        .lock()
        .unwrap()
        .remove(&guild_id.get())
        .is_none()
    {
        ctx.send(
            poise::CreateReply::default()
                .content("やまびこは動作していません。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    super::live::stop_feed(&ctx.data().vc, guild_id.get(), "echo");
    super::release_connection(
        ctx.serenity_context(),
        ctx.data(),
        guild_id.get(),
        Some("echo"),
    )
    .await;
    ctx.say("🛑 やまびこを停止しました。").await?;
    Ok(())
}

/// 遅延の変更（元: _echo_impl の delay）。
pub async fn delay_impl(ctx: Context<'_>, delay: Option<f64>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let session = ctx
        .data()
        .vc
        .echo
        .lock()
        .unwrap()
        .get(&guild_id.get())
        .cloned();
    let Some(session) = session else {
        ctx.send(
            poise::CreateReply::default()
                .content("やまびこは動作していません。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    };
    let Some(delay) = delay.filter(|d| *d > 0.0) else {
        ctx.send(
            poise::CreateReply::default()
                .content("遅延時間は 0 秒より大きく設定してください。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    };
    session.set_delay(delay);
    ctx.say(format!(
        "⏱️ やまびこの遅延時間を `{delay}` 秒に変更しました。"
    ))
    .await?;
    Ok(())
}

/// 状態表示（元: _echo_impl の status）。
pub async fn status_impl(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let session = ctx
        .data()
        .vc
        .echo
        .lock()
        .unwrap()
        .get(&guild_id.get())
        .cloned();
    match session {
        Some(session) => {
            ctx.say(format!(
                "🗣️ **やまびこ動作中**\n⏱️ 遅延時間: `{}`秒",
                session.delay()
            ))
            .await?;
        }
        None => {
            ctx.say("⏸️ やまびこ停止中").await?;
        }
    }
    Ok(())
}

/// action 文字列での振り分け（/vc パネル用。元: hub の echo 系）。
pub async fn dispatch(ctx: Context<'_>, action: &str, delay: Option<f64>) -> Result<(), Error> {
    match action {
        "start" => start_impl(ctx, delay).await,
        "stop" => stop_impl(ctx).await,
        "delay" => delay_impl(ctx, delay).await,
        _ => status_impl(ctx).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delay_queue_releases_after_delay() {
        let session = EchoSession::new(1, 2.0);
        session.feed(b"abcd", 10.0);
        assert!(session.drain_due(11.9).is_empty());
        assert_eq!(session.drain_due(12.0), b"abcd".to_vec());
        assert!(session.drain_due(13.0).is_empty());
    }

    #[test]
    fn delay_change_applies_to_new_audio() {
        let session = EchoSession::new(1, 2.0);
        session.set_delay(0.5);
        session.feed(b"xy", 0.0);
        assert!(session.drain_due(0.4).is_empty());
        assert_eq!(session.drain_due(0.5), b"xy".to_vec());
    }
}
