//! 音声受信の共通基盤（Songbird の VoiceTick を録音・文字起こしへ配る）。
//! 元: discord.ext.voice_recv の sink 受け口
//!     （core/vc/rec/sink.py / core/vc/transcription/sink.py /
//!       core/vc/voice_recv_patch.py）
//!
//! Python 版は voice_recv の sink が話者ごとの PCM を受け取る。Rust 版は
//! Songbird の `receive` 機能で、接続ごとに `ReceiverHandler` を1つ登録し、
//! SSRC→ユーザーの対応付け（SpeakingStateUpdate）と復号済み PCM
//! （VoiceTick、48kHz ステレオ 16bit）を、録音セッションと文字起こし
//! セッションの両方へ流す。どちらも動いていないギルドでは即座に捨てる。

use std::sync::Arc;

use songbird::events::{Event, EventContext, EventHandler};
use songbird::model::payload::Speaking;
use songbird::Call;
use tokio::sync::Mutex as AsyncMutex;

use super::VcState;
use crate::logic::vc::transcription::BYTES_PER_FRAME as TRANSCRIPTION_FRAME_BYTES;

/// 接続（Call）へ受信ハンドラを登録する。同じギルドで二重に登録すると
/// 音声が二重に流れるため、VcState のフラグで1回だけに制限する。
pub async fn ensure_receiver_registered(
    state: &Arc<VcState>,
    guild_id: u64,
    call: &Arc<AsyncMutex<Call>>,
) {
    {
        let mut registered = state.receive_registered.lock().unwrap();
        if !registered.insert(guild_id) {
            return;
        }
    }
    let handler = ReceiverHandler {
        state: state.clone(),
        guild_id,
    };
    let mut call = call.lock().await;
    call.add_global_event(
        Event::Core(songbird::events::CoreEvent::SpeakingStateUpdate),
        handler.clone(),
    );
    call.add_global_event(Event::Core(songbird::events::CoreEvent::VoiceTick), handler);
}

/// Songbird の受信イベントを受けて VcState 側のセッションへ流すハンドラ。
#[derive(Clone)]
pub struct ReceiverHandler {
    state: Arc<VcState>,
    guild_id: u64,
}

#[async_trait::async_trait]
impl EventHandler for ReceiverHandler {
    async fn act(&self, ctx: &EventContext<'_>) -> Option<Event> {
        match ctx {
            EventContext::SpeakingStateUpdate(speaking) => {
                self.on_speaking_update(speaking);
            }
            EventContext::VoiceTick(tick) => {
                self.on_voice_tick(tick);
            }
            _ => {}
        }
        None
    }
}

impl ReceiverHandler {
    fn on_speaking_update(&self, speaking: &Speaking) {
        let Some(user_id) = speaking.user_id else {
            return;
        };
        let user_id: u64 = user_id.0;
        let mut map = self.state.ssrc_users.lock().unwrap();
        map.entry(self.guild_id)
            .or_default()
            .insert(speaking.ssrc, user_id);
    }

