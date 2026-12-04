//! VC カテゴリの Discord 配線（Songbird による音声実行部）。
//! 元: cogs/vc.py（入口の対応表）と core/vc/ 配下の各 entry。
//!
//! Python 版は discord.py の VoiceClient + voice_recv で全機能が1接続を
//! 共有する。Rust 版は Songbird のギルドごとの Call がその役割を持ち、
//! 「誰が・どの機能で使っているか」は core/vc/voice_session.py 相当の
//! ロジック（logic::vc::voice_session::SessionState）で配線側が管理する。
//!
//! 構成:
//! - `voice`: 接続の土台（参加/退出/状態）と /vc パネル・/voice グループ
//! - `music`: /music（再生・キュー・パネル）
//! - `tts`: 読み上げ（開始/停止・1回読み上げ・設定、発言の自動読み上げ）
//! - `rec`: 録音（開始/停止/状態/音程解析）
//! - `transcription`: 文字起こし（Sarashina ASR）
//! - `receive`: Songbird の受信音声を rec / transcription へ配る土台
//! - `globalvc`: グローバルVC（未配線の入口のみ。下記 TODO）
//!
//! TODO（未配線・既知の差分）:
//! - globalvc の音声中継そのもの（サーバー間ミックス/ジッタバッファ）は
//!   未配線。入口は「利用できません」を返す（globalvc.rs 参照）。
//! - voicechanger / karaoke / trigger / saito（ランダム通話）は未配線。
//!   /voice の該当サブコマンドは「利用できません」を返す。
//! - music の seek / speed / eq / spatial / playlist / files は未配線
//!   （Songbird には ffmpeg フィルタ相当の実行部が無いため）。
//! - セッションの再起動復旧（voice_restore / *_restore）は未配線。
//! - パネルは Components V2 ではなく Embed＋ボタン/セレクトで送る
//!   （AGOBOT の既定方針）。

pub mod globalvc;
pub mod music;
pub mod rec;
pub mod receive;
pub mod transcription;
pub mod tts;
pub mod voice;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use poise::serenity_prelude as serenity;
use serenity::{ChannelId, GuildId, UserId};
use songbird::Songbird;

use crate::features::{Data, Error};
use crate::logic::vc::voice_session::{
    busy_message, is_shared_feature, ReleaseOutcome, SessionState, VoiceLease,
};

/// VC 配線全体の共有状態。
pub struct VcState {
    /// 単調時計の起点（経過秒の算出用。Python 版 time.time() の差分用途）。
    started: Instant,
    /// ギルドごとの音声セッション（元: voice_session.VoiceSessionManager）。
    pub sessions: Mutex<HashMap<u64, SessionState>>,
    /// セッションを開始したテキストチャンネル（ギルドごと）。
    pub session_text_channels: Mutex<HashMap<u64, u64>>,
    /// ギルドごとの音楽状態（元: VoiceCog.states）。
    pub music: Mutex<HashMap<u64, Arc<Mutex<music::MusicGuild>>>>,
    /// 読み上げの状態（元: TTSCog の settings / read_channels / queues）。
    pub tts: tts::TtsState,
    /// 録音セッション（元: RecordingCog.sessions）。
    pub rec: Mutex<HashMap<u64, Arc<rec::RecSession>>>,
    /// 文字起こしセッション（元: TranscriptionCog.sessions）。
    pub transcription: Mutex<HashMap<u64, Arc<transcription::TranscriptionSession>>>,
    /// SSRC→ユーザー ID の対応（ギルドごと。受信基盤が更新する）。
    pub ssrc_users: Mutex<HashMap<u64, HashMap<u32, u64>>>,
    /// 受信ハンドラを登録済みのギルド（二重登録防止）。
    pub receive_registered: Mutex<HashSet<u64>>,
    /// Songbird の入力（YoutubeDl / HttpRequest）用 reqwest 0.11 クライアント。
    pub songbird_client: reqwest011::Client,
}

impl VcState {
    pub fn new() -> Self {
        Self {
            started: Instant::now(),
            sessions: Mutex::new(HashMap::new()),
            session_text_channels: Mutex::new(HashMap::new()),
            music: Mutex::new(HashMap::new()),
            tts: tts::TtsState::load(),
            rec: Mutex::new(HashMap::new()),
            transcription: Mutex::new(HashMap::new()),
            ssrc_users: Mutex::new(HashMap::new()),
            receive_registered: Mutex::new(HashSet::new()),
            songbird_client: reqwest011::Client::new(),
        }
    }
}

impl Default for VcState {
    fn default() -> Self {
        Self::new()
    }
}

impl VcState {
    /// 起動からの経過秒（f64）。Python 版の time.time() 差分の代わり。
    pub fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    /// ギルドの音楽状態を取得（無ければ作る）。
    pub fn music_guild(&self, guild_id: u64) -> Arc<Mutex<music::MusicGuild>> {
        let mut map = self.music.lock().unwrap();
        map.entry(guild_id)
            .or_insert_with(|| Arc::new(Mutex::new(music::MusicGuild::default())))
            .clone()
    }
}

/// Songbird マネージャを取得する（main.rs で register 済み）。
pub async fn songbird(ctx: &serenity::Context) -> Option<Arc<Songbird>> {
    songbird::get(ctx).await
}

