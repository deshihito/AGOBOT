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
//! - Python 版に echo 専用の restore.py は無い。再起動復旧は
//!   vc_feature_restore の共通形式（settings = {delay}）で新規に
//!   そろえた（他4機能の restore と同じ流儀）。

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use poise::serenity_prelude as serenity;
use serenity::{ChannelId, GuildId};

use crate::features::{Context, Data, Error};
use crate::logic::vc::vc_feature_restore as feature_restore;
use crate::logic::vc::vc_feature_restore::Json as RestoreJson;

/// vc_feature_restore での機能名（元: voice_session の機能名 "echo"）。
const FEATURE: &str = "echo";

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
    // 再開用スナップショットを保存する（vc_feature_restore の共通形式）。
    save_resume_snapshot(
        guild_id.get(),
        user_channel.get(),
        ctx.channel_id().get(),
        ctx.author().id.get(),
        author_display_name(
            ctx.serenity_context(),
            guild_id.get(),
            ctx.author().id.get(),
        )
        .as_deref(),
        &ctx.author().name,
        delay,
    );
    ctx.say(format!(
        "🗣️ やまびこを開始しました（遅延 `{delay}` 秒）。話した声が遅れて返ってきます。"
    ))
    .await?;
    Ok(())
}

/// 再開用スナップショットを保存する（settings は遅延秒のみ）。
#[allow(clippy::too_many_arguments)]
fn save_resume_snapshot(
    guild_id: u64,
    voice_channel_id: u64,
    text_channel_id: u64,
    user_id: u64,
    user_display_name: Option<&str>,
    user_name: &str,
    delay: f64,
) {
    let entry = feature_restore::build_entry(
        Some(voice_channel_id),
        Some(text_channel_id),
        Some(feature_restore::EntryUser {
            id: Some(user_id),
            display_name: user_display_name,
            name: Some(user_name),
        }),
        RestoreJson::Obj(vec![("delay".to_string(), RestoreJson::Num(delay))]),
    );
    feature_restore::save_feature(FEATURE, guild_id as i64, &entry);
}

/// キャッシュから開始者の表示名を引く。
fn author_display_name(ctx: &serenity::Context, guild_id: u64, user_id: u64) -> Option<String> {
    ctx.cache.guild(GuildId::new(guild_id)).and_then(|guild| {
        guild
            .members
            .get(&serenity::UserId::new(user_id))
            .map(|member| member.display_name().to_string())
    })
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

/// Bot 再起動後にやまびこを自動再開する（vc_feature_restore の共通流儀）。
/// 保存済みエントリごとに、人が VC に残っていれば同じ遅延で新規
/// セッションとして再開する。復旧できないギルドはスナップショットを
/// 掃除する。main.rs の起動フックから呼ばれる想定。
pub async fn restore_after_restart(ctx: &serenity::Context, data: &Data) {
    for (guild_id, entry) in feature_restore::load_feature_entries(FEATURE) {
        if !restore_session(ctx, data, guild_id as u64, &entry).await {
            feature_restore::clear_feature(FEATURE, guild_id);
        }
    }
}

/// 1ギルド分の再開。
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
    if data.vc.echo.lock().unwrap().contains_key(&guild_id) {
        return false;
    }
    let settings = entry.get("settings");
    if let Some(settings) = settings {
        if !settings.is_obj() {
            return false;
        }
    }
    let delay = settings
        .and_then(|s| feature_restore::entry_num(s, "delay"))
        .filter(|d| *d > 0.0)
        .unwrap_or(DEFAULT_DELAY);
    let text_channel_id = feature_restore::entry_id(entry, "text_channel_id").unwrap_or(0);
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
        text_channel_id,
    )
    .await
    .is_err()
    {
        return false;
    }
    if super::live::start_feed(ctx, &data.vc, guild_id, "echo")
        .await
        .is_none()
    {
        super::release_connection(ctx, data, guild_id, Some(FEATURE)).await;
        return false;
    }
    data.vc
        .echo
        .lock()
        .unwrap()
        .insert(guild_id, Arc::new(EchoSession::new(user_id, delay)));
    if text_channel_id != 0 {
        save_resume_snapshot(
            guild_id,
            voice_channel_id,
            text_channel_id,
            user_id,
            feature_restore::entry_str(entry, "user_name"),
            &user_name,
            delay,
        );
    }
    true
}

/// やまびこの停止（元: _echo_impl の stop）。
pub async fn stop_impl(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    feature_restore::clear_feature(FEATURE, guild_id.get() as i64);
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
    // 動作中の設定変更はスナップショットへも反映する。
    feature_restore::update_settings(
        FEATURE,
        guild_id.get() as i64,
        RestoreJson::Obj(vec![("delay".to_string(), RestoreJson::Num(delay))]),
    );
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