    fn on_voice_tick(&self, tick: &songbird::events::context_data::VoiceTick) {
        // どの機能も動いていなければ何もしない（復号コストのみ）。
        let rec_session = self.state.rec.lock().unwrap().get(&self.guild_id).cloned();
        let transcription_session = self
            .state
            .transcription
            .lock()
            .unwrap()
            .get(&self.guild_id)
            .cloned();
        let echo_session = self.state.echo.lock().unwrap().get(&self.guild_id).cloned();
        let changer_session = self
            .state
            .changer
            .lock()
            .unwrap()
            .get(&self.guild_id)
            .cloned();
        let karaoke_session = self
            .state
            .karaoke
            .lock()
            .unwrap()
            .get(&self.guild_id)
            .cloned();
        let relay_taps = self
            .state
            .relays
            .lock()
            .unwrap()
            .get(&self.guild_id)
            .cloned()
            .unwrap_or_default();
        let gvc_peers = {
            let gvc = self.state.gvc.lock().unwrap();
            gvc.room_peers(self.guild_id)
        };
        if rec_session.is_none()
            && transcription_session.is_none()
            && echo_session.is_none()
            && changer_session.is_none()
            && karaoke_session.is_none()
            && relay_taps.is_empty()
            && gvc_peers.is_empty()
        {
            return;
        }
        let now = self.state.now();
        let user_by_ssrc: std::collections::HashMap<u32, u64> = self
            .state
            .ssrc_users
            .lock()
            .unwrap()
            .get(&self.guild_id)
            .cloned()
            .unwrap_or_default();

        // 話者ごとの PCM を集める。
        let mut per_user: Vec<(u64, Vec<u8>)> = Vec::new();
        for (ssrc, data) in &tick.speaking {
            let Some(user_id) = user_by_ssrc.get(ssrc).copied() else {
                continue;
            };
            let Some(decoded) = &data.decoded_voice else {
                continue;
            };
            if decoded.is_empty() {
                continue;
            }
            // i16（ネイティブエンディアン = 実質リトルエンディアン）を
            // リトルエンディアンのバイト列へ変換する。
            let mut pcm = Vec::with_capacity(decoded.len() * 2);
            for sample in decoded {
                pcm.extend_from_slice(&sample.to_le_bytes());
            }
            per_user.push((user_id, pcm));
        }
        if per_user.is_empty() {
            return;
        }

        for (user_id, pcm) in &per_user {
            if let Some(session) = &rec_session {
                session.feed(*user_id, pcm, now);
            }
            if let Some(session) = &transcription_session {
                // UserAudioBuffer は 20ms フレーム単位で受けるため、
                // tick の PCM をフレーム長に切り分けて渡す。
                for frame in pcm.chunks(TRANSCRIPTION_FRAME_BYTES) {
                    session.feed(*user_id, frame, now);
                }
            }
            if let Some(session) = &karaoke_session {
                for frame in pcm.chunks(TRANSCRIPTION_FRAME_BYTES) {
                    session.feed(*user_id, frame, now);
                }
            }
            if let Some(session) = &changer_session {
                if let Some(processed) = session.feed(*user_id, pcm) {
                    if let Some(samples) =
                        super::live::feed_samples(&self.state, self.guild_id, "changer")
                    {
                        samples.push_i16_pcm(&processed);
                    }
                }
            }
        }

        // やまびこ: 全員の声をミックスして遅延キューへ入れ、期限分を流す。
        if let Some(session) = &echo_session {
            let frames: Vec<&[u8]> = per_user.iter().map(|(_, pcm)| pcm.as_slice()).collect();
            let mixed = crate::logic::vc::globalvc::mix_pcm_frames(&frames);
            session.feed(&mixed, now);
            let due = session.drain_due(now);
            if !due.is_empty() {
                if let Some(samples) = super::live::feed_samples(&self.state, self.guild_id, "echo")
                {
                    samples.push_i16_pcm(&due);
                }
            }
        }

        // ランダム通話の中継タップ（saito）。
        for tap in &relay_taps {
            let mixed_out = {
                let mut mixer = tap.mixer.lock().unwrap();
                for (user_id, pcm) in &per_user {
                    mixer.write_pcm(pcm, *user_id, now);
                }
                mixer.read(now)
            };
            if !mixed_out.is_empty() {
                if let Some(samples) =
                    super::live::feed_samples(&self.state, tap.dest_guild, &tap.dest_key)
                {
                    samples.push_i16_pcm(&mixed_out);
                }
            }
        }

        // グローバルVC: ルーム参加中の他ギルドへミックスを中継する。
        if !gvc_peers.is_empty() {
            let mut outputs: Vec<(u64, Vec<u8>)> = Vec::new();
            {
                let mut gvc = self.state.gvc.lock().unwrap();
                for peer in &gvc_peers {
                    let mixer = gvc.mixers.entry((self.guild_id, *peer)).or_default();
                    for (user_id, pcm) in &per_user {
                        mixer.write_pcm(pcm, *user_id, now);
                    }
                    let out = mixer.read(now);
                    if !out.is_empty() {
                        outputs.push((*peer, out));
                    }
                }
            }
            for (peer, out) in outputs {
                if let Some(samples) = super::live::feed_samples(&self.state, peer, "gvc") {
                    samples.push_i16_pcm(&out);
                }
            }
        }
    }
}
