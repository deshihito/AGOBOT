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
//! - `music`: /music（再生・キュー・パネル、seek/playlist/history/autoplay）
//! - `tts`: 読み上げ（開始/停止・1回読み上げ・設定、発言の自動読み上げ）
//! - `rec`: 録音（開始/停止/状態/音程解析）
//! - `transcription`: 文字起こし（Sarashina ASR）
//! - `receive`: Songbird の受信音声を各機能へ配る土台
//! - `live`: ライブ PCM 注入（受信音声の加工・中継の再生口）
//! - `echo`: やまびこ（遅延再生）
//! - `voicechanger`: ボイスチェンジャー（ピッチ変換）
//! - `karaoke`: カラオケ採点（Sarashina ASR）
//! - `radio`: 24/7 ラジオ（スーパーバイザー付き）
//! - `trigger`: 音声トリガー（単語→音声再生）
//! - `saito`: ランダム通話（サーバー間マッチング・中継）
//! - `globalvc`: グローバルVC（ルーム制のサーバー間中継）
//! - `auto_start`: セッション新規作成時の機能自動開始
//!
//! TODO（未配線・既知の差分）:
//! - music の speed / eq / spatial / files は未配線（Songbird には
//!   ffmpeg フィルタ相当の実行部が無いため）。
//! - セッションの再起動復旧（voice_restore / *_restore）は未配線。
//! - パネルは Components V2 ではなく Embed＋ボタン/セレクトで送る
//!   （AGOBOT の既定方針）。

pub mod auto_start;
pub mod echo;
pub mod globalvc;
pub mod karaoke;
pub mod live;
pub mod music;
pub mod radio;
pub mod rec;
pub mod receive;
pub mod saito;
pub mod transcription;
pub mod trigger;
pub mod tts;
pub mod voice;
pub mod voicechanger;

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
    /// 再生履歴（元: history.py の MusicHistoryStore。メモリ上のみ）。
    pub music_history: Mutex<crate::logic::vc::music::MusicHistoryStore>,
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
    /// ライブ PCM フィード（ギルド, 機能キー）→ バッファ＋ハンドル。
    pub live_feeds: Mutex<HashMap<(u64, String), live::LiveFeed>>,
    /// 音声中継タップ（送信元ギルド → タップ群。saito / globalvc 用）。
    pub relays: Mutex<HashMap<u64, Vec<Arc<live::RelayTap>>>>,
    /// やまびこセッション（ギルドごと）。
    pub echo: Mutex<HashMap<u64, Arc<echo::EchoSession>>>,
    /// ボイスチェンジャーセッション（ギルドごと）。
    pub changer: Mutex<HashMap<u64, Arc<voicechanger::ChangerSession>>>,
    /// カラオケセッション（ギルドごと）。
    pub karaoke: Mutex<HashMap<u64, Arc<karaoke::KaraokeSession>>>,
    /// ラジオの実行状態（ギルドごと）。
    pub radio: Mutex<HashMap<u64, radio::RadioGuild>>,
    /// ラジオのスーパーバイザーを起動済みか。
    pub radio_supervisor: Mutex<bool>,
    /// 音声トリガーの保存（ディスク遅延ロード）。
    pub triggers: trigger::TriggerStore,
    /// ランダム通話のマッチング状態。
    pub match_state: Mutex<saito::MatchState>,
    /// グローバルVCの状態。
    pub gvc: Mutex<globalvc::GvcState>,
    /// 自動開始の自前開始控え（元: auto_start.note_self_started）。
    pub auto_start_notes: Mutex<crate::logic::vc::auto_start::SelfStartedNotes>,
}

impl VcState {
    pub fn new() -> Self {
        Self {
            started: Instant::now(),
            sessions: Mutex::new(HashMap::new()),
            session_text_channels: Mutex::new(HashMap::new()),
            music: Mutex::new(HashMap::new()),
            music_history: Mutex::new(crate::logic::vc::music::MusicHistoryStore::new(0.0)),
            tts: tts::TtsState::load(),
            rec: Mutex::new(HashMap::new()),
            transcription: Mutex::new(HashMap::new()),
            ssrc_users: Mutex::new(HashMap::new()),
            receive_registered: Mutex::new(HashSet::new()),
            songbird_client: reqwest011::Client::new(),
            live_feeds: Mutex::new(HashMap::new()),
            relays: Mutex::new(HashMap::new()),
            echo: Mutex::new(HashMap::new()),
            changer: Mutex::new(HashMap::new()),
            karaoke: Mutex::new(HashMap::new()),
            radio: Mutex::new(HashMap::new()),
            radio_supervisor: Mutex::new(false),
            triggers: trigger::TriggerStore::new(),
            match_state: Mutex::new(saito::MatchState::new()),
            gvc: Mutex::new(globalvc::GvcState::new()),
            auto_start_notes: Mutex::new(crate::logic::vc::auto_start::SelfStartedNotes::new()),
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
    let mut fresh = false;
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
                fresh = true;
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
    if fresh {
        // 新規セッションのときだけ自動開始を発動する
        // （元: auto_start.on_fresh_session）。
        auto_start::on_fresh_session(
            ctx,
            data,
            guild_id,
            channel_id,
            user_id,
            user_name,
            text_channel_id,
        )
        .await;
    }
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
        cleanup_guild_audio(state, guild_id);
        if let Some(manager) = songbird(ctx).await {
            let _ = manager.leave(GuildId::new(guild_id)).await;
        }
        // 機能側の後片付け（音楽の再生停止など）。
        music::on_connection_released(data, guild_id);
    }
    outcome
}

/// 接続の全解放に伴う機能側セッションの後片付け
/// （やまびこ/ボイチェン/カラオケ/ラジオ/ライブフィード）。
pub fn cleanup_guild_audio(state: &Arc<VcState>, guild_id: u64) {
    // 再起動復旧スナップショットも消す（元: 各 Cog の cleanup で
    // vc_feature_restore.clear_feature を呼ぶ作法、バッチ BR）。
    for feature in ["karaoke", "record", "transcribe", "changer", "echo"] {
        crate::logic::vc::vc_feature_restore::clear_feature(feature, guild_id as i64);
    }
    state.echo.lock().unwrap().remove(&guild_id);
    state.changer.lock().unwrap().remove(&guild_id);
    state.karaoke.lock().unwrap().remove(&guild_id);
    state.relays.lock().unwrap().remove(&guild_id);
    {
        let mut radios = state.radio.lock().unwrap();
        if let Some(entry) = radios.get_mut(&guild_id) {
            entry.logic.desired = false;
            entry
                .alive
                .store(false, std::sync::atomic::Ordering::SeqCst);
            if let Some(handle) = entry.handle.take() {
                let _ = handle.stop();
            }
        }
    }
    let feed_keys: Vec<String> = state
        .live_feeds
        .lock()
        .unwrap()
        .keys()
        .filter(|(gid, _)| *gid == guild_id)
        .map(|(_, key)| key.clone())
        .collect();
    for key in feed_keys {
        live::stop_feed(state, guild_id, &key);
    }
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
