//! カラオケ採点の Discord 配線。
//! 元: core/vc/karaoke/entry.py（KaraokeCog の _start / _stop / _score）と
//!     session.py / sink.py（KaraokeSink）/ dsp.py（score_lyrics）
//!
//! 仕組み: 受信基盤（receive.rs）が開始した人の発話を
//! UtteranceBuffer（logic::vc::karaoke）で切り出し、ワーカーが
//! Sarashina ASR で認識して歌詞との一致率で採点し、結果を
//! テキストチャンネルへ投稿する。
//!
//! 既知の差分:
//! - Python 版の ASR はローカル Vosk モデル。Rust 版は文字起こしと同じ
//!   Sarashina ASR を使う（キー未設定時は開始できない）。

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::{ChannelId, CreateWebhook, ExecuteWebhook, GuildId, Webhook};

use crate::features::{Context, Data, Error};
use crate::logic::general::ai::sarashina;
use crate::logic::support::emojis::MUSIC;
use crate::logic::vc::karaoke::{
    is_recognizable, score_lyrics, KaraokeSessionState, UtteranceBuffer, UtteranceEvent,
};
use crate::logic::vc::vc_feature_restore as feature_restore;
use crate::logic::vc::vc_feature_restore::Json as RestoreJson;

/// vc_feature_restore での機能名（元: voice_session の機能名 "karaoke"）。
const FEATURE: &str = "karaoke";

/// カラオケセッション（ギルドごと）。
pub struct KaraokeSession {
    pub state: Mutex<KaraokeSessionState>,
    buffers: Mutex<HashMap<u64, UtteranceBuffer>>,
    /// ASR 待ちの発話（ユーザー, 16kHz 化済み音声）。
    pending: Mutex<VecDeque<(u64, Vec<u8>)>>,
    /// 結果を送るテキストチャンネル。
    pub text_channel_id: u64,
    /// 字幕送信用 Webhook「Karaoke-Lyrics」。
    pub webhook: Webhook,
    /// 歌唱者（開始した本人）の表示名（字幕の投稿者名に使う）。
    pub owner_name: String,
    /// 歌唱者のアバター URL（字幕の投稿アイコンに使う）。
    pub owner_avatar: Option<String>,
    /// ワーカーの世代（停止時に古いワーカーを無効化する）。
    pub generation: u64,
}

impl KaraokeSession {
    /// 受信基盤から 20ms フレームを受け取る（元: KaraokeSink.write）。
    /// 対象は開始した本人のみ（Python 版はセッション所有者の発話を採点）。
    pub fn feed(&self, user_id: u64, frame: &[u8], now: f64) {
        let owner = self.state.lock().unwrap().user_id;
        if user_id != owner {
            return;
        }
        let event = {
            let mut buffers = self.buffers.lock().unwrap();
            let buffer = buffers.entry(user_id).or_default();
            buffer.feed(frame, now)
        };
        let audio = match event {
            Some(UtteranceEvent::Utterance(audio)) | Some(UtteranceEvent::Overflow(audio)) => {
                Some(audio)
            }
            _ => None,
        };
        if let Some(audio) = audio {
            if is_recognizable(&audio) {
                self.pending.lock().unwrap().push_back((user_id, audio));
            }
        }
    }

    /// ASR 待ちの発話を取り出す。
    pub fn take_pending(&self) -> Vec<(u64, Vec<u8>)> {
        self.pending.lock().unwrap().drain(..).collect()
    }
}

