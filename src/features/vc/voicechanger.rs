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

use std::sync::{Arc, Mutex};

use poise::serenity_prelude as serenity;
use serenity::{ChannelId, GuildId};

use crate::features::{Context, Data, Error};
use crate::logic::vc::vc_feature_restore as feature_restore;
use crate::logic::vc::vc_feature_restore::Json as RestoreJson;
use crate::logic::vc::voicechanger::{
    resolve_buffer, PitchShifter, WaitAndConnectSource, DEFAULT_MAX_BUFFER_MS,
    DEFAULT_TARGET_BUFFER_MS,
};

/// vc_feature_restore での機能名（元: voice_session の機能名 "changer"）。
const FEATURE: &str = "changer";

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
                // 動作中の設定変更はスナップショットへも反映する
                // （元: session.py の vc_feature_restore.update_settings）。
                feature_restore::update_settings(
                    FEATURE,
                    guild_id.get() as i64,
                    settings_json(session),
                );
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
    let session = Arc::new(ChangerSession::new(
        ctx.author().id.get(),
        pitch,
        target,
        resolved_max,
    ));
    ctx.data()
        .vc
        .changer
        .lock()
        .unwrap()
        .insert(guild_id.get(), session.clone());
    // 再開用スナップショットを保存する（元: _save_resume_snapshot）。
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
        &session,
    );
    ctx.say(format!(
        "🎛️ ボイスチェンジャーを開始しました。\n🎵 ピッチ: `{pitch:+.1}` 半音\n📦 バッファ: 目標 `{target:.0}` ms / 上限 `{resolved_max:.0}` ms"
    ))
    .await?;
    Ok(())
}

/// セッション設定のスナップショット用 JSON（元: restore.py の settings）。
fn settings_json(session: &ChangerSession) -> RestoreJson {
    let (semitones, target_ms, max_ms) = session.settings();
    RestoreJson::Obj(vec![
        ("semitones".to_string(), RestoreJson::Num(semitones)),
        ("target_buffer_ms".to_string(), RestoreJson::Num(target_ms)),
        ("max_buffer_ms".to_string(), RestoreJson::Num(max_ms)),
    ])
}

/// 再開用スナップショットを保存する（元: voicechanger/restore.py の
/// _save_resume_snapshot）。変換中バッファや統計は保存しない。
fn save_resume_snapshot(
    guild_id: u64,
    voice_channel_id: u64,
    text_channel_id: u64,
    user_id: u64,
    user_display_name: Option<&str>,
    user_name: &str,
    session: &ChangerSession,
) {
    let entry = feature_restore::build_entry(
        Some(voice_channel_id),
        Some(text_channel_id),
        Some(feature_restore::EntryUser {
            id: Some(user_id),
            display_name: user_display_name,
            name: Some(user_name),
        }),
        settings_json(session),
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

/// Bot 再起動後にボイスチェンジャーを自動再開する
/// （元: restore_after_restart）。保存済みエントリごとに、人が VC に
/// 残っていれば同じ設定の新規セッションとして再開する。復旧できない
/// ギルドはスナップショットを掃除する。main.rs の起動フックから
/// 呼ばれる想定。
pub async fn restore_after_restart(ctx: &serenity::Context, data: &Data) {
    for (guild_id, entry) in feature_restore::load_feature_entries(FEATURE) {
        if !restore_session(ctx, data, guild_id as u64, &entry).await {
            feature_restore::clear_feature(FEATURE, guild_id);
        }
    }
}

/// 1ギルド分の再開（元: voicechanger/restore.py の _restore_session）。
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
    if data.vc.changer.lock().unwrap().contains_key(&guild_id) {
        return false;
    }
    let settings = entry.get("settings");
    if let Some(settings) = settings {
        if !settings.is_obj() {
            return false; // settings が壊れているスナップショットは復旧対象にしない
        }
    }
    let pitch = settings
        .and_then(|s| feature_restore::entry_num(s, "semitones"))
        .unwrap_or(0.0);
    let (target, resolved_max) = {
        let target_in = settings.and_then(|s| feature_restore::entry_num(s, "target_buffer_ms"));
        let max_in = settings.and_then(|s| feature_restore::entry_num(s, "max_buffer_ms"));
        if target_in.is_none() && max_in.is_none() {
            (DEFAULT_TARGET_BUFFER_MS, DEFAULT_MAX_BUFFER_MS)
        } else {
            match resolve_buffer(DEFAULT_TARGET_BUFFER_MS, target_in, max_in) {
                Ok(pair) => pair,
                Err(_) => (DEFAULT_TARGET_BUFFER_MS, DEFAULT_MAX_BUFFER_MS),
            }
        }
    };
    let text_channel_id = feature_restore::entry_id(entry, "text_channel_id");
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
        text_channel_id.unwrap_or(0),
    )
    .await
    .is_err()
    {
        return false;
    }
    if super::live::start_feed(ctx, &data.vc, guild_id, "changer")
        .await
        .is_none()
    {
        super::release_connection(ctx, data, guild_id, Some(FEATURE)).await;
        return false;
    }
    let session = Arc::new(ChangerSession::new(user_id, pitch, target, resolved_max));
    data.vc
        .changer
        .lock()
        .unwrap()
        .insert(guild_id, session.clone());
    if let Some(text_channel_id) = text_channel_id {
        save_resume_snapshot(
            guild_id,
            voice_channel_id,
            text_channel_id,
            user_id,
            feature_restore::entry_str(entry, "user_name"),
            &user_name,
            &session,
        );
        let _ = ChannelId::new(text_channel_id)
            .say(ctx, "🎙️ ボイスチェンジャーを再開しました。")
            .await;
    }
    true
}

/// 停止（元: _changer_impl の stop）。
pub async fn stop_impl(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    feature_restore::clear_feature(FEATURE, guild_id.get() as i64);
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
