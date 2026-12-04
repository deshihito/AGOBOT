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
//! - Python 版は Webhook で字幕風に投稿する。Rust 版は通常メッセージ。
//! - セッションの再起動復旧（restore.py）は未配線。

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::{ChannelId, CreateMessage};

use crate::features::{Context, Error};
use crate::logic::general::ai::sarashina;
use crate::logic::vc::karaoke::{
    is_recognizable, score_lyrics, KaraokeSessionState, UtteranceBuffer, UtteranceEvent,
};

/// カラオケセッション（ギルドごと）。
pub struct KaraokeSession {
    pub state: Mutex<KaraokeSessionState>,
    buffers: Mutex<HashMap<u64, UtteranceBuffer>>,
    /// ASR 待ちの発話（ユーザー, 16kHz 化済み音声）。
    pending: Mutex<VecDeque<(u64, Vec<u8>)>>,
    /// 結果を送るテキストチャンネル。
    pub text_channel_id: u64,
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
        for (user_id, audio) in session.take_pending() {
            let wav = super::transcription::wav_16k_mono(&audio);
            let recognized = super::transcription::transcribe_audio(&wav).await;
            let Ok(Some(text)) = recognized else {
                continue;
            };
            let (score, average, sung) = {
                let mut session_state = session.state.lock().unwrap();
                let lyrics = session_state.lyrics.clone();
                let result = score_lyrics(&text, &lyrics);
                session_state.add_line_score(result.score);
                (
                    result,
                    session_state.average_score(),
                    session_state.sung_lines,
                )
            };
            let _ = ChannelId::new(session.text_channel_id)
                .send_message(
                    &ctx,
                    CreateMessage::new().content(format!(
                        "🎤 <@{user_id}> 「{}」\n{} **{:.1} 点**（{} 行目 / 平均 {:.1} 点）",
                        text.chars().take(100).collect::<String>(),
                        score.label,
                        score.score,
                        sung,
                        average,
                    )),
                )
                .await;
        }
    }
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
        generation,
    });
    ctx.data()
        .vc
        .karaoke
        .lock()
        .unwrap()
        .insert(guild_id.get(), session);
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
            generation: 1,
        };
        // 他人の発話はバッファにも入らない。
        session.feed(99, &[0u8; 3840], 0.0);
        assert!(session.take_pending().is_empty());
        assert!(session.buffers.lock().unwrap().is_empty());
    }
}