/// 採点ワーカー（発話ごとに ASR → 採点 → 投稿）。
async fn worker(
    ctx: serenity::Context,
    state: Arc<super::VcState>,
    guild_id: u64,
    generation: u64,
) {
    loop {
        tokio::time::sleep(Duration::from_millis(300)).await;
        let session = state.karaoke.lock().unwrap().get(&guild_id).cloned();
        let Some(session) = session else {
            return;
        };
        if session.generation != generation {
            return;
        }
        for (_user_id, audio) in session.take_pending() {
            let wav = super::transcription::wav_16k_mono(&audio);
            let recognized = super::transcription::transcribe_audio(&wav).await;
            let Ok(Some(text)) = recognized else {
                continue;
            };
            // 採点はセッション状態へ積む（表示は score / stop のとき。
            // Python 版も採点は _score のオンデマンド表示）。
            {
                let mut session_state = session.state.lock().unwrap();
                let lyrics = session_state.lyrics.clone();
                let result = score_lyrics(&text, &lyrics);
                session_state.add_line_score(result.score);
            }
            // 字幕は Webhook「Karaoke-Lyrics」から歌唱者名義で投稿する
            // （元: session.py の _make_subtitle_sender）。
            let mut execute = ExecuteWebhook::new()
                .content(format!("{MUSIC} {text}"))
                .username(format!("🎤 {}", session.owner_name));
            if let Some(avatar) = &session.owner_avatar {
                execute = execute.avatar_url(avatar);
            }
            let _ = session.webhook.execute(&ctx, false, execute).await;
        }
    }
}

/// 対象チャンネルの Webhook「Karaoke-Lyrics」を取得/作成する
/// （元: session.py の _get_or_create_webhook。作法は文字起こしの
/// 「STT-Transcriber」と同じ find-or-create）。
pub(crate) async fn get_or_create_webhook(
    ctx: &serenity::Context,
    channel_id: ChannelId,
) -> Result<Webhook, Error> {
    let webhooks = channel_id.webhooks(ctx).await?;
    let bot_id = ctx.cache.current_user().id;
    for webhook in webhooks {
        if webhook.name.as_deref() == Some("Karaoke-Lyrics")
            && webhook.user.as_ref().map(|u| u.id) == Some(bot_id)
        {
            return Ok(webhook);
        }
    }
    let webhook = channel_id
        .create_webhook(ctx, CreateWebhook::new("Karaoke-Lyrics"))
        .await?;
    Ok(webhook)
}