/// ユーザーが参加しているボイスチャンネル（キャッシュ参照）。
pub fn user_voice_channel(
    ctx: &serenity::Context,
    guild_id: GuildId,
    user_id: UserId,
) -> Option<ChannelId> {
    let guild = ctx.cache.guild(guild_id)?;
    guild
        .voice_states
        .get(&user_id)
        .and_then(|state| state.channel_id)
}

/// Bot が参加しているボイスチャンネル（Songbird の Call 参照）。
pub async fn bot_voice_channel(ctx: &serenity::Context, guild_id: GuildId) -> Option<ChannelId> {
    let manager = songbird(ctx).await?;
    let call = manager.get(guild_id)?;
    let handler = call.lock().await;
    handler.current_channel().map(|c| ChannelId::new(c.0.get()))
}

/// 機能が VC 接続を確保する（元: VoiceSessionManager.acquire）。
///
/// - 未接続なら新規セッションを作って参加する。
/// - 接続済みで同じチャンネルなら、共有機能（music/tts/transcription 等）は
///   リースとしてぶら下がる。共有でない機能が使っている場合は
///   Python 版と同じ「使用中」文を Err で返す。
/// - 別チャンネルに接続中なら、開始者本人だけが移動できる。
#[allow(clippy::too_many_arguments)]
pub async fn acquire_connection(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: u64,
    channel_id: u64,
    feature: &str,
    user_id: u64,
    user_name: &str,
    text_channel_id: u64,
) -> Result<(), String> {
    let state = &data.vc;
    let now = state.now();
    {
        let mut sessions = state.sessions.lock().unwrap();
        match sessions.get_mut(&guild_id) {
            Some(session) => {
                if session.channel_id != Some(channel_id as i64) {
                    // 別チャンネル: 開始者本人以外は移動できない。
                    if session.user_id != user_id as i64 {
                        return Err(busy_message(
                            &session.feature,
                            &session.user_name,
                            &session
                                .shared_leases
                                .iter()
                                .map(|l| l.feature.as_str())
                                .collect::<Vec<_>>(),
                        ));
                    }
                    session.channel_id = Some(channel_id as i64);
                }
                if session.feature != feature {
                    if is_shared_feature(feature) {
                        session.add_lease(VoiceLease {
                            feature: feature.to_string(),
                            user_id: user_id as i64,
                            user_name: user_name.to_string(),
                            started_at: now,
                        });
                    } else if !is_shared_feature(&session.feature) {
                        return Err(busy_message(
                            &session.feature,
                            &session.user_name,
                            &session
                                .shared_leases
                                .iter()
                                .map(|l| l.feature.as_str())
                                .collect::<Vec<_>>(),
                        ));
                    }
                }
            }
            None => {
                sessions.insert(
                    guild_id,
                    SessionState::new(
                        feature,
                        user_id as i64,
                        user_name,
                        Some(channel_id as i64),
                        now,
                    ),
                );
            }
        }
    }
    state
        .session_text_channels
        .lock()
        .unwrap()
        .insert(guild_id, text_channel_id);

    // Songbird 側の実接続（未接続 or 別チャンネルのときだけ join する）。
    let manager = songbird(ctx)
        .await
        .ok_or_else(|| "音声基盤が初期化されていません。".to_string())?;
    let call = manager.get_or_insert(GuildId::new(guild_id));
    let current = {
        let handler = call.lock().await;
        handler.current_channel().map(|c| c.0.get())
    };
    if current != Some(channel_id) {
        let mut handler = call.lock().await;
        handler
            .join(ChannelId::new(channel_id))
            .await
            .map_err(|e| format!("ボイスチャンネルへ接続できませんでした: {e}"))?;
    }
    receive::ensure_receiver_registered(&data.vc, guild_id, &call).await;
    Ok(())
}

/// 機能が VC 接続を手放す（元: VoiceSessionManager.release）。
/// FullRelease のときだけ実際に切断する。戻り値はロジック側の結果。
pub async fn release_connection(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: u64,
    feature: Option<&str>,
) -> ReleaseOutcome {
    let state = &data.vc;
    let outcome = {
        let mut sessions = state.sessions.lock().unwrap();
        match sessions.get_mut(&guild_id) {
            Some(session) => {
                let outcome = session.release(feature);
                if outcome == ReleaseOutcome::FullRelease {
                    sessions.remove(&guild_id);
                }
                outcome
            }
            None => ReleaseOutcome::NotPresent,
        }
    };
    if outcome == ReleaseOutcome::FullRelease {
        state
            .session_text_channels
            .lock()
            .unwrap()
            .remove(&guild_id);
        state.ssrc_users.lock().unwrap().remove(&guild_id);
        if let Some(manager) = songbird(ctx).await {
            let _ = manager.leave(GuildId::new(guild_id)).await;
        }
        // 機能側の後片付け（音楽の再生停止など）。
        music::on_connection_released(data, guild_id);
    }
    outcome
}

/// VC カテゴリの poise コマンド一覧（main.rs の登録用）。
/// /voice のサブコマンドはここで組み立てる（voice.rs の注記参照）。
pub fn commands() -> Vec<poise::Command<Data, Error>> {
    let mut voice_cmd = voice::voice();
    voice_cmd.subcommands = vec![
        voice::connection(),
        voice::studio(),
        voice::effects(),
        voice::community(),
        voice::tts(),
        voice::trigger(),
        voice::global_rooms(),
    ];
    voice_cmd.subcommand_required = true;
    vec![voice::vc(), voice_cmd, music::music()]
}