/// 再開用スナップショットを保存する（元: karaoke/restore.py の
/// _save_resume_snapshot）。歌唱履歴・採点は保存しない。
fn save_resume_snapshot(
    guild_id: u64,
    voice_channel_id: u64,
    text_channel_id: u64,
    user_id: u64,
    user_display_name: Option<&str>,
    user_name: &str,
    lyrics: &str,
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
            "target_lyrics".to_string(),
            RestoreJson::Str(lyrics.to_string()),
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

/// Bot 再起動後にカラオケを自動再開する（元: restore_after_restart）。
/// 保存済みエントリごとに、人が VC に残っていれば同じお題の新規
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

/// 1ギルド分の再開（元: karaoke/entry.py の _restore_session）。
async fn restore_session(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: u64,
    entry: &RestoreJson,
) -> bool {
    let settings = entry.get("settings");
    if let Some(settings) = settings {
        if !settings.is_obj() {
            return false; // settings が壊れているスナップショットは復旧対象にしない
        }
    }
    let Some(lyrics) = settings
        .and_then(|s| feature_restore::entry_str(s, "target_lyrics"))
        .filter(|l| !l.trim().is_empty())
    else {
        return false;
    };

    let Some(voice_channel_id) = feature_restore::entry_id(entry, "voice_channel_id") else {
        return false;
    };
    let Some(text_channel_id) = feature_restore::entry_id(entry, "text_channel_id") else {
        return false;
    };
    if ctx.cache.guild(GuildId::new(guild_id)).is_none() {
        return false;
    }
    if !channel_has_humans(ctx, guild_id, voice_channel_id) {
        return false;
    }
    if data.vc.karaoke.lock().unwrap().contains_key(&guild_id) {
        return false;
    }
    let user_id = feature_restore::entry_id(entry, "user_id").unwrap_or(0);
    let user_name =
        feature_restore::fallback_user_name(feature_restore::entry_str(entry, "user_name"))
            .to_string();
    let webhook = match get_or_create_webhook(ctx, ChannelId::new(text_channel_id)).await {
        Ok(webhook) => webhook,
        Err(_) => return false,
    };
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
    // 歌唱者（開始者）の表示名とアバターを引き直す。
    let (owner_name, owner_avatar) = ctx
        .cache
        .guild(GuildId::new(guild_id))
        .and_then(|guild| {
            guild
                .voice_states
                .get(&serenity::UserId::new(user_id))
                .and_then(|state| state.member.clone())
                .map(|member| {
                    (
                        member.display_name().to_string(),
                        Some(
                            member
                                .user
                                .avatar_url()
                                .unwrap_or_else(|| member.user.default_avatar_url()),
                        ),
                    )
                })
        })
        .unwrap_or_else(|| (user_name.clone(), None));
    let generation = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let session = Arc::new(KaraokeSession {
        state: Mutex::new(KaraokeSessionState::new(guild_id, user_id, "", lyrics)),
        buffers: Mutex::new(HashMap::new()),
        pending: Mutex::new(VecDeque::new()),
        text_channel_id,
        webhook,
        owner_name,
        owner_avatar,
        generation,
    });
    data.vc.karaoke.lock().unwrap().insert(guild_id, session);
    save_resume_snapshot(
        guild_id,
        voice_channel_id,
        text_channel_id,
        user_id,
        feature_restore::entry_str(entry, "user_name"),
        &user_name,
        lyrics,
    );
    tokio::spawn(worker(ctx.clone(), data.vc.clone(), guild_id, generation));
    let _ = ChannelId::new(text_channel_id)
        .say(
            ctx,
            format!("🎤 カラオケを再開しました！\n\n📜 **お題の歌詞:**\n```\n{lyrics}\n```"),
        )
        .await;
    true
}

/// カラオケ開始（元: _start）。
pub async fn start_impl(ctx: Context<'_>, lyrics: Option<String>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let Some(lyrics) = lyrics.filter(|l| !l.trim().is_empty()) else {
        ctx.send(
            poise::CreateReply::default()
                .content("お題の歌詞を `lyrics` に入れてください。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    };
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
    if ctx
        .data()
        .vc
        .karaoke
        .lock()
        .unwrap()
        .contains_key(&guild_id.get())
    {
        ctx.send(
            poise::CreateReply::default()
                .content("既にカラオケ機能が実行中です。")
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
        "karaoke",
        ctx.author().id.get(),
        &ctx.author().name,
        ctx.channel_id().get(),
    )
    .await
    {
        ctx.say(message).await?;
        return Ok(());
    }
    let webhook = match get_or_create_webhook(ctx.serenity_context(), ctx.channel_id()).await {
        Ok(webhook) => webhook,
        Err(e) => {
            super::release_connection(
                ctx.serenity_context(),
                ctx.data(),
                guild_id.get(),
                Some("karaoke"),
            )
            .await;
            ctx.say(format!(
                "Webhookの取得に失敗しました（Botに「ウェブフックの管理」権限が必要な場合があります）: {e}"
            ))
            .await?;
            return Ok(());
        }
    };
    // 歌唱者の表示名とアバター（字幕の投稿名義に使う）。
    let (owner_name, owner_avatar) = ctx
        .serenity_context()
        .cache
        .guild(guild_id)
        .and_then(|guild| {
            guild
                .voice_states
                .get(&ctx.author().id)
                .and_then(|state| state.member.clone())
                .map(|member| {
                    (
                        member.display_name().to_string(),
                        Some(
                            member
                                .user
                                .avatar_url()
                                .unwrap_or_else(|| member.user.default_avatar_url()),
                        ),
                    )
                })
        })
        .unwrap_or_else(|| (ctx.author().name.clone(), None));
    let generation = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let session = Arc::new(KaraokeSession {
        state: Mutex::new(KaraokeSessionState::new(
            guild_id.get(),
            ctx.author().id.get(),
            "",
            &lyrics,
        )),
        buffers: Mutex::new(HashMap::new()),
        pending: Mutex::new(VecDeque::new()),
        text_channel_id: ctx.channel_id().get(),
        webhook,
        owner_name: owner_name.clone(),
        owner_avatar,
        generation,
    });
    ctx.data()
        .vc
        .karaoke
        .lock()
        .unwrap()
        .insert(guild_id.get(), session);
    // 再開用スナップショットを保存する（元: _save_resume_snapshot）。
    save_resume_snapshot(
        guild_id.get(),
        user_channel.get(),
        ctx.channel_id().get(),
        ctx.author().id.get(),
        Some(owner_name.as_str()),
        &ctx.author().name,
        &lyrics,
    );
    tokio::spawn(worker(
        ctx.serenity_context().clone(),
        ctx.data().vc.clone(),
        guild_id.get(),
        generation,
    ));
    ctx.say(format!(
        "🎤 カラオケを開始しました！\n\n📜 **お題の歌詞:**\n```\n{lyrics}\n```"
    ))
    .await?;
    Ok(())
}

/// カラオケ停止（元: _stop）。最終結果を表示する。
pub async fn stop_impl(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let session = ctx
        .data()
        .vc
        .karaoke
        .lock()
        .unwrap()
        .remove(&guild_id.get());
    let Some(session) = session else {
        ctx.send(
            poise::CreateReply::default()
                .content("カラオケは動作していません。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    };
    feature_restore::clear_feature(FEATURE, guild_id.get() as i64);
    super::release_connection(
        ctx.serenity_context(),
        ctx.data(),
        guild_id.get(),
        Some("karaoke"),
    )
    .await;
    let message = {
        let state = session.state.lock().unwrap();
        if state.line_scores.is_empty() {
            "🎤 カラオケを終了しました（採点された発話はありませんでした）。".to_string()
        } else {
            format!(
                "🎤 カラオケを終了しました。\n🏆 最終結果: **{:.1} 点**（{} 行）",
                state.average_score(),
                state.sung_lines,
            )
        }
    };
    ctx.say(message).await?;
    Ok(())
}

/// 現在の採点状況（元: _score）。
pub async fn score_impl(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let session = ctx
        .data()
        .vc
        .karaoke
        .lock()
        .unwrap()
        .get(&guild_id.get())
        .cloned();
    let Some(session) = session else {
        ctx.send(
            poise::CreateReply::default()
                .content("カラオケは動作していません。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    };
    let message = {
        let state = session.state.lock().unwrap();
        if state.line_scores.is_empty() {
            "🎤 まだ採点された発話がありません。歌ってみてください。".to_string()
        } else {
            let lines: Vec<String> = state
                .line_scores
                .iter()
                .enumerate()
                .map(|(i, s)| format!("{}. {:.1} 点", i + 1, s))
                .collect();
            format!(
                "🎤 **採点状況**（平均 **{:.1} 点**）\n{}",
                state.average_score(),
                lines.join("\n")
            )
        }
    };
    ctx.say(message).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn karaoke_feed_ignores_non_owner() {
        let session = KaraokeSession {
            state: Mutex::new(KaraokeSessionState::new(1, 42, "", "歌詞")),
            buffers: Mutex::new(HashMap::new()),
            pending: Mutex::new(VecDeque::new()),
            text_channel_id: 7,
            webhook: serde_json::from_value(serde_json::json!({
                "id": "1",
                "type": 1,
                "channel_id": "7",
                "token": "test-token"
            }))
            .unwrap(),
            owner_name: "alice".to_string(),
            owner_avatar: None,
            generation: 1,
        };
        // 他人の発話はバッファにも入らない。
        session.feed(99, &[0u8; 3840], 0.0);
        assert!(session.take_pending().is_empty());
        assert!(session.buffers.lock().unwrap().is_empty());
    }
}
