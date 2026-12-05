//! 音楽再生の Discord 配線（Songbird 実行部）。
//! 元: core/vc/music/entry.py（VoiceCog の合成）と配下の各モジュール
//!     （connection.py / playback.py / search.py / sources.py / loader.py /
//!       panel.py / ui.py / state.py）
//!
//! 呼び出し形態は Python 版どおり `/music`（アクション選択式）。
//! 曲の解決は yt-dlp の CLI を外部プロセスとして起動して行う
//! （Python 版は yt_dlp ライブラリで extract_info する。その CLI 相当）。
//! キューには一時ストリーム URL ではなくページ URL を保持し、再生時に
//! Songbird の YoutubeDl 入力が再解決する（Python 版 check_queue と同じ）。
//!
//! 既知の差分:
//! - speed / eq / files は実装済み（speed・eq は ffmpeg フィルタ経路＝
//!   RawAdapter への PCM 供給、files はチャンネル内添付の ID 一覧）。
//! - 立体音響（spatial）の DSP 本体は logic::vc::spatial に移植済みで、
//!   eq='spatial' の曲は ffmpeg の s16le 出力を SpatialPipeSource で
//!   フレーム変換してから流す（元: spatial.py の
//!   PythonSpatialAudioSource が FFmpegPCMAudio を包む形と同等）。
//!   速度は従来どおり ffmpeg の atempo、音量はアダプタ側で毎フレーム
//!   適用する（Python 版が state を毎回読むのと同じ）。
//! - Spotify プレイリストは認証不要の埋め込みページ（open.spotify.com
//!   の embed）から曲目を取り、YouTube 検索キューへ変換して展開する
//!   （原本は spotify_scraper 経由）。YouTube / SoundCloud の
//!   プレイリストは yt-dlp の flat 抽出で展開する。
//! - 再生履歴は `data/music_history.json` へ永続化する（原本 history.py
//!   と同じ保存形式・flush 間隔。読み込みは初回利用時に遅延で行う）。
//! - 再起動復旧（restore.py）: 再生開始・停止・キュー投入などの節目で
//!   `data/voice_restore.json` の "music" セクションへスナップショットを
//!   保存し、起動時は [`restore_music_after_restart`] が「人が残っている
//!   VC」へ通知なしで復旧する（main.rs からの呼び出し配線が前提）。
//!   原本の30秒定期保存ループに相当する入口として
//!   [`save_all_music_snapshots`] も用意してある。
//! - パネルは Components V2 ではなく Embed＋ボタンで送る（既定方針）。

use std::collections::{HashSet, VecDeque};
use std::sync::Arc;
use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::{
    ChannelId, CreateActionRow, CreateButton, CreateEmbed, CreateMessage, CreateSelectMenu,
    CreateSelectMenuKind, CreateSelectMenuOption, GuildId,
};
use songbird::events::TrackEvent;
use songbird::input::{HttpRequest, Input, YoutubeDl};
use songbird::tracks::TrackHandle;
use tokio::sync::mpsc;

use crate::features::{Context, Data, Error};
use crate::logic::vc::music::{
    deserialize_music_state, format_search_duration, select_autoplay_candidate,
    serialize_music_state, serialize_personal_playlist, source_kind, spotify_embed_url,
    spotify_queue_entry, track_key, AutoplayRng, CurrentTrack, Json as MusicJson, MusicStateView,
    QueueItem, MAX_CONSECUTIVE_AUTO, MAX_PLAYLIST_ITEMS, MAX_QUEUE_SIZE,
};
use crate::shared::http::{HttpRequest as SharedHttpRequest, HttpTransport, ReqwestTransport};

/// /music のアクション（元: VoiceCog.MUSIC_ACTIONS）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, poise::ChoiceParameter)]
pub enum MusicAction {
    #[name = "再生"]
    #[name = "play"]
    Play,
    #[name = "操作パネル"]
    #[name = "panel"]
    Panel,
    #[name = "一時停止/再開"]
    #[name = "pause"]
    Pause,
    #[name = "スキップ"]
    #[name = "skip"]
    Skip,
    #[name = "停止"]
    #[name = "stop"]
    Stop,
    #[name = "シーク"]
    #[name = "seek"]
    Seek,
    #[name = "キュー表示"]
    #[name = "queue"]
    Queue,
    #[name = "ループ"]
    #[name = "loop"]
    Loop,
    #[name = "シャッフル切替"]
    #[name = "shuffle"]
    Shuffle,
    #[name = "音量"]
    #[name = "volume"]
    Volume,
    #[name = "再生速度"]
    #[name = "speed"]
    Speed,
    #[name = "EQ"]
    #[name = "eq"]
    Eq,
    #[name = "立体音響"]
    #[name = "spatial"]
    Spatial,
    #[name = "検索"]
    #[name = "search"]
    Search,
    #[name = "プレイリスト"]
    #[name = "playlist"]
    Playlist,
    #[name = "音声ファイルID一覧"]
    #[name = "files"]
    Files,
}

/// ループのモード（元: LOOP_CHOICES の値）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LoopMode {
    #[default]
    Off,
    Track,
    Queue,
}

impl LoopMode {
    pub fn label(self) -> &'static str {
        match self {
            LoopMode::Off => "OFF",
            LoopMode::Track => "1曲を繰り返す",
            LoopMode::Queue => "キュー全体を繰り返す",
        }
    }
    pub fn next(self) -> Self {
        match self {
            LoopMode::Off => LoopMode::Track,
            LoopMode::Track => LoopMode::Queue,
            LoopMode::Queue => LoopMode::Off,
        }
    }
}

/// キューの1曲（元: state['queue'] の要素＋ queue_requesters）。
#[derive(Debug, Clone)]
pub struct MusicTrack {
    /// 再生入力（YouTube 等のページ URL、または直接の音声 URL）。
    pub input: String,
    pub title: String,
    pub duration: Option<f64>,
    pub requester_id: u64,
    pub is_yt: bool,
}

/// ギルドごとの音楽状態（元: VoiceCog.get_state の dict）。
#[derive(Default)]
pub struct MusicGuild {
    pub queue: VecDeque<MusicTrack>,
    pub current: Option<MusicTrack>,
    pub current_handle: Option<TrackHandle>,
    /// 再生中トラックの世代番号。古い End イベントを捨てるために使う。
    pub current_seq: u64,
    pub loop_mode: LoopMode,
    pub volume: f64,
    pub shuffle: bool,
    pub paused: bool,
    /// 「再生中」などを送るテキストチャンネル。
    pub text_channel_id: u64,
    /// トラック終了をプレイヤータスクへ伝える送信口。
    pub advance_tx: Option<mpsc::UnboundedSender<u64>>,
    /// 自動再生（キューが尽きたら履歴から補充する）。
    pub autoplay: bool,
    /// 人のリクエストが無いまま自動補充した連続回数。
    pub autoplay_consecutive: u32,
    /// このギルドでリクエストしたユーザー（履歴候補の母集団）。
    pub requesters: HashSet<u64>,
    /// 再生速度（元: state['speed']。0 は未設定＝既定 1.0）。
    pub speed: f64,
    /// EQ モード（元: state['eq']。空は未設定＝ "flat"）。
    pub eq: String,
    /// カスタム EQ フィルタ（元: state['custom_eq_filter']）。
    pub custom_eq_filter: Option<String>,
    /// 現在の曲の再生開始時刻（速度変更時の位置計算用）。
    pub started_at: Option<std::time::Instant>,
    /// 現在の曲の再生位置オフセット秒（元: state['elapsed_offset']）。
    pub elapsed_offset: f64,
    /// 立体音響: 音像の距離（元: state['spatial_distance']、既定 2.0）。
    pub spatial_distance: Option<f64>,
    /// 立体音響: 部屋のリバーブ量（元: state['spatial_room_size']、既定 0.3）。
    pub spatial_room_size: Option<f64>,
    /// 立体音響: 部屋の広さ m（元: state['spatial_room_m']、既定 6.0）。
    pub spatial_room_m: Option<f64>,
    /// 立体音響: スピーカー特性（元: state['spatial_speaker']、既定 "studio"）。
    pub spatial_speaker: String,
    /// 立体音響: 回転モード（元: state['spatial_rot_mode']、既定 "standard"）。
    pub spatial_rot_mode: String,
    /// リバーブのフィードバック（元: state['fdn_feedback']）。
    pub fdn_feedback: Option<f64>,
    /// リバーブのウェット量（元: state['fdn_wet']）。
    pub fdn_wet: Option<f64>,
    /// リバーブ解像度（元: state['fdn_resolution']）。
    pub fdn_resolution: Option<i64>,
    /// 実行中のプレイリスト一括読込タスク（元: state['playlist_load_task']。
    /// 新しい読込が始まるときに前回分を中断するために保持する）。
    pub playlist_load: Option<tokio::task::AbortHandle>,
    /// 操作パネルのメッセージ参照（チャンネル ID, メッセージ ID。
    /// 復旧スナップショットの panel 用。元: state['panel_message']）。
    pub panel_ref: Option<(u64, u64)>,
}

impl MusicGuild {
    fn volume_or_default(&self) -> f32 {
        if self.volume > 0.0 {
            self.volume as f32
        } else {
            1.0
        }
    }

    /// 再生速度（未設定は 1.0）。
    pub fn speed_or_default(&self) -> f64 {
        if self.speed > 0.0 {
            self.speed
        } else {
            1.0
        }
    }

    /// EQ モード（未設定は "flat"）。
    pub fn eq_mode(&self) -> &str {
        if self.eq.is_empty() {
            "flat"
        } else {
            &self.eq
        }
    }

    pub fn spatial_distance_or_default(&self) -> f64 {
        self.spatial_distance.unwrap_or(2.0)
    }

    pub fn spatial_room_size_or_default(&self) -> f64 {
        self.spatial_room_size.unwrap_or(0.3)
    }

    pub fn spatial_room_m_or_default(&self) -> f64 {
        self.spatial_room_m.unwrap_or(6.0)
    }

    pub fn spatial_speaker_or_default(&self) -> &str {
        if self.spatial_speaker.is_empty() {
            "studio"
        } else {
            &self.spatial_speaker
        }
    }

    pub fn spatial_rot_mode_or_default(&self) -> &str {
        if self.spatial_rot_mode.is_empty() {
            "standard"
        } else {
            &self.spatial_rot_mode
        }
    }

    /// 5帯域立体回転が有効か（元: state['is_rotating']。回転モードと連動）。
    pub fn is_rotating(&self) -> bool {
        self.spatial_rot_mode_or_default() != "off"
    }
}

/// Python の str(float) 表記（1.0 → "1.0"、0.3 → "0.3"）。
fn py_float(value: f64) -> String {
    if value == value.trunc() && value.abs() < 1e15 {
        format!("{value:.1}")
    } else {
        format!("{value}")
    }
}

// ---------------------------------------------------------------- 永続化

/// ロジック層の最小 JSON と serde_json の相互変換。
fn music_json_to_serde(value: &MusicJson) -> serde_json::Value {
    match value {
        MusicJson::Null => serde_json::Value::Null,
        MusicJson::Bool(b) => serde_json::Value::Bool(*b),
        MusicJson::Int(n) => serde_json::json!(*n),
        MusicJson::Num(n) => serde_json::json!(*n),
        MusicJson::Str(s) => serde_json::Value::String(s.clone()),
        MusicJson::Arr(items) => {
            serde_json::Value::Array(items.iter().map(music_json_to_serde).collect())
        }
        MusicJson::Obj(pairs) => serde_json::Value::Object(
            pairs
                .iter()
                .map(|(k, v)| (k.clone(), music_json_to_serde(v)))
                .collect(),
        ),
    }
}

fn music_json_from_serde(value: &serde_json::Value) -> MusicJson {
    match value {
        serde_json::Value::Null => MusicJson::Null,
        serde_json::Value::Bool(b) => MusicJson::Bool(*b),
        serde_json::Value::Number(n) => match n.as_i64() {
            Some(i) => MusicJson::Int(i),
            None => MusicJson::Num(n.as_f64().unwrap_or(0.0)),
        },
        serde_json::Value::String(s) => MusicJson::Str(s.clone()),
        serde_json::Value::Array(items) => {
            MusicJson::Arr(items.iter().map(music_json_from_serde).collect())
        }
        serde_json::Value::Object(map) => MusicJson::Obj(
            map.iter()
                .map(|(k, v)| (k.clone(), music_json_from_serde(v)))
                .collect(),
        ),
    }
}

/// JSON を `<path>.tmp` 経由で原子的に書き出す（既存ストアと同じ手順）。
fn write_json_file(path: &std::path::Path, value: &serde_json::Value) {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, value.to_string()).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
}

/// 壁時計のエポック秒（スナップショットの saved_at 用）。
fn epoch_seconds() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

// ------------------------------------------------ 再生履歴の永続化（台帳47）

/// 再生履歴の保存先（元: history.py の default_path）。
fn history_path() -> std::path::PathBuf {
    std::env::var("MUSIC_HISTORY_DATA_PATH")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::path::PathBuf::from("data/music_history.json"))
}

fn history_loaded_flag() -> &'static std::sync::Mutex<bool> {
    static FLAG: std::sync::OnceLock<std::sync::Mutex<bool>> = std::sync::OnceLock::new();
    FLAG.get_or_init(|| std::sync::Mutex::new(false))
}

fn history_flushed_requests() -> &'static std::sync::Mutex<u32> {
    static COUNT: std::sync::OnceLock<std::sync::Mutex<u32>> = std::sync::OnceLock::new();
    COUNT.get_or_init(|| std::sync::Mutex::new(0))
}

/// 保存済み履歴をメモリストアへ読み込む（初回だけ。元: MusicHistoryStore._load。
/// 壊れたファイルは `.broken-<時刻>` へ退避して空から始める）。
pub fn ensure_history_loaded(state: &Arc<super::VcState>) {
    {
        let mut loaded = history_loaded_flag().lock().unwrap();
        if *loaded {
            return;
        }
        *loaded = true;
    }
    let path = history_path();
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(_) => return, // ファイルが無ければ空のまま
    };
    match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(value) => {
            let json = music_json_from_serde(&value);
            let store = crate::logic::vc::music::MusicHistoryStore::from_json(&json, state.now());
            *state.music_history.lock().unwrap() = store;
        }
        Err(_) => {
            let broken = path.with_file_name(format!(
                "{}.broken-{}",
                path.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                epoch_seconds() as i64
            ));
            let _ = std::fs::rename(&path, &broken);
        }
    }
}

/// ロジック側ストアが flush 判定を立てていたらファイルへ書く
/// （元: DirtyFlushMixin のバッチ flush。5件 / 10秒は history.py の値で、
/// 判定は MusicHistoryStore.mark_dirty が持つ）。
fn flush_music_history_if_needed(state: &Arc<super::VcState>) {
    let payload = {
        let store = state.music_history.lock().unwrap();
        let mut last = history_flushed_requests().lock().unwrap();
        if store.flush_requests == *last {
            return;
        }
        *last = store.flush_requests;
        music_json_to_serde(&store.to_json())
    };
    write_json_file(&history_path(), &payload);
}

// ------------------------------------------------ 復旧スナップショット（台帳48）

/// 復旧スナップショットの保存先（元: voice_restore.py の default_path）。
fn voice_restore_path() -> std::path::PathBuf {
    std::env::var("VOICE_RESTORE_DATA_PATH")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::path::PathBuf::from("data/voice_restore.json"))
}

fn load_voice_restore_file() -> serde_json::Value {
    std::fs::read_to_string(voice_restore_path())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .filter(|value: &serde_json::Value| value.is_object())
        .unwrap_or_else(|| serde_json::json!({}))
}

/// voice_restore ファイルの "music" セクションへ1ギルド分を書く
/// （None は削除。他セクション・他ギルドは保持する。
/// 元: VoiceRestoreStore.set_entry("music", ...)＋ flush）。
fn write_music_snapshot_entry(guild_id: u64, entry: Option<serde_json::Value>) {
    let mut root = load_voice_restore_file();
    let root_obj = root.as_object_mut().expect("object root");
    let section = root_obj
        .entry("music".to_string())
        .or_insert_with(|| serde_json::json!({}));
    if !section.is_object() {
        *section = serde_json::json!({});
    }
    let section = section.as_object_mut().expect("object section");
    match entry {
        Some(value) => {
            section.insert(guild_id.to_string(), value);
        }
        None => {
            section.remove(&guild_id.to_string());
        }
    }
    write_json_file(&voice_restore_path(), &root);
}

/// 現在の再生状態をスナップショットへ書く（対象が無ければエントリ削除。
/// 元: restore.py の _save_music_snapshot）。
pub fn save_music_snapshot(state: &Arc<super::VcState>, guild_id: u64) {
    let guild_state = state.music_guild(guild_id);
    let view = {
        let guild = guild_state.lock().unwrap();
        // 再生位置は保存時点で確定させる（元: _serialize_music_state）。
        let mut elapsed = guild.elapsed_offset;
        if !guild.paused {
            if let Some(started) = guild.started_at {
                elapsed += started.elapsed().as_secs_f64() * guild.speed_or_default();
            }
        }
        let current = guild.current.as_ref().map(|track| CurrentTrack {
            stream_url: track.input.clone(),
            title: track.title.clone(),
            duration: track.duration,
            b62_id: None,
            is_yt: track.is_yt,
        });
        let page_url = guild
            .current
            .as_ref()
            .filter(|track| track.is_yt)
            .map(|track| track.input.clone());
        let session = {
            let text_channel_id = state
                .session_text_channels
                .lock()
                .unwrap()
                .get(&guild_id)
                .copied();
            let sessions = state.sessions.lock().unwrap();
            sessions.get(&guild_id).map(|session| {
                (
                    session.channel_id.map(|id| id as u64),
                    text_channel_id,
                    Some(session.user_id as u64),
                    Some(session.user_name.clone()),
                )
            })
        };
        MusicStateView {
            queue: guild
                .queue
                .iter()
                .map(|track| QueueItem {
                    input: track.input.clone(),
                    title: track.title.clone(),
                    b62_id: None,
                    is_yt: track.is_yt,
                })
                .collect(),
            current,
            current_yt_page_url: page_url,
            is_paused: guild.paused,
            start_time: None,
            speed: guild.speed_or_default(),
            elapsed_offset: elapsed,
            autoplay_enabled: guild.autoplay,
            volume: guild.volume_or_default() as f64,
            eq: guild.eq_mode().to_string(),
            custom_eq_filter: guild.custom_eq_filter.clone(),
            loop_mode: match guild.loop_mode {
                LoopMode::Off => "off".to_string(),
                LoopMode::Track => "track".to_string(),
                LoopMode::Queue => "queue".to_string(),
            },
            shuffle_enabled: guild.shuffle,
            panel: guild.panel_ref,
            session,
        }
    };
    let entry =
        serialize_music_state(&view, epoch_seconds()).map(|json| music_json_to_serde(&json));
    write_music_snapshot_entry(guild_id, entry);
}

/// 全ギルド分のスナップショットを保存する（原本 _snapshot_loop の1回分。
/// 30秒間隔の定期保存を親が配線するときの入口）。
pub fn save_all_music_snapshots(state: &Arc<super::VcState>) {
    let guild_ids: Vec<u64> = state.music.lock().unwrap().keys().copied().collect();
    for guild_id in guild_ids {
        save_music_snapshot(state, guild_id);
    }
    // 履歴の flush 判定が立っていればここでも拾う。
    flush_music_history_if_needed(state);
}

/// Bot 再起動時の再生状態復旧（元: restore.py の restore_after_restart）。
///
/// 親（main.rs の ready ハンドラ）から1回呼ぶ想定:
/// `restore_music_after_restart(ctx: &serenity::Context, data: &Data).await`
///
/// スナップショットが存在すれば常に reconcile し、復旧できないギルド
/// （ギルド・チャンネル消滅、人がいない、再接続失敗）はスナップショットを
/// 掃除する。ユーザーへの通知は送らない。
pub async fn restore_music_after_restart(ctx: &serenity::Context, data: &Data) {
    ensure_history_loaded(&data.vc);
    let root = load_voice_restore_file();
    let Some(section) = root
        .get("music")
        .and_then(|value| value.as_object())
        .cloned()
    else {
        return;
    };
    for (guild_key, snapshot) in &section {
        let Ok(guild_id) = guild_key.parse::<u64>() else {
            continue;
        };
        if !restore_guild_music(ctx, data, guild_id, snapshot).await {
            write_music_snapshot_entry(guild_id, None);
        }
    }
}

/// 1ギルド分の復旧（元: restore.py の _restore_guild_music）。
/// 復旧できたら true。
async fn restore_guild_music(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: u64,
    snapshot_json: &serde_json::Value,
) -> bool {
    let json = music_json_from_serde(snapshot_json);
    let Some(snapshot) = deserialize_music_state(&json) else {
        return false;
    };
    let Some(channel_id) = snapshot.voice_channel_id else {
        return false;
    };
    // 復旧先 VC と「人が残っている」ことの確認。
    let bot_id = ctx.cache.current_user().id;
    let has_human = {
        let Some(guild) = ctx.cache.guild(GuildId::new(guild_id)) else {
            return false;
        };
        guild.voice_states.values().any(|state| {
            state.channel_id == Some(ChannelId::new(channel_id))
                && state.user_id != bot_id
                && !guild
                    .members
                    .get(&state.user_id)
                    .map(|member| member.user.bot)
                    .unwrap_or(false)
        })
    };
    if !has_human {
        return false;
    }
    let user_id = snapshot.user_id.unwrap_or(0);
    let user_name = snapshot
        .user_name
        .clone()
        .unwrap_or_else(|| "だれか".to_string());
    let text_channel_id = snapshot.text_channel_id.unwrap_or(channel_id);
    if super::acquire_connection(
        ctx,
        data,
        guild_id,
        channel_id,
        "music",
        user_id,
        &user_name,
        text_channel_id,
    )
    .await
    .is_err()
    {
        return false;
    }
    ensure_player_task(ctx, &data.vc, guild_id);
    let guild_state = data.vc.music_guild(guild_id);
    {
        let mut guild = guild_state.lock().unwrap();
        guild.text_channel_id = text_channel_id;
        if let Some(volume) = snapshot.volume {
            guild.volume = volume;
        }
        if let Some(speed) = snapshot.speed {
            guild.speed = speed;
        }
        if let Some(eq) = &snapshot.eq {
            guild.eq = eq.clone();
        }
        guild.custom_eq_filter = snapshot.custom_eq_filter.clone();
        if let Some(loop_mode) = &snapshot.loop_mode {
            guild.loop_mode = match loop_mode.as_str() {
                "track" => LoopMode::Track,
                "queue" => LoopMode::Queue,
                _ => LoopMode::Off,
            };
        }
        guild.shuffle = snapshot.shuffle_enabled;
        guild.autoplay = snapshot.autoplay_enabled;
        if user_id != 0 {
            guild.requesters.insert(user_id);
        }
        for item in &snapshot.queue {
            if guild.queue.len() >= MAX_QUEUE_SIZE {
                break;
            }
            guild.queue.push_back(MusicTrack {
                input: item.input.clone(),
                title: item.title.clone(),
                duration: None,
                requester_id: user_id,
                is_yt: item.is_yt,
            });
        }
        guild.panel_ref = snapshot.panel;
    }
    if let Some(current) = &snapshot.current {
        // 再生中だった曲: YouTube はページ URL、それ以外は保存済み
        // ストリーム URL から再開する（元: _restore_current_track）。
        let input = if current.is_yt {
            match &current.page_url {
                Some(url) => url.clone(),
                None => return false,
            }
        } else {
            match &current.stream_url {
                Some(url) => url.clone(),
                None => return false,
            }
        };
        let track = MusicTrack {
            input,
            title: current.filename.clone().unwrap_or_default(),
            duration: current.duration,
            requester_id: user_id,
            is_yt: current.is_yt,
        };
        // 一時停止中だった場合は止めたまま組み立て直し、それ以外は
        // 保存位置（elapsed）から再開する。どちらも通知は送らない。
        start_track_with(
            ctx,
            &data.vc,
            guild_id,
            track,
            current.elapsed,
            snapshot.is_paused,
            false,
        )
        .await;
    } else {
        let next = {
            let mut guild = guild_state.lock().unwrap();
            pop_next(&mut guild)
        };
        if let Some(track) = next {
            start_track_with(ctx, &data.vc, guild_id, track, 0.0, false, false).await;
        } else if snapshot.autoplay_enabled {
            // 再生予定が無くても自動再生が ON なら補充から再開する。
            autoplay_next(ctx, &data.vc, guild_id).await;
        }
    }
    // 音楽パネルの再装着: 保存済みメッセージを取り直して駆動ループを
    // 付け直す。取れない場合は参照を落とす。新規投稿はしない
    // （元: restore.py の panel_message 再取得）。
    if let Some((panel_channel_id, panel_message_id)) = snapshot.panel {
        match ChannelId::new(panel_channel_id)
            .message(&ctx.http, serenity::MessageId::new(panel_message_id))
            .await
        {
            Ok(message) => attach_panel_driver(ctx, &data.vc, guild_id, message),
            Err(_) => {
                guild_state.lock().unwrap().panel_ref = None;
            }
        }
    }
    save_music_snapshot(&data.vc, guild_id);
    true
}

/// 再生時の ffmpeg フィルタ列（元: playback.check_queue の audio_filters）。
/// 立体音響（spatial）のときは速度フィルタのみで、音量と立体音響処理は
/// SpatialPipeSource 側が担う（Python 版も音量はソース側で適用する）。
fn build_filter_chain(guild: &MusicGuild) -> Vec<String> {
    let speed = guild.speed_or_default().clamp(0.5, 64.0);
    let mut filters = crate::logic::vc::music::build_atempo_filters(speed);
    let eq = guild.eq_mode();
    if eq != "spatial" {
        let volume = f64::from(guild.volume_or_default()).clamp(0.0, 2.0);
        filters.push(format!("volume={volume:.3}"));
        if eq == "custom" {
            if let Some(custom) = &guild.custom_eq_filter {
                if crate::logic::vc::music::is_safe_custom_audio_filter(custom) {
                    filters.push(custom.clone());
                }
            }
        } else if crate::logic::vc::music::is_ffmpeg_realtime_preset(eq) {
            if let Some(Some(filter)) = crate::logic::vc::music::eq_setting(eq) {
                filters.push(filter.to_string());
            }
        }
    }
    filters
}

/// VC 接続が全解放されたときの後片付け（mod.rs の release_connection から）。
pub fn on_connection_released(data: &Data, guild_id: u64) {
    on_connection_released_for_state(&data.vc, guild_id);
}

/// VcState だけから行う後片付け（自動退出タスク用）。
pub fn on_connection_released_for_state(state: &Arc<super::VcState>, guild_id: u64) {
    if let Some(guild) = state.music.lock().unwrap().get(&guild_id) {
        let mut guild = guild.lock().unwrap();
        if let Some(handle) = guild.current_handle.take() {
            let _ = handle.stop();
        }
        guild.current = None;
        guild.queue.clear();
        guild.paused = false;
    }
    // 接続が全解放されたら復旧スナップショットも掃除する
    // （元: state.py の _clear_music_snapshot）。
    write_music_snapshot_entry(guild_id, None);
}

/// impl 群の応答口（元: Responder の2形態）。
/// - Poise: /music コマンド文脈。say はフォローアップ投稿、ephemeral は
///   本人だけに見える応答。
/// - Channel: serenity 文脈（自動開始・復旧時のパネル駆動）。対象
///   チャンネルへの通常投稿に落ち、ephemeral 指定も通常投稿になる
///   （Python 版 _PostingContext の Responder と同じ）。
pub enum MusicReply<'a> {
    Poise(Context<'a>),
    Channel(ChannelId),
}

impl MusicReply<'_> {
    /// 全員に見える返信（元: Responder.send の通常形）。
    async fn say(&self, serenity_ctx: &serenity::Context, content: &str) -> Result<(), Error> {
        match self {
            MusicReply::Poise(ctx) => {
                ctx.say(content).await?;
            }
            MusicReply::Channel(channel_id) => {
                channel_id.say(&serenity_ctx.http, content).await?;
            }
        }
        Ok(())
    }

    /// 本人だけに見える返信（serenity 文脈では通常投稿に落とす）。
    async fn ephemeral(
        &self,
        serenity_ctx: &serenity::Context,
        content: &str,
    ) -> Result<(), Error> {
        match self {
            MusicReply::Poise(ctx) => {
                ctx.send(
                    poise::CreateReply::default()
                        .content(content)
                        .ephemeral(true),
                )
                .await?;
            }
            MusicReply::Channel(channel_id) => {
                channel_id.say(&serenity_ctx.http, content).await?;
            }
        }
        Ok(())
    }
}

/// impl 群の実行環境（poise / serenity 両文脈の共通化）。
/// パネル駆動・自動開始・復旧の serenity 経路からも同じ impl を
/// 呼べるようにするための束ね。
pub struct MusicEnv<'a> {
    pub vc: &'a Arc<super::VcState>,
    pub serenity: &'a serenity::Context,
    /// 操作したユーザー（同一チャンネル確認の対象。パネルでは
    /// ボタンを押した人。元: _require_same_vc(interaction)）。
    pub author_id: serenity::UserId,
    pub reply: MusicReply<'a>,
}

impl<'a> MusicEnv<'a> {
    /// poise 文脈から作る（/music コマンドと、その文脈で開くパネル）。
    pub fn from_poise(ctx: Context<'a>) -> Self {
        MusicEnv {
            vc: &ctx.data().vc,
            serenity: ctx.serenity_context(),
            author_id: ctx.author().id,
            reply: MusicReply::Poise(ctx),
        }
    }

    async fn say(&self, content: &str) -> Result<(), Error> {
        self.reply.say(self.serenity, content).await
    }

    async fn ephemeral(&self, content: &str) -> Result<(), Error> {
        self.reply.ephemeral(self.serenity, content).await
    }
}

/// ユーザーが Bot と同じ VC にいることを要求する（元: is_same_voice_channel）。
/// だめなときは理由を返信して Err を返す。
async fn ensure_same_channel(env: &MusicEnv<'_>, guild_id: GuildId) -> Result<(), Error> {
    let Some(bot_channel) = super::bot_voice_channel(env.serenity, guild_id).await else {
        env.ephemeral("ボットはボイスチャンネルに参加していません。")
            .await?;
        return Err("not connected".into());
    };
    let user_channel = super::user_voice_channel(env.serenity, guild_id, env.author_id);
    if user_channel != Some(bot_channel) {
        env.ephemeral("Bot と同じボイスチャンネルに参加してください。")
            .await?;
        return Err("different channel".into());
    }
    Ok(())
}

// ---------------------------------------------------------------- yt-dlp

/// yt-dlp の抽出結果（元: get_yt_info の戻り dict の必要部分）。
#[derive(Debug, Clone)]
pub struct YtInfo {
    pub webpage_url: String,
    pub title: String,
    pub duration: Option<f64>,
}

/// yt-dlp CLI で情報を抽出する（元: sources.py の get_yt_info）。
/// URL でなければ `ytsearch1:` を付けて先頭1件を取る（Python 版と同じ）。
pub async fn yt_extract(query: &str) -> Result<YtInfo, String> {
    let target = if query.starts_with("http://")
        || query.starts_with("https://")
        || query.starts_with("ytsearch")
    {
        query.to_string()
    } else {
        format!("ytsearch1:{query}")
    };
    let json = run_ytdlp_json(&target, false).await?;
    let entry = if let Some(entries) = json.get("entries").and_then(|e| e.as_array()) {
        entries
            .iter()
            .find(|e| !e.is_null())
            .cloned()
            .ok_or_else(|| "検索結果が見つかりませんでした。".to_string())?
    } else {
        json
    };
    Ok(info_from_json(&entry))
}

/// yt-dlp CLI で検索結果を複数件抽出する（元: search.py、ytsearch10）。
pub async fn yt_search(query: &str, count: usize) -> Result<Vec<YtInfo>, String> {
    let target = format!("ytsearch{count}:{query}");
    let json = run_ytdlp_json(&target, false).await?;
    let entries = json
        .get("entries")
        .and_then(|e| e.as_array())
        .cloned()
        .unwrap_or_default();
    Ok(entries.iter().map(info_from_json).collect())
}

/// プレイリストを flat 抽出で展開する（元: loader.py のプレイリスト読込）。
pub async fn yt_playlist_entries(url: &str) -> Result<Vec<YtInfo>, String> {
    let json = run_ytdlp_json(url, true).await?;
    let entries = json
        .get("entries")
        .and_then(|e| e.as_array())
        .cloned()
        .unwrap_or_default();
    Ok(entries
        .iter()
        .map(|e| {
            let mut info = info_from_json(e);
            // flat 抽出では url が動画 ID のことがあるためページ URL に直す。
            if !info.webpage_url.starts_with("http") {
                if let Some(id) = e.get("id").and_then(|v| v.as_str()) {
                    info.webpage_url = format!("https://www.youtube.com/watch?v={id}");
                }
            }
            info
        })
        .collect())
}

fn info_from_json(entry: &serde_json::Value) -> YtInfo {
    let webpage_url = entry
        .get("webpage_url")
        .and_then(|v| v.as_str())
        .or_else(|| entry.get("url").and_then(|v| v.as_str()))
        .unwrap_or("")
        .to_string();
    YtInfo {
        webpage_url,
        title: entry
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("Unknown Title")
            .to_string(),
        duration: entry.get("duration").and_then(|v| v.as_f64()),
    }
}

async fn run_ytdlp_json(target: &str, flat: bool) -> Result<serde_json::Value, String> {
    let mut cmd = tokio::process::Command::new("yt-dlp");
    cmd.args(["-J", "--no-warnings"]);
    if flat {
        cmd.arg("--flat-playlist");
    } else {
        cmd.arg("--no-playlist");
    }
    cmd.arg(target);
    cmd.kill_on_drop(true);
    let output = tokio::time::timeout(Duration::from_secs(45), cmd.output())
        .await
        .map_err(|_| "タイムアウト: 情報の解析に時間がかかりすぎたため中断しました。".to_string())?
        .map_err(|e| format!("yt-dlp を起動できませんでした: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let tail: String = {
            let rev: String = stderr.chars().rev().take(200).collect();
            rev.chars().rev().collect()
        };
        return Err(format!("情報の取得に失敗しました: {tail}"));
    }
    serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("yt-dlp の出力を解釈できませんでした: {e}"))
}

/// 直接再生できる音声ファイル URL か（添付・直リンク用）。
fn is_direct_media_url(value: &str) -> bool {
    let lower = value
        .split('?')
        .next()
        .unwrap_or(value)
        .to_ascii_lowercase();
    [".mp3", ".wav", ".ogg", ".flac", ".m4a", ".opus", ".webm"]
        .iter()
        .any(|ext| lower.ends_with(ext))
        || value.contains("cdn.discordapp.com")
        || value.contains("media.discordapp.net")
}

// ---------------------------------------------------------------- Spotify

/// 埋め込みページ HTML から __NEXT_DATA__ の JSON を取り出す。
fn extract_spotify_embed_json(html: &str) -> Option<serde_json::Value> {
    let marker = "id=\"__NEXT_DATA__\"";
    let start = html.find(marker)?;
    let open_end = html[start..].find('>')? + start + 1;
    let close = html[open_end..].find("</script>")? + open_end;
    serde_json::from_str(&html[open_end..close]).ok()
}

/// JSON 内から trackList を持つプレイリスト entity を再帰的に探す。
fn find_spotify_entity(value: &serde_json::Value) -> Option<&serde_json::Value> {
    match value {
        serde_json::Value::Object(map) => {
            if matches!(map.get("trackList"), Some(serde_json::Value::Array(_))) {
                return Some(value);
            }
            map.values().find_map(find_spotify_entity)
        }
        serde_json::Value::Array(items) => items.iter().find_map(find_spotify_entity),
        _ => None,
    }
}

/// Spotify 埋め込みページ HTML を (プレイリスト名, キュー項目列) へ変換する。
/// キュー項目は (入力, タイトル) で、変換規則は原本
/// get_spotify_playlist_entries と同じ（logic 側 spotify_queue_entry）。
/// 上限 MAX_PLAYLIST_ITEMS まで。曲名の無い項目は読み飛ばす。
fn parse_spotify_embed_html(html: &str) -> Result<(String, Vec<(String, String)>), String> {
    let read_error = || {
        "Spotifyプレイリストを読み込めませんでした。公開されているプレイリストURLを指定してください。"
            .to_string()
    };
    let json = extract_spotify_embed_json(html).ok_or_else(read_error)?;
    let entity = find_spotify_entity(&json).ok_or_else(read_error)?;
    let name = entity
        .get("name")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("Spotifyプレイリスト")
        .to_string();
    let mut tracks = Vec::new();
    if let Some(items) = entity.get("trackList").and_then(|v| v.as_array()) {
        for item in items.iter().take(MAX_PLAYLIST_ITEMS) {
            let title = item
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            if title.is_empty() {
                continue;
            }
            // 埋め込み JSON ではアーティストは subtitle（", " 連結済み）
            // または artists 配列のどちらかで入る。
            let artists = match item.get("subtitle").and_then(|v| v.as_str()) {
                Some(subtitle) => subtitle.trim().to_string(),
                None => item
                    .get("artists")
                    .and_then(|v| v.as_array())
                    .map(|artists| {
                        artists
                            .iter()
                            .filter_map(|a| a.get("name").and_then(|n| n.as_str()))
                            .filter(|n| !n.is_empty())
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_default(),
            };
            tracks.push(spotify_queue_entry(title, &artists));
        }
    }
    Ok((name, tracks))
}

/// Spotify プレイリストを認証不要の埋め込みページから取得する
/// （元: sources.py の get_spotify_playlist_entries。原本は
/// spotify_scraper・locale ja-JP で公開プレイリストをスクレイピングする）。
async fn fetch_spotify_playlist(
    playlist_url: &str,
) -> Result<(String, Vec<(String, String)>), String> {
    let Some(playlist_id) = crate::logic::vc::music::spotify_playlist_id(playlist_url) else {
        return Err("有効なSpotifyプレイリストURLを指定してください。".to_string());
    };
    let request = SharedHttpRequest::get(spotify_embed_url(&playlist_id))
        .with_header("Accept-Language", "ja-JP")
        .with_header(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
             (KHTML, like Gecko) Chrome/126.0 Safari/537.36",
        );
    let response = ReqwestTransport
        .request(request)
        .await
        .map_err(|_| {
            "Spotifyプレイリストを読み込めませんでした。公開されているプレイリストURLを指定してください。"
                .to_string()
        })?;
    if response.status != 200 {
        return Err(
            "Spotifyプレイリストを読み込めませんでした。公開されているプレイリストURLを指定してください。"
                .to_string(),
        );
    }
    parse_spotify_embed_html(&response.text())
}

/// ステータスメッセージを書き換える（失敗は無視する。原本も同じ）。
async fn edit_status_message(
    ctx: &serenity::Context,
    channel_id: ChannelId,
    message_id: serenity::MessageId,
    content: &str,
) {
    let _ = channel_id
        .edit_message(
            ctx,
            message_id,
            serenity::EditMessage::new().content(content),
        )
        .await;
}

/// プレイリストをキュー空き枠へ順次追加する（元: loader.py の
/// _load_playlist_in_background）。状態表示は5秒間隔で更新する。
async fn load_playlist_in_background(
    ctx: &serenity::Context,
    state: &Arc<super::VcState>,
    guild_id: u64,
    channel_id: ChannelId,
    message_id: serenity::MessageId,
    tracks: Vec<MusicTrack>,
    label: &str,
) {
    let total = tracks.len();
    let mut added = 0usize;
    let mut skipped = 0usize;
    let mut last_status_update: Option<std::time::Instant> = None;
    for (index, track) in tracks.into_iter().enumerate() {
        let index = index + 1;
        if super::bot_voice_channel(ctx, GuildId::new(guild_id))
            .await
            .is_none()
        {
            break;
        }
        // キューが満杯の間は空きを待つ（原本の while queue.full() 相当）。
        loop {
            let full = {
                let guild = state.music_guild(guild_id);
                let guild = guild.lock().unwrap();
                guild.queue.len() >= MAX_QUEUE_SIZE
            };
            if !full {
                break;
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
            if super::bot_voice_channel(ctx, GuildId::new(guild_id))
                .await
                .is_none()
            {
                state.music_guild(guild_id).lock().unwrap().playlist_load = None;
                return;
            }
        }
        let (ok, _) = enqueue_track_serenity(ctx, state, guild_id, channel_id.get(), track).await;
        if ok {
            added += 1;
        } else {
            skipped += 1;
        }
        let due = last_status_update
            .map(|last| last.elapsed() >= Duration::from_secs(5))
            .unwrap_or(true);
        if due {
            last_status_update = Some(std::time::Instant::now());
            edit_status_message(
                ctx,
                channel_id,
                message_id,
                &format!(
                    "プレイリスト `{label}` を読込中: {index}/{total} 件（追加 {added} / スキップ {skipped}）"
                ),
            )
            .await;
        }
    }
    edit_status_message(
        ctx,
        channel_id,
        message_id,
        &format!(
            "プレイリスト `{label}` の読込完了: {total} 件中 {added} 件を追加、{skipped} 件をスキップしました。"
        ),
    )
    .await;
    state.music_guild(guild_id).lock().unwrap().playlist_load = None;
}

/// Spotify プレイリスト読込のバックグラウンド処理
/// （元: sources.py の _load_spotify_playlist_in_background）。
/// ステータス文言と更新順序は原本どおり。
async fn spotify_load_task(
    ctx: &serenity::Context,
    state: &Arc<super::VcState>,
    guild_id: u64,
    channel_id: ChannelId,
    message_id: serenity::MessageId,
    playlist_url: String,
    requester_id: u64,
) {
    edit_status_message(
        ctx,
        channel_id,
        message_id,
        "Spotifyプレイリストの曲一覧を取得しています…",
    )
    .await;
    let (title, entries) = match fetch_spotify_playlist(&playlist_url).await {
        Ok(result) => result,
        Err(error) => {
            edit_status_message(
                ctx,
                channel_id,
                message_id,
                &format!("Spotifyプレイリストの取得に失敗しました: {error}"),
            )
            .await;
            state.music_guild(guild_id).lock().unwrap().playlist_load = None;
            return;
        }
    };
    if entries.is_empty() {
        edit_status_message(
            ctx,
            channel_id,
            message_id,
            "Spotifyプレイリストから再生可能な曲を取得できませんでした。",
        )
        .await;
        state.music_guild(guild_id).lock().unwrap().playlist_load = None;
        return;
    }
    edit_status_message(
        ctx,
        channel_id,
        message_id,
        &format!(
            "Spotifyプレイリスト `{title}` を取得しました（全 {} 件）。キューへ追加します…",
            entries.len()
        ),
    )
    .await;
    let tracks: Vec<MusicTrack> = entries
        .into_iter()
        .map(|(input, title)| MusicTrack {
            input,
            title,
            duration: None,
            requester_id,
            is_yt: true,
        })
        .collect();
    load_playlist_in_background(ctx, state, guild_id, channel_id, message_id, tracks, &title).await;
}

// ---------------------------------------------------------------- 再生制御

/// プレイヤータスクを起動する（未起動なら）。終了通知を受けて次曲へ進める。
fn ensure_player_task(ctx: &serenity::Context, state: &Arc<super::VcState>, guild_id: u64) {
    let guild_state = state.music_guild(guild_id);
    let mut guild = guild_state.lock().unwrap();
    if guild.advance_tx.is_some() {
        return;
    }
    let (tx, mut rx) = mpsc::unbounded_channel::<u64>();
    guild.advance_tx = Some(tx);
    drop(guild);
    let sctx = ctx.clone();
    let vc_state = state.clone();
    tokio::spawn(async move {
        while let Some(ended_seq) = rx.recv().await {
            advance(&sctx, &vc_state, guild_id, ended_seq).await;
        }
    });
}

/// トラック終了イベントをプレイヤータスクへ橋渡しするハンドラ。
struct TrackEndNotifier {
    tx: mpsc::UnboundedSender<u64>,
    seq: u64,
}

#[async_trait::async_trait]
impl songbird::events::EventHandler for TrackEndNotifier {
    async fn act(
        &self,
        _ctx: &songbird::events::EventContext<'_>,
    ) -> Option<songbird::events::Event> {
        let _ = self.tx.send(self.seq);
        None
    }
}

fn pop_next(guild: &mut MusicGuild) -> Option<MusicTrack> {
    if guild.queue.is_empty() {
        return None;
    }
    if guild.shuffle && guild.queue.len() > 1 {
        let idx = rand::random::<usize>() % guild.queue.len();
        guild.queue.remove(idx)
    } else {
        guild.queue.pop_front()
    }
}

/// 終了した曲の次に流す曲を決める（ループ規則は Python 版 check_queue 相当）。
fn decide_next(guild: &mut MusicGuild, finished: Option<MusicTrack>) -> Option<MusicTrack> {
    match guild.loop_mode {
        LoopMode::Track => finished.or_else(|| pop_next(guild)),
        LoopMode::Queue => {
            if let Some(finished) = finished {
                guild.queue.push_back(finished);
            }
            pop_next(guild)
        }
        LoopMode::Off => pop_next(guild),
    }
}

/// ffmpeg の出力を Songbird へ流すための MediaSource（子プロセスの
/// stdout を読み、終了時にプロセスを止める）。
struct FfmpegPipeSource {
    child: std::process::Child,
    stdout: std::process::ChildStdout,
}

impl std::io::Read for FfmpegPipeSource {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.stdout.read(buf)
    }
}

impl std::io::Seek for FfmpegPipeSource {
    fn seek(&mut self, _pos: std::io::SeekFrom) -> std::io::Result<u64> {
        Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
    }
}

impl symphonia::core::io::MediaSource for FfmpegPipeSource {
    fn is_seekable(&self) -> bool {
        false
    }

    fn byte_len(&self) -> Option<u64> {
        None
    }
}

impl Drop for FfmpegPipeSource {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

/// 立体音響の実測 HRTF テーブル（プロセス全体で1回だけ読む。
/// 元: hrtf.py のモジュールキャッシュ。読めなければ簡易モデル）。
fn spatial_hrtf_tables() -> Arc<crate::logic::vc::spatial::HrtfTables> {
    static TABLES: std::sync::OnceLock<Arc<crate::logic::vc::spatial::HrtfTables>> =
        std::sync::OnceLock::new();
    TABLES
        .get_or_init(|| {
            let loaded = std::fs::read("assets/hrtf/kemar_hrir_48k.npz")
                .ok()
                .and_then(|bytes| crate::logic::vc::spatial::HrtfTables::from_kemar_npz(&bytes));
            Arc::new(loaded.unwrap_or_else(crate::logic::vc::spatial::HrtfTables::synthetic))
        })
        .clone()
}

/// 実測スピーカー特性（プロセス全体で1回だけ読む。元: measured.py の
/// モジュールキャッシュ。読めなければ None＝簡易プリセット）。
fn spatial_speaker_set() -> Option<Arc<crate::logic::vc::spatial::SpeakerSet>> {
    static SPEAKERS: std::sync::OnceLock<Option<Arc<crate::logic::vc::spatial::SpeakerSet>>> =
        std::sync::OnceLock::new();
    SPEAKERS
        .get_or_init(|| {
            std::fs::read("assets/spatial/speakers.npz")
                .ok()
                .and_then(|bytes| crate::logic::vc::spatial::SpeakerSet::from_npz(&bytes))
                .map(Arc::new)
        })
        .clone()
}

/// s16 サンプル列へ音量だけを適用する（元: spatial.py のフォールバック
/// 経路。int16 域で clip して切り捨てる）。
fn gain_ints(ints: &[i16], volume: f64) -> Vec<i16> {
    let volume = volume.clamp(0.0, 2.0) as f32;
    ints.iter()
        .map(|&s| (f32::from(s) * volume).clamp(-32768.0, 32767.0) as i16)
        .collect()
}

/// 立体音響（spatial）の PCM 変換アダプタ（元: spatial.py の
/// PythonSpatialAudioSource）。ffmpeg の s16le 出力を 20ms フレーム
/// ごとに logic::vc::spatial のエンジンへ通し、s16 量子化した結果を
/// f32le で RawAdapter へ渡す。パラメータは Python 版が state を
/// read() のたびに読むのと同じく、フレームごとにギルド状態から
/// 取り直すため、パネルでの変更は再生中の曲にもそのまま効く。
struct SpatialPipeSource {
    inner: FfmpegPipeSource,
    engine: crate::logic::vc::spatial::SpatialEngine,
    guild: Arc<std::sync::Mutex<MusicGuild>>,
    /// 未処理の生バイト（1フレーム未満＋端数）。
    raw: Vec<u8>,
    /// 処理済み f32le バイトの未送信分。
    out: Vec<u8>,
    out_pos: usize,
    inner_eof: bool,
    /// 処理でパニックしたら以降は音量だけの素通しにする
    /// （元: _spatial_failed）。
    failed: bool,
}

/// 1フレーム = 960 サンプル × 2ch × s16（20ms）。
const SPATIAL_FRAME_BYTES: usize = 960 * 2 * 2;

impl SpatialPipeSource {
    /// 現在のギルド状態から（spatial 有効か, パラメータ, 音量）を取る。
    fn current_state(&self) -> (bool, crate::logic::vc::spatial::SpatialParams, f64) {
        let guild = self.guild.lock().unwrap();
        let volume = f64::from(guild.volume_or_default());
        let params = crate::logic::vc::spatial::SpatialParams {
            distance: guild.spatial_distance_or_default(),
            room_size: guild.spatial_room_size_or_default(),
            room_m: guild.spatial_room_m_or_default(),
            speaker: guild.spatial_speaker_or_default().to_string(),
            rot_mode: crate::logic::vc::spatial::RotMode::parse(
                guild.spatial_rot_mode_or_default(),
            ),
            fdn_wet: guild.fdn_wet,
            volume,
        };
        (guild.eq_mode() == "spatial", params, volume)
    }

    /// 生フレーム（s16le、4バイトの倍数）を処理して out へ積む。
    fn process_raw_frame(&mut self, raw: &[u8]) {
        let count = raw.len() / 2;
        if count == 0 {
            return;
        }
        let mut ints = vec![0i16; count];
        for (i, slot) in ints.iter_mut().enumerate() {
            *slot = i16::from_le_bytes([raw[2 * i], raw[2 * i + 1]]);
        }
        let (active, params, volume) = self.current_state();
        let out_ints: Vec<i16> = if active && !self.failed {
            let samples: Vec<f32> = ints.iter().map(|&s| f32::from(s) / 32768.0).collect();
            let engine = &mut self.engine;
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                engine.process_frame(&params, &samples)
            }));
            match result {
                Ok(out) => out.iter().map(|&v| (v * 32767.0) as i16).collect(),
                Err(_) => {
                    self.failed = true;
                    gain_ints(&ints, volume)
                }
            }
        } else {
            gain_ints(&ints, volume)
        };
        // Python 版の出力は s16 のサンプル列そのもの。その値を f32
        // スケールへ戻して RawAdapter（f32 PCM）へ渡す。
        self.out = Vec::with_capacity(out_ints.len() * 4);
        for q in out_ints {
            self.out
                .extend_from_slice(&(f32::from(q) / 32768.0).to_le_bytes());
        }
        self.out_pos = 0;
    }
}

impl std::io::Read for SpatialPipeSource {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        loop {
            if self.out_pos < self.out.len() {
                let n = (self.out.len() - self.out_pos).min(buf.len());
                buf[..n].copy_from_slice(&self.out[self.out_pos..self.out_pos + n]);
                self.out_pos += n;
                return Ok(n);
            }
            if self.raw.len() >= SPATIAL_FRAME_BYTES {
                let frame: Vec<u8> = self.raw.drain(..SPATIAL_FRAME_BYTES).collect();
                self.process_raw_frame(&frame);
                continue;
            }
            if self.inner_eof {
                if self.raw.len() >= 4 {
                    let take = self.raw.len() / 4 * 4;
                    let frame: Vec<u8> = self.raw.drain(..take).collect();
                    self.process_raw_frame(&frame);
                    continue;
                }
                self.raw.clear();
                return Ok(0);
            }
            let mut chunk = [0u8; 8192];
            let read = self.inner.read(&mut chunk)?;
            if read == 0 {
                self.inner_eof = true;
            } else {
                self.raw.extend_from_slice(&chunk[..read]);
            }
        }
    }
}

impl std::io::Seek for SpatialPipeSource {
    fn seek(&mut self, _pos: std::io::SeekFrom) -> std::io::Result<u64> {
        Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
    }
}

impl symphonia::core::io::MediaSource for SpatialPipeSource {
    fn is_seekable(&self) -> bool {
        false
    }

    fn byte_len(&self) -> Option<u64> {
        None
    }
}

/// 通常経路の再生入力（直接メディアは HTTP、それ以外は YoutubeDl）。
fn fallback_input(state: &Arc<super::VcState>, track: &MusicTrack) -> Input {
    if is_direct_media_url(&track.input) {
        HttpRequest::new(state.songbird_client.clone(), track.input.clone()).into()
    } else {
        YoutubeDl::new(state.songbird_client.clone(), track.input.clone()).into()
    }
}

/// ffmpeg 経路が要るか（速度・EQ フィルタ・位置引き継ぎのいずれか）。
/// 音量だけの違いは通常経路の set_volume で賄う。立体音響は PCM 変換
/// アダプタを挟むため常に ffmpeg 経路になる。
fn needs_ffmpeg(guild: &MusicGuild, offset: f64) -> bool {
    if offset > 0.5 || guild.speed_or_default() != 1.0 {
        return true;
    }
    if guild.eq_mode() == "spatial" {
        return true;
    }
    let eq = guild.eq_mode();
    if eq == "custom" {
        return guild
            .custom_eq_filter
            .as_deref()
            .map(crate::logic::vc::music::is_safe_custom_audio_filter)
            .unwrap_or(false);
    }
    crate::logic::vc::music::is_ffmpeg_realtime_preset(eq)
}

/// yt-dlp で直接ストリーム URL を引く（ffmpeg 経路用）。
async fn yt_stream_url(page_url: &str) -> Option<String> {
    let mut cmd = tokio::process::Command::new("yt-dlp");
    cmd.args([
        "-g",
        "--no-warnings",
        "--no-playlist",
        "-f",
        "bestaudio/best",
    ]);
    cmd.arg(page_url);
    cmd.kill_on_drop(true);
    let output = tokio::time::timeout(Duration::from_secs(45), cmd.output())
        .await
        .ok()?
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()
        .map(|line| line.trim().to_string())
        .filter(|line| !line.is_empty())
}

/// ffmpeg フィルタ経路の入力を作る（失敗したら None＝通常経路へ）。
/// `spatial_guild` が Some のときは立体音響用に s16le で受けて
/// SpatialPipeSource を挟む（元: FFmpegPCMAudio を
/// PythonSpatialAudioSource が包む形）。
async fn ffmpeg_input(
    track: &MusicTrack,
    filters: &[String],
    offset: f64,
    spatial_guild: Option<Arc<std::sync::Mutex<MusicGuild>>>,
) -> Option<Input> {
    let url = if is_direct_media_url(&track.input) {
        track.input.clone()
    } else {
        yt_stream_url(&track.input).await?
    };
    let mut cmd = std::process::Command::new("ffmpeg");
    cmd.args([
        "-reconnect",
        "1",
        "-reconnect_streamed",
        "1",
        "-reconnect_delay_max",
        "5",
    ]);
    if offset > 0.0 {
        cmd.args(["-ss", &format!("{offset:.3}")]);
    }
    cmd.args(["-i", &url, "-vn", "-ar", "48000", "-ac", "2"]);
    if !filters.is_empty() {
        cmd.args(["-af", &filters.join(",")]);
    }
    if spatial_guild.is_some() {
        cmd.args(["-f", "s16le", "pipe:1"]);
    } else {
        cmd.args(["-f", "f32le", "pipe:1"]);
    }
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::null());
    cmd.stdin(std::process::Stdio::null());
    let mut child = cmd.spawn().ok()?;
    let stdout = child.stdout.take()?;
    let source = FfmpegPipeSource { child, stdout };
    let input: Input = if let Some(guild) = spatial_guild {
        let engine = crate::logic::vc::spatial::SpatialEngine::new(
            spatial_hrtf_tables(),
            spatial_speaker_set(),
        );
        let source = SpatialPipeSource {
            inner: source,
            engine,
            guild,
            raw: Vec::new(),
            out: Vec::new(),
            out_pos: 0,
            inner_eof: false,
            failed: false,
        };
        songbird::input::RawAdapter::new(source, 48_000, 2).into()
    } else {
        songbird::input::RawAdapter::new(source, 48_000, 2).into()
    };
    Some(input)
}

/// 1曲の再生を開始する（世代採番・ハンドル保持・「再生中」投稿まで）。
async fn start_track(
    ctx: &serenity::Context,
    state: &Arc<super::VcState>,
    guild_id: u64,
    track: MusicTrack,
) {
    start_track_with(ctx, state, guild_id, track, 0.0, false, true).await;
}

/// 再生位置オフセットつきの開始（設定変更時の再開用）。
/// notify=false は再起動復旧用（原本 restore は通知を送らない）。
async fn start_track_with(
    ctx: &serenity::Context,
    state: &Arc<super::VcState>,
    guild_id: u64,
    track: MusicTrack,
    offset: f64,
    paused: bool,
    notify: bool,
) {
    let guild_state = state.music_guild(guild_id);
    let (seq, volume, text_channel_id, filters, use_ffmpeg) = {
        let mut guild = guild_state.lock().unwrap();
        guild.current_seq += 1;
        guild.current = Some(track.clone());
        guild.paused = false;
        guild.started_at = Some(std::time::Instant::now());
        guild.elapsed_offset = offset;
        let filters = build_filter_chain(&guild);
        let use_ffmpeg = needs_ffmpeg(&guild, offset);
        (
            guild.current_seq,
            guild.volume_or_default(),
            guild.text_channel_id,
            filters,
            use_ffmpeg,
        )
    };
    let Some(manager) = super::songbird(ctx).await else {
        return;
    };
    let Some(call) = manager.get(GuildId::new(guild_id)) else {
        return;
    };
    // 立体音響の曲はアダプタへギルド状態を渡す（フレームごとに最新値を
    // 読むため）。eq が spatial でない曲では None（通常の PCM 経路）。
    let spatial_guild = {
        let guild = guild_state.lock().unwrap();
        if guild.eq_mode() == "spatial" {
            Some(guild_state.clone())
        } else {
            None
        }
    };
    let mut via_ffmpeg = false;
    let input: Input = if use_ffmpeg {
        match ffmpeg_input(&track, &filters, offset, spatial_guild).await {
            Some(input) => {
                via_ffmpeg = true;
                input
            }
            None => fallback_input(state, &track),
        }
    } else {
        fallback_input(state, &track)
    };
    let handle = {
        let mut handler = call.lock().await;
        handler.play_input(input)
    };
    if !via_ffmpeg {
        let _ = handle.set_volume(volume);
    }
    if paused {
        let _ = handle.pause();
        guild_state.lock().unwrap().paused = true;
    }
    let tx = guild_state.lock().unwrap().advance_tx.clone();
    if let Some(tx) = tx {
        let _ = handle.add_event(
            songbird::events::Event::Track(TrackEvent::End),
            TrackEndNotifier { tx, seq },
        );
    }
    {
        let mut guild = guild_state.lock().unwrap();
        guild.current_handle = Some(handle);
    }
    // 再生履歴へ記録する（元: history.py の record_play）。
    ensure_history_loaded(state);
    {
        let key = track_key(Some(&track.input), None, track.is_yt);
        let source = source_kind(Some(&track.input), None, track.is_yt);
        let mut history = state.music_history.lock().unwrap();
        history.record_play(
            track.requester_id as i64,
            &key,
            Some(&track.input),
            Some(&track.title),
            None,
            source,
            track.is_yt,
            None,
            state.now(),
        );
    }
    flush_music_history_if_needed(state);
    // 再生開始の節目でスナップショットを保存する（元: enqueue_track /
    // check_queue の _save_music_snapshot）。
    save_music_snapshot(state, guild_id);
    if notify && text_channel_id != 0 {
        let _ = ChannelId::new(text_channel_id)
            .send_message(
                ctx,
                CreateMessage::new().embed(
                    CreateEmbed::new()
                        .title("🎵 再生中")
                        .description(format!("**{}**", track.title)),
                ),
            )
            .await;
    }
}

/// トラック終了時の進行（元: check_queue）。世代が古い通知は捨てる。
async fn advance(
    ctx: &serenity::Context,
    state: &Arc<super::VcState>,
    guild_id: u64,
    ended_seq: u64,
) {
    let guild_state = state.music_guild(guild_id);
    let next = {
        let mut guild = guild_state.lock().unwrap();
        if guild.current_seq != ended_seq {
            return;
        }
        if let Some(handle) = guild.current_handle.take() {
            let _ = handle.stop();
        }
        guild.paused = false;
        let finished = guild.current.take();
        // 自然終了として履歴へ結果を記録する（元: _note_track_finished）。
        if let Some(finished) = &finished {
            let key = track_key(Some(&finished.input), None, finished.is_yt);
            let mut history = state.music_history.lock().unwrap();
            history.record_outcome(finished.requester_id as i64, &key, true, state.now());
        }
        decide_next(&mut guild, finished)
    };
    flush_music_history_if_needed(state);
    if let Some(track) = next {
        start_track(ctx, state, guild_id, track).await;
        return;
    }
    autoplay_next(ctx, state, guild_id).await;
    // 再生が続かなかった場合はスナップショットを掃除する
    // （serialize が None を返し、エントリが削除される）。
    let still_playing = guild_state.lock().unwrap().current.is_some();
    if !still_playing {
        save_music_snapshot(state, guild_id);
    }
}

/// 自動再生: キューが尽きたら履歴から1曲補充する（元: autoplay.py）。
async fn autoplay_next(ctx: &serenity::Context, state: &Arc<super::VcState>, guild_id: u64) {
    let guild_state = state.music_guild(guild_id);
    let (requesters, exclude_keys, last_user) = {
        let guild = guild_state.lock().unwrap();
        if !guild.autoplay || guild.autoplay_consecutive >= MAX_CONSECUTIVE_AUTO as u32 {
            return;
        }
        let mut exclude = HashSet::new();
        if let Some(current) = &guild.current {
            exclude.insert(track_key(Some(&current.input), None, current.is_yt));
        }
        for queued in &guild.queue {
            exclude.insert(track_key(Some(&queued.input), None, queued.is_yt));
        }
        (
            guild.requesters.iter().copied().collect::<Vec<_>>(),
            exclude,
            guild.current.as_ref().map(|t| t.requester_id as i64),
        )
    };
    ensure_history_loaded(state);
    let candidate = {
        let history = state.music_history.lock().unwrap();
        let histories: Vec<(i64, Vec<crate::logic::vc::music::HistoryTrack>)> = requesters
            .iter()
            .map(|uid| (*uid as i64, history.user_tracks(*uid as i64)))
            .collect();
        let global_pool = history.all_tracks();
        let mut rng = RandRng;
        select_autoplay_candidate(
            &histories,
            &[],
            &global_pool,
            &exclude_keys,
            &mut rng,
            last_user,
        )
        .map(|(candidate, _kind)| candidate)
    };
    let Some(candidate) = candidate else {
        return;
    };
    let Some(input) = candidate.input.clone() else {
        return;
    };
    {
        let mut guild = guild_state.lock().unwrap();
        guild.autoplay_consecutive += 1;
    }
    let track = MusicTrack {
        input,
        title: candidate
            .title
            .clone()
            .unwrap_or_else(|| "自動再生".to_string()),
        duration: None,
        requester_id: candidate.user_id.unwrap_or(0) as u64,
        is_yt: candidate.is_yt,
    };
    start_track(ctx, state, guild_id, track).await;
}

/// 自動再生の選曲に使う乱数（rand クレート）。
struct RandRng;

impl AutoplayRng for RandRng {
    fn randrange(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            rand::random::<usize>() % n
        }
    }

    fn random(&mut self) -> f64 {
        rand::random::<f64>()
    }
}

/// 曲をキューへ入れる（serenity ベース。バックグラウンド読込・復旧と共用）。
/// 戻り値: (投入できたか, キューの位置。1始まり、開始した場合は 0)。
/// キューが上限に達していれば投入せず false を返す
/// （元: loader.enqueue_track の queue.full() チェック）。
async fn enqueue_track_serenity(
    ctx: &serenity::Context,
    state: &Arc<super::VcState>,
    guild_id: u64,
    text_channel_id: u64,
    track: MusicTrack,
) -> (bool, usize) {
    ensure_player_task(ctx, state, guild_id);
    let guild_state = state.music_guild(guild_id);
    let kick = {
        let mut guild = guild_state.lock().unwrap();
        if guild.queue.len() >= MAX_QUEUE_SIZE {
            return (false, guild.queue.len());
        }
        guild.text_channel_id = text_channel_id;
        guild.autoplay_consecutive = 0;
        guild.requesters.insert(track.requester_id);
        if guild.current.is_none() {
            guild.queue.push_front(track);
            true
        } else {
            guild.queue.push_back(track);
            false
        }
    };
    if kick {
        let next = {
            let mut guild = guild_state.lock().unwrap();
            pop_next(&mut guild)
        };
        if let Some(track) = next {
            start_track(ctx, state, guild_id, track).await;
        }
        (true, 0)
    } else {
        let guild = guild_state.lock().unwrap();
        (true, guild.queue.len())
    }
}

/// 曲をキューへ入れる。止まっていれば先頭を開始する。
/// 戻り値: (キューの位置。1始まり、開始した場合は 0)
pub async fn enqueue_and_kick(
    ctx: Context<'_>,
    guild_id: u64,
    track: MusicTrack,
) -> Result<usize, Error> {
    let (_, position) = enqueue_track_serenity(
        ctx.serenity_context(),
        &ctx.data().vc,
        guild_id,
        ctx.channel_id().get(),
        track,
    )
    .await;
    // キュー投入の節目でスナップショットを保存する
    // （元: loader.enqueue_track の _save_music_snapshot）。
    save_music_snapshot(&ctx.data().vc, guild_id);
    Ok(position)
}

// ---------------------------------------------------------------- コマンド

/// 音楽再生（元: /music、VoiceCog.MUSIC_ACTIONS）
#[poise::command(slash_command, rename = "music")]
pub async fn music(
    ctx: Context<'_>,
    #[description = "操作"] action: MusicAction,
    #[description = "URL・検索キーワード（再生/検索用）"] query: Option<String>,
    #[description = "数値（音量%・シーク秒など）"] value: Option<f64>,
    #[description = "音声ファイル（再生用）"] file: Option<serenity::Attachment>,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    match action {
        MusicAction::Play => play_impl(ctx, guild_id, query, file).await,
        MusicAction::Panel => panel_impl(ctx, guild_id).await,
        MusicAction::Pause => pause_impl(&MusicEnv::from_poise(ctx), guild_id).await,
        MusicAction::Skip => skip_impl(&MusicEnv::from_poise(ctx), guild_id).await,
        MusicAction::Stop => stop_impl(&MusicEnv::from_poise(ctx), guild_id).await,
        MusicAction::Queue => queue_impl(ctx, guild_id).await,
        MusicAction::Loop => loop_impl(&MusicEnv::from_poise(ctx), guild_id, query).await,
        MusicAction::Shuffle => shuffle_impl(&MusicEnv::from_poise(ctx), guild_id).await,
        MusicAction::Volume => volume_impl(ctx, guild_id, value).await,
        MusicAction::Search => search_impl(ctx, guild_id, query).await,
        MusicAction::Seek => seek_impl(ctx, guild_id, value).await,
        MusicAction::Playlist => open_playlist_panel(ctx, guild_id).await,
        MusicAction::Speed => speed_impl(ctx, guild_id, value).await,
        MusicAction::Eq => eq_impl(ctx, guild_id, query).await,
        MusicAction::Spatial => spatial_impl(ctx, guild_id, query).await,
        MusicAction::Files => {
            files_impl(ctx, guild_id, value.map(|v| v as i64).unwrap_or(20)).await
        }
    }
}

async fn play_impl(
    ctx: Context<'_>,
    guild_id: GuildId,
    query: Option<String>,
    file: Option<serenity::Attachment>,
) -> Result<(), Error> {
    // 参加していなければ自動で参加する（元: _play_impl → _ensure_music_connection）。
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
        "music",
        ctx.author().id.get(),
        &ctx.author().name,
        ctx.channel_id().get(),
    )
    .await
    {
        ctx.say(message).await?;
        return Ok(());
    }

    // プレイリスト URL は一括展開する（元: loader.py のバックグラウンド読込）。
    let input_str = query.clone().unwrap_or_default();
    let is_playlist = (input_str.contains("list=") && input_str.contains("youtube"))
        || crate::logic::vc::music::soundcloud_url_kind(&input_str) == Some("set");
    if crate::logic::vc::music::spotify_playlist_id(&input_str).is_some() {
        // 元: sources.py の start_spotify_playlist_load。受付メッセージを
        // 出し、展開とキュー投入はバックグラウンドで行う。
        let status = ctx
            .say(
                "Spotifyプレイリストの読込を受け付けました。バックグラウンドで曲一覧を取得します。",
            )
            .await?;
        let message = status.into_message().await?;
        let guild_state = ctx.data().vc.music_guild(guild_id.get());
        if let Some(old) = guild_state.lock().unwrap().playlist_load.take() {
            old.abort();
        }
        let sctx = ctx.serenity_context().clone();
        let state = ctx.data().vc.clone();
        let channel_id = ctx.channel_id();
        let requester_id = ctx.author().id.get();
        let guild_raw = guild_id.get();
        let handle = tokio::spawn(async move {
            spotify_load_task(
                &sctx,
                &state,
                guild_raw,
                channel_id,
                message.id,
                input_str,
                requester_id,
            )
            .await;
        });
        guild_state.lock().unwrap().playlist_load = Some(handle.abort_handle());
        return Ok(());
    }
    if is_playlist {
        match yt_playlist_entries(&input_str).await {
            Ok(entries) => {
                let mut added = 0usize;
                for entry in entries.into_iter().take(MAX_PLAYLIST_ITEMS) {
                    let track = MusicTrack {
                        input: entry.webpage_url.clone(),
                        title: entry.title.clone(),
                        duration: entry.duration,
                        requester_id: ctx.author().id.get(),
                        is_yt: true,
                    };
                    let full = {
                        let guild = ctx.data().vc.music_guild(guild_id.get());
                        let guild = guild.lock().unwrap();
                        guild.queue.len() >= MAX_QUEUE_SIZE
                    };
                    if full {
                        break;
                    }
                    enqueue_and_kick(ctx, guild_id.get(), track).await?;
                    added += 1;
                }
                ctx.say(format!(
                    "プレイリストから {added} 曲をキューへ追加しました。"
                ))
                .await?;
                return Ok(());
            }
            Err(e) => {
                ctx.say(format!("プレイリストの解析に失敗しました: {e}"))
                    .await?;
                return Ok(());
            }
        }
    }

    let track = if let Some(file) = file {
        MusicTrack {
            input: file.url.clone(),
            title: file.filename.clone(),
            duration: None,
            requester_id: ctx.author().id.get(),
            is_yt: false,
        }
    } else {
        let Some(query) = query.filter(|q| !q.trim().is_empty()) else {
            panel_impl(ctx, guild_id).await?;
            return Ok(());
        };
        if let Some(track) = resolve_attachment_id(ctx, guild_id, &query).await {
            track
        } else if is_direct_media_url(&query) {
            MusicTrack {
                title: query.clone(),
                input: query,
                duration: None,
                requester_id: ctx.author().id.get(),
                is_yt: false,
            }
        } else {
            match yt_extract(&query).await {
                Ok(info) => MusicTrack {
                    input: if info.webpage_url.is_empty() {
                        query.clone()
                    } else {
                        info.webpage_url.clone()
                    },
                    title: info.title,
                    duration: info.duration,
                    requester_id: ctx.author().id.get(),
                    is_yt: true,
                },
                Err(e) => {
                    ctx.say(format!("解析に失敗しました: {e}")).await?;
                    return Ok(());
                }
            }
        }
    };

    let queue_full = {
        let guild = ctx.data().vc.music_guild(guild_id.get());
        let guild = guild.lock().unwrap();
        guild.queue.len() >= MAX_QUEUE_SIZE
    };
    if queue_full {
        ctx.say(format!(
            "キューがいっぱいです（最大 {MAX_QUEUE_SIZE} 曲）。"
        ))
        .await?;
        return Ok(());
    }
    let title = track.title.clone();
    let position = enqueue_and_kick(ctx, guild_id.get(), track).await?;
    if position == 0 {
        ctx.say(format!("🎵 **{title}** を再生します。")).await?;
    } else {
        ctx.say(format!(
            "➕ **{title}** をキューに追加しました（{position} 番目）。"
        ))
        .await?;
    }
    Ok(())
}

async fn pause_impl(env: &MusicEnv<'_>, guild_id: GuildId) -> Result<(), Error> {
    ensure_same_channel(env, guild_id).await?;
    let guild_state = env.vc.music_guild(guild_id.get());
    let message = {
        let mut guild = guild_state.lock().unwrap();
        match guild.current_handle.as_ref() {
            None => None,
            Some(handle) => {
                if guild.paused {
                    let _ = handle.play();
                    guild.paused = false;
                    Some("▶️ 再開しました。")
                } else {
                    let _ = handle.pause();
                    guild.paused = true;
                    Some("⏸️ 一時停止しました。")
                }
            }
        }
    };
    match message {
        None => {
            env.ephemeral("再生中の曲がありません。").await?;
        }
        Some(message) => {
            env.say(message).await?;
        }
    }
    Ok(())
}

async fn skip_impl(env: &MusicEnv<'_>, guild_id: GuildId) -> Result<(), Error> {
    ensure_same_channel(env, guild_id).await?;
    let guild_state = env.vc.music_guild(guild_id.get());
    let (had_current, next) = {
        let mut guild = guild_state.lock().unwrap();
        if guild.current.is_none() {
            (false, None)
        } else {
            // 世代を進めてから止めることで、後から届く End 通知を無効化する。
            guild.current_seq += 1;
            if let Some(handle) = guild.current_handle.take() {
                let _ = handle.stop();
            }
            guild.paused = false;
            let finished = guild.current.take();
            // スキップとして履歴へ結果を記録する（元: _note_track_finished）。
            if let Some(finished) = &finished {
                let key = track_key(Some(&finished.input), None, finished.is_yt);
                let mut history = env.vc.music_history.lock().unwrap();
                history.record_outcome(finished.requester_id as i64, &key, false, env.vc.now());
            }
            // スキップでは1曲ループでも次へ進む（Python 版 _skip_impl と同じ）。
            let next = match guild.loop_mode {
                LoopMode::Queue => {
                    if let Some(finished) = finished {
                        guild.queue.push_back(finished);
                    }
                    pop_next(&mut guild)
                }
                _ => pop_next(&mut guild),
            };
            (true, next)
        }
    };
    if !had_current {
        env.ephemeral("再生中の曲がありません。").await?;
        return Ok(());
    }
    flush_music_history_if_needed(env.vc);
    if let Some(track) = next {
        start_track(env.serenity, env.vc, guild_id.get(), track).await;
    } else {
        save_music_snapshot(env.vc, guild_id.get());
    }
    env.say("⏭️ スキップしました。").await?;
    Ok(())
}

async fn stop_impl(env: &MusicEnv<'_>, guild_id: GuildId) -> Result<(), Error> {
    ensure_same_channel(env, guild_id).await?;
    let guild_state = env.vc.music_guild(guild_id.get());
    {
        let mut guild = guild_state.lock().unwrap();
        if let Some(handle) = guild.current_handle.take() {
            let _ = handle.stop();
        }
        guild.current = None;
        guild.current_seq += 1;
        guild.queue.clear();
        guild.paused = false;
    }
    // 停止で復旧対象は無くなる（スナップショットは削除される）。
    save_music_snapshot(env.vc, guild_id.get());
    env.say("完全に停止し、キューをクリアしました。").await?;
    Ok(())
}

fn queue_embed(guild: &MusicGuild) -> CreateEmbed {
    let mut embed = CreateEmbed::new().title("🎶 キュー");
    match &guild.current {
        Some(current) => {
            let duration = current
                .duration
                .map(|d| format_search_duration(d as i64))
                .unwrap_or_else(|| "--:--".to_string());
            embed = embed.description(format!("再生中: **{}**（{duration}）", current.title));
        }
        None => {
            embed = embed.description("再生中の曲はありません。");
        }
    }
    if guild.queue.is_empty() {
        embed = embed.field("待機中", "キューは空です。", false);
    } else {
        let lines: Vec<String> = guild
            .queue
            .iter()
            .take(10)
            .enumerate()
            .map(|(i, track)| {
                let duration = track
                    .duration
                    .map(|d| format_search_duration(d as i64))
                    .unwrap_or_else(|| "--:--".to_string());
                format!("{}. **{}**（{duration}）", i + 1, track.title)
            })
            .collect();
        let mut text = lines.join("\n");
        if guild.queue.len() > 10 {
            text += &format!("\n…ほか {} 曲", guild.queue.len() - 10);
        }
        embed = embed.field("待機中", text, false);
    }
    embed.field(
        "設定",
        format!(
            "ループ: {} / シャッフル: {} / 音量: {:.0}%",
            guild.loop_mode.label(),
            if guild.shuffle { "ON" } else { "OFF" },
            guild.volume_or_default() * 100.0
        ),
        false,
    )
}

async fn queue_impl(ctx: Context<'_>, guild_id: GuildId) -> Result<(), Error> {
    let guild_state = ctx.data().vc.music_guild(guild_id.get());
    let embed = {
        let guild = guild_state.lock().unwrap();
        queue_embed(&guild)
    };
    ctx.send(poise::CreateReply::default().embed(embed)).await?;
    Ok(())
}

async fn loop_impl(
    env: &MusicEnv<'_>,
    guild_id: GuildId,
    mode: Option<String>,
) -> Result<(), Error> {
    let guild_state = env.vc.music_guild(guild_id.get());
    let new_mode = {
        let mut guild = guild_state.lock().unwrap();
        match mode.as_deref() {
            Some("off") => guild.loop_mode = LoopMode::Off,
            Some("track") => guild.loop_mode = LoopMode::Track,
            Some("queue") => guild.loop_mode = LoopMode::Queue,
            Some(_) => {
                drop(guild);
                env.ephemeral("ループは off / track / queue のいずれかで指定してください。")
                    .await?;
                return Ok(());
            }
            None => guild.loop_mode = guild.loop_mode.next(),
        }
        guild.loop_mode
    };
    env.say(&format!("🔁 ループモード: **{}**", new_mode.label()))
        .await?;
    Ok(())
}

async fn shuffle_impl(env: &MusicEnv<'_>, guild_id: GuildId) -> Result<(), Error> {
    let guild_state = env.vc.music_guild(guild_id.get());
    let on = {
        let mut guild = guild_state.lock().unwrap();
        guild.shuffle = !guild.shuffle;
        guild.shuffle
    };
    env.say(&format!(
        "🔀 シャッフル: **{}**",
        if on { "ON" } else { "OFF" }
    ))
    .await?;
    Ok(())
}

async fn volume_impl(ctx: Context<'_>, guild_id: GuildId, value: Option<f64>) -> Result<(), Error> {
    let Some(percent) = value else {
        ctx.send(
            poise::CreateReply::default()
                .content("音量は数値（%）で指定してください。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    };
    let volume = (percent / 100.0).clamp(0.0, 2.0);
    let guild_state = ctx.data().vc.music_guild(guild_id.get());
    {
        let mut guild = guild_state.lock().unwrap();
        guild.volume = volume;
        if let Some(handle) = guild.current_handle.as_ref() {
            let _ = handle.set_volume(volume as f32);
        }
    }
    ctx.say(format!("🔊 音量を {:.0}% にしました。", volume * 100.0))
        .await?;
    Ok(())
}

// ---------------------------------------------------------------- 速度・EQ・立体音響・ファイル

/// この操作は Bot と同じ VC にいるメンバーだけが行える、の文言
/// （元: core/support/messages.py の MUSIC_VC_REQUIRED）。
const MUSIC_VC_REQUIRED_MESSAGE: &str =
    "この操作は、Bot が接続しているボイスチャンネルに参加しているメンバーだけが行えます。";

/// Python 版の VC チェック（Bot が接続しているときだけ、別 VC の
/// メンバーを弾く）。弾く場合は理由文を返す。
async fn music_vc_block_reason(ctx: Context<'_>, guild_id: GuildId) -> Option<String> {
    let bot_channel = super::bot_voice_channel(ctx.serenity_context(), guild_id).await?;
    let user_channel = super::user_voice_channel(ctx.serenity_context(), guild_id, ctx.author().id);
    if user_channel != Some(bot_channel) {
        Some(MUSIC_VC_REQUIRED_MESSAGE.to_string())
    } else {
        None
    }
}

/// 設定変更を再生中の曲へ即時反映する（元: panel.apply_immediate_setting）。
/// 再生位置を畳んで、同じ曲を現在位置から作り直す。
async fn apply_immediate_setting(ctx: Context<'_>, guild_id: GuildId, elapsed_speed: Option<f64>) {
    let guild_state = ctx.data().vc.music_guild(guild_id.get());
    let (track, position, paused) = {
        let mut guild = guild_state.lock().unwrap();
        let Some(current) = guild.current.clone() else {
            return;
        };
        if guild.current_handle.is_none() {
            return;
        }
        let speed = elapsed_speed.unwrap_or_else(|| guild.speed_or_default());
        let played = guild
            .started_at
            .map(|started| started.elapsed().as_secs_f64())
            .unwrap_or(0.0)
            * speed;
        guild.elapsed_offset += played;
        let position = guild.elapsed_offset;
        let paused = guild.paused;
        guild.current_seq += 1;
        if let Some(handle) = guild.current_handle.take() {
            let _ = handle.stop();
        }
        guild.current = None;
        (current, position, paused)
    };
    start_track_with(
        ctx.serenity_context(),
        &ctx.data().vc,
        guild_id.get(),
        track,
        position,
        paused,
        true,
    )
    .await;
}

/// 再生速度（元: panel._speed_impl）。範囲 0.5〜64。
async fn speed_impl(ctx: Context<'_>, guild_id: GuildId, value: Option<f64>) -> Result<(), Error> {
    let Some(value) = value else {
        ctx.send(
            poise::CreateReply::default()
                .content("速度は `value` に数値で指定してください。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    };
    if !(0.5..=64.0).contains(&value) {
        ctx.send(
            poise::CreateReply::default()
                .content("速度は 0.5 から 64 の間で指定してください。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    if let Some(reason) = music_vc_block_reason(ctx, guild_id).await {
        ctx.send(
            poise::CreateReply::default()
                .content(reason)
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let guild_state = ctx.data().vc.music_guild(guild_id.get());
    let previous_speed = {
        let mut guild = guild_state.lock().unwrap();
        let previous = guild.speed_or_default();
        guild.speed = value;
        previous
    };
    ctx.say(format!(
        "{} 再生速度を `{}` 倍に設定しました（現在位置から反映）。",
        crate::logic::support::emojis::THU,
        py_float(value)
    ))
    .await?;
    apply_immediate_setting(ctx, guild_id, Some(previous_speed)).await;
    Ok(())
}

/// EQ（元: panel._eq_impl）。プリセット名ならプリセット、それ以外は
/// カスタムフィルタとして保持する。曲は再開せず次曲から効く。
async fn eq_impl(ctx: Context<'_>, guild_id: GuildId, mode: Option<String>) -> Result<(), Error> {
    let mode = mode
        .map(|mode| mode.trim().to_string())
        .filter(|mode| !mode.is_empty())
        .unwrap_or_else(|| "flat".to_string());
    if let Some(reason) = music_vc_block_reason(ctx, guild_id).await {
        ctx.send(
            poise::CreateReply::default()
                .content(reason)
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let guild_state = ctx.data().vc.music_guild(guild_id.get());
    let message = {
        let mut guild = guild_state.lock().unwrap();
        if crate::logic::vc::music::eq_setting(&mode).is_some() {
            guild.eq = mode.clone();
            guild.custom_eq_filter = None;
            format!("🎬 エフェクトをプリセット `{mode}` に変更しました。")
        } else {
            guild.eq = "custom".to_string();
            guild.custom_eq_filter = Some(mode.clone());
            format!(
                "{} カスタムEQフィルターを設定しました:\n`{mode}`",
                crate::logic::support::emojis::GEAR
            )
        }
    };
    ctx.say(message).await?;
    Ok(())
}

/// 立体音響パネルの Embed（元: spatial.spatial_panel_embed）。
/// エンジン行は実測テーブルの読み込み状態で出し分ける（Python 版は
/// load_hrtf_tables / load_speakers の成否で表示する）。
fn spatial_embed(guild: &MusicGuild) -> CreateEmbed {
    let hrtf_label = if spatial_hrtf_tables().is_real {
        "実測 (KEMAR)"
    } else {
        "簡易"
    };
    let speaker_label = if spatial_speaker_set().is_some() {
        "実測"
    } else {
        "簡易"
    };
    let room_m = guild.spatial_room_m_or_default();
    let room_label = match room_m {
        3.0 => "小部屋",
        6.0 => "リビング",
        12.0 => "大部屋",
        25.0 => "ホール",
        _ => "",
    };
    let room_text = if room_label.is_empty() {
        format!("{} ({room_m:.0}m)", py_float(room_m))
    } else {
        format!("{room_label} ({room_m:.0}m)")
    };
    let speaker_name = match guild.spatial_speaker_or_default() {
        "studio" => "🎙️ スタジオモニター（Neumann KH120A）".to_string(),
        "theater" => "🎬 シアター（Tannoy System 1200）".to_string(),
        "pa" => format!(
            "{} PAスピーカー（Yamaha DXR8）",
            crate::logic::support::emojis::VOL
        ),
        "small" => "📻 小型スピーカー（Genelec 8020）".to_string(),
        other => other.to_string(),
    };
    CreateEmbed::new()
        .title("🎧 立体音響の設定")
        .description(format!(
            "現在のモード: **{}**\n音像の距離: **{}x**\n部屋のリバーブ: **{}**\n部屋の広さ: **{}**\nスピーカー特性: **{}**\n5帯域立体回転: **{}**\nエンジン: HRTF: **{}** / リバーブ: **FDN** / スピーカー: **{}**",
            guild.eq_mode(),
            py_float(guild.spatial_distance_or_default()),
            py_float(guild.spatial_room_size_or_default()),
            room_text,
            speaker_name,
            if guild.is_rotating() { "ON" } else { "OFF" },
            hrtf_label,
            speaker_label,
        ))
        .color(0x3498DB)
}

/// 立体音響パネルの部品（元: spatial.SpatialControlView）。
fn spatial_components(guild: &MusicGuild) -> Vec<CreateActionRow> {
    let rot_label = match guild.spatial_rot_mode_or_default() {
        "off" => "回転: OFF",
        "3d" => "🪐 回転: 3D",
        "live" => "🎤 回転: ライブ",
        _ => "🌀 回転: 通常",
    };
    let mark = |options: Vec<(CreateSelectMenuOption, String)>, current: &str| {
        options
            .into_iter()
            .map(|(option, value)| option.default_selection(value == current))
            .collect::<Vec<_>>()
    };
    let opt = |label: &str, value: &str, description: Option<&str>| {
        let mut option = CreateSelectMenuOption::new(label, value);
        if let Some(description) = description {
            option = option.description(description);
        }
        (option, value.to_string())
    };
    vec![
        CreateActionRow::Buttons(vec![
            CreateButton::new("music:spatial:rot")
                .label(rot_label)
                .style(serenity::ButtonStyle::Primary),
            CreateButton::new("music:spatial:on")
                .label("🎧 Spatial ON")
                .style(serenity::ButtonStyle::Primary),
        ]),
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                "music:spatial:reverb",
                CreateSelectMenuKind::String {
                    options: mark(
                        vec![
                            opt("リバーブ OFF (0.0)", "0.0", Some("残響なし・ドライな音")),
                            opt("控えめ (0.15)", "0.15", Some("小さな防音室程度の響き")),
                            opt("標準 (0.3)", "0.3", Some("一般的なリスニングルーム")),
                            opt("深い残響 (0.5)", "0.5", Some("ライブハウス・スタジオ感")),
                            opt(
                                "大空間ホール (0.75)",
                                "0.75",
                                Some("コンサートホール級の豊かな残響"),
                            ),
                        ],
                        &py_float(guild.spatial_room_size_or_default()),
                    ),
                },
            )
            .placeholder("部屋のリバーブ (残響量) を選択..."),
        ),
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                "music:spatial:distance",
                CreateSelectMenuKind::String {
                    options: mark(
                        vec![
                            opt("すぐ近く (0.5x)", "0.5", None),
                            opt("近い (1.0x)", "1.0", None),
                            opt("やや近い (1.5x)", "1.5", None),
                            opt("標準 (2.0x)", "2.0", None),
                            opt("遠め (3.0x)", "3.0", None),
                            opt("遠い (5.0x)", "5.0", None),
                            opt("かなり遠い (8.0x)", "8.0", None),
                        ],
                        &py_float(guild.spatial_distance_or_default()),
                    ),
                },
            )
            .placeholder("音像の距離を選択..."),
        ),
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                "music:spatial:speaker",
                CreateSelectMenuKind::String {
                    options: mark(
                        vec![
                            opt("スタジオモニター (Neumann KH120A 実測)", "studio", None),
                            opt("シアター用 (Tannoy System 1200 実測)", "theater", None),
                            opt("PAスピーカー (Yamaha DXR8 実測)", "pa", None),
                            opt("小型スピーカー (Genelec 8020 実測)", "small", None),
                        ],
                        guild.spatial_speaker_or_default(),
                    ),
                },
            )
            .placeholder("スピーカー特性を選択..."),
        ),
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                "music:spatial:room",
                CreateSelectMenuKind::String {
                    options: mark(
                        vec![
                            opt("小部屋 (3m)", "3.0", Some("タイトで近い反響")),
                            opt("リビング (6m)", "6.0", Some("標準的な部屋の響き")),
                            opt("大部屋 (12m)", "12.0", Some("広がりのある残響")),
                            opt("ホール (25m)", "25.0", Some("長い残響のコンサートホール")),
                        ],
                        &py_float(guild.spatial_room_m_or_default()),
                    ),
                },
            )
            .placeholder("部屋の広さを選択..."),
        ),
    ]
}

/// 立体音響パネルを開く（元: panel._spatial_panel / SpatialControlView）。
pub async fn open_spatial_panel(ctx: Context<'_>, guild_id: GuildId) -> Result<(), Error> {
    use poise::futures_util::StreamExt;
    let guild_state = ctx.data().vc.music_guild(guild_id.get());
    let (embed, components) = {
        let guild = guild_state.lock().unwrap();
        (spatial_embed(&guild), spatial_components(&guild))
    };
    let reply = ctx
        .send(
            poise::CreateReply::default()
                .embed(embed)
                .components(components),
        )
        .await?;
    let mut message = reply.into_message().await?;
    let shard = ctx.serenity_context().shard.clone();
    let mut stream = Box::pin(
        message
            .await_component_interactions(&shard)
            .timeout(Duration::from_secs(
                crate::logic::vc::music::PANEL_TIMEOUT_SECONDS,
            ))
            .stream(),
    );
    while let Some(interaction) = stream.next().await {
        // パネルの操作は Bot と同じ VC のメンバーだけ（元: _require_same_vc）。
        let user_channel =
            super::user_voice_channel(ctx.serenity_context(), guild_id, interaction.user.id);
        let bot_channel = super::bot_voice_channel(ctx.serenity_context(), guild_id).await;
        if bot_channel.is_some() && user_channel != bot_channel {
            let _ = interaction
                .create_response(
                    ctx.serenity_context(),
                    serenity::CreateInteractionResponse::Message(
                        serenity::CreateInteractionResponseMessage::new()
                            .content(MUSIC_VC_REQUIRED_MESSAGE)
                            .ephemeral(true),
                    ),
                )
                .await;
            continue;
        }
        let _ = interaction
            .create_response(
                ctx.serenity_context(),
                serenity::CreateInteractionResponse::Acknowledge,
            )
            .await;
        let custom_id = interaction.data.custom_id.as_str();
        let mut apply_now = false;
        {
            let mut guild = guild_state.lock().unwrap();
            match custom_id {
                "music:spatial:rot" => {
                    let next = match guild.spatial_rot_mode_or_default() {
                        "standard" => "3d",
                        "3d" => "live",
                        "live" => "off",
                        _ => "standard",
                    };
                    guild.spatial_rot_mode = next.to_string();
                }
                "music:spatial:on" => {
                    guild.eq = "spatial".to_string();
                    apply_now = true;
                }
                "music:spatial:reverb" => {
                    if let serenity::ComponentInteractionDataKind::StringSelect { values } =
                        &interaction.data.kind
                    {
                        if let Some(value) = values.first().and_then(|v| v.parse::<f64>().ok()) {
                            guild.spatial_room_size = Some(value);
                        }
                    }
                }
                "music:spatial:distance" => {
                    if let serenity::ComponentInteractionDataKind::StringSelect { values } =
                        &interaction.data.kind
                    {
                        if let Some(value) = values.first().and_then(|v| v.parse::<f64>().ok()) {
                            guild.spatial_distance = Some(value);
                        }
                    }
                }
                "music:spatial:speaker" => {
                    if let serenity::ComponentInteractionDataKind::StringSelect { values } =
                        &interaction.data.kind
                    {
                        if let Some(value) = values.first() {
                            guild.spatial_speaker = value.clone();
                        }
                    }
                }
                "music:spatial:room" => {
                    if let serenity::ComponentInteractionDataKind::StringSelect { values } =
                        &interaction.data.kind
                    {
                        if let Some(value) = values.first().and_then(|v| v.parse::<f64>().ok()) {
                            guild.spatial_room_m = Some(value);
                        }
                    }
                }
                _ => {}
            }
        }
        if apply_now {
            apply_immediate_setting(ctx, guild_id, None).await;
        }
        let (embed, components) = {
            let guild = guild_state.lock().unwrap();
            (spatial_embed(&guild), spatial_components(&guild))
        };
        let _ = message
            .edit(
                ctx.serenity_context(),
                serenity::EditMessage::new()
                    .embed(embed)
                    .components(components),
            )
            .await;
    }
    Ok(())
}

/// 立体音響（元: panel._spatial_impl）。引数が無ければパネルを開き、
/// 指定があればリバーブの値を検証して設定する。
async fn spatial_impl(
    ctx: Context<'_>,
    guild_id: GuildId,
    query: Option<String>,
) -> Result<(), Error> {
    let mut feedback: Option<f64> = None;
    let mut wet: Option<f64> = None;
    let mut resolution: Option<i64> = None;
    if let Some(query) = query.as_deref() {
        for token in query.split_whitespace() {
            let Some((key, value)) = token.split_once([':', '=']) else {
                continue;
            };
            match key {
                "feedback" => feedback = value.parse().ok(),
                "wet" => wet = value.parse().ok(),
                "resolution" => resolution = value.parse().ok(),
                _ => {}
            }
        }
    }
    if feedback.is_none() && wet.is_none() && resolution.is_none() {
        return open_spatial_panel(ctx, guild_id).await;
    }
    if let Some(feedback) = feedback {
        if !(0.0..=0.95).contains(&feedback) {
            ctx.send(
                poise::CreateReply::default()
                    .content(
                        "フィードバック値（残響の長さ）は 0.0 〜 0.95 の間で指定してください。",
                    )
                    .ephemeral(true),
            )
            .await?;
            return Ok(());
        }
    }
    if let Some(wet) = wet {
        if !(0.0..=1.0).contains(&wet) {
            ctx.send(
                poise::CreateReply::default()
                    .content("ウェット量（残響の音量）は 0.0 〜 1.0 の間で指定してください。")
                    .ephemeral(true),
            )
            .await?;
            return Ok(());
        }
    }
    if let Some(resolution) = resolution {
        if resolution != 4 && resolution != 8 {
            ctx.send(
                poise::CreateReply::default()
                    .content("解像度は `4` (通常) または `8` (高解像度・滑らか) のどちらかを指定してください。")
                    .ephemeral(true),
            )
            .await?;
            return Ok(());
        }
    }
    let guild_state = ctx.data().vc.music_guild(guild_id.get());
    let mut lines: Vec<String> = Vec::new();
    {
        let mut guild = guild_state.lock().unwrap();
        if let Some(feedback) = feedback {
            guild.fdn_feedback = Some(feedback);
            lines.push(format!(
                "{} リバーブのフィードバック（長さ）を `{}` に設定しました。",
                crate::logic::support::emojis::CROCK,
                py_float(feedback)
            ));
        }
        if let Some(wet) = wet {
            guild.fdn_wet = Some(wet);
            lines.push(format!(
                "💧 残響のミックス（ウェット量）を `{}` に設定しました。",
                py_float(wet)
            ));
        }
        if let Some(resolution) = resolution {
            guild.fdn_resolution = Some(resolution);
            let mode_str = if resolution == 8 {
                "8 (高解像度)"
            } else {
                "4 (通常)"
            };
            lines.push(format!(
                "{} リバーブ解像度を `{resolution}` に切り替えました。\n現在のモード: **{mode_str}**",
                crate::logic::support::emojis::GEAR
            ));
        }
    }
    ctx.say(lines.join("\n")).await?;
    Ok(())
}

/// チャンネル内音声リスト（元: playback._files_impl）。
async fn files_impl(ctx: Context<'_>, guild_id: GuildId, limit: i64) -> Result<(), Error> {
    let _ = guild_id;
    let limit = limit.clamp(1, 100);
    ctx.defer().await?;
    let messages = ctx
        .channel_id()
        .messages(
            ctx.serenity_context(),
            serenity::GetMessages::new().limit(limit as u8),
        )
        .await
        .unwrap_or_default();
    let mut lines: Vec<String> = Vec::new();
    for message in &messages {
        if let Some(attachment) = message.attachments.first() {
            let b62 = crate::logic::vc::music::encode_full_id(
                guild_id.get(),
                ctx.channel_id().get(),
                message.id.get(),
            );
            lines.push(format!("`{b62}` : **{}**", attachment.filename));
        }
    }
    let mut description =
        "このサーバー内で再生可能な音声ID（`/vc` の音楽操作パネルから再生できます）\n".to_string();
    description.push_str(&"─".repeat(20));
    description.push('\n');
    if lines.is_empty() {
        description.push_str("音声ファイルは見つかりませんでした。");
    } else {
        description.push_str(&lines.join("\n"));
    }
    let description: String = description.chars().take(4000).collect();
    ctx.send(
        poise::CreateReply::default().embed(
            CreateEmbed::new()
                .title("チャンネル内音声リスト")
                .description(description),
        ),
    )
    .await?;
    Ok(())
}

/// /vc パネルからの音声ファイル ID 一覧。
pub async fn open_files(ctx: Context<'_>, guild_id: GuildId) -> Result<(), Error> {
    files_impl(ctx, guild_id, 20).await
}

/// 音声ファイル ID から添付を解決する（元: loader.get_attachment_info）。
async fn resolve_attachment_id(
    ctx: Context<'_>,
    guild_id: GuildId,
    query: &str,
) -> Option<MusicTrack> {
    if query.split_whitespace().count() != 1 || !query.chars().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    let (target_guild, channel_id, message_id) = crate::logic::vc::music::decode_full_id(query)?;
    if target_guild != guild_id.get() {
        return None;
    }
    let message = serenity::ChannelId::new(channel_id)
        .message(ctx.serenity_context(), serenity::MessageId::new(message_id))
        .await
        .ok()?;
    let attachment = message.attachments.first()?;
    Some(MusicTrack {
        input: attachment.url.clone(),
        title: attachment.filename.clone(),
        duration: None,
        requester_id: ctx.author().id.get(),
        is_yt: false,
    })
}

async fn search_impl(
    ctx: Context<'_>,
    guild_id: GuildId,
    query: Option<String>,
) -> Result<(), Error> {
    let _ = guild_id;
    let Some(query) = query.filter(|q| !q.trim().is_empty()) else {
        ctx.send(
            poise::CreateReply::default()
                .content("検索キーワードを指定してください。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    };
    ctx.defer().await?;
    match yt_search(&query, 10).await {
        Ok(results) if !results.is_empty() => {
            let lines: Vec<String> = results
                .iter()
                .enumerate()
                .map(|(i, info)| {
                    let duration = info
                        .duration
                        .map(|d| format_search_duration(d as i64))
                        .unwrap_or_else(|| "--:--".to_string());
                    format!("{}. **{}**（{duration}）", i + 1, info.title)
                })
                .collect();
            ctx.say(format!(
                "🔍 「{query}」の検索結果\n{}\n再生するには `/music` の「再生」に URL かキーワードを指定してください。",
                lines.join("\n")
            ))
            .await?;
        }
        Ok(_) => {
            ctx.say("検索結果が見つかりませんでした。").await?;
        }
        Err(e) => {
            ctx.say(format!("検索に失敗しました: {e}")).await?;
        }
    }
    Ok(())
}

fn panel_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new("music:pause").label("⏯ 一時停止/再開"),
        CreateButton::new("music:skip").label("⏭ スキップ"),
        CreateButton::new("music:stop").label("⏹ 停止"),
        CreateButton::new("music:loop").label("🔁 ループ"),
        CreateButton::new("music:shuffle").label("🔀 シャッフル"),
    ])]
}

/// パネルのボタン操作を実行する（戻り値 true でパネルを閉じる）。
/// poise 文脈・serenity 文脈の両駆動ループから使う共通処理。
/// 同一チャンネル確認は押した人に対して行う（元: _require_same_vc）。
async fn handle_panel_action(env: &MusicEnv<'_>, guild_id: GuildId, action: &str) -> bool {
    match action {
        "music:pause" => {
            let _ = pause_impl(env, guild_id).await;
            false
        }
        "music:skip" => {
            let _ = skip_impl(env, guild_id).await;
            false
        }
        "music:stop" => {
            let _ = stop_impl(env, guild_id).await;
            true
        }
        "music:loop" => {
            let _ = loop_impl(env, guild_id, None).await;
            false
        }
        "music:shuffle" => {
            let _ = shuffle_impl(env, guild_id).await;
            false
        }
        _ => false,
    }
}

/// 操作パネル（元: panel.py / ui.py の VoiceControlView）。
async fn panel_impl(ctx: Context<'_>, guild_id: GuildId) -> Result<(), Error> {
    use poise::futures_util::StreamExt;
    // この操作で新規接続した場合はパネルをここで出すので、VC参加時の
    // 自動開始（ミュージックパネル）が二重に投稿しないよう控えを残す
    // （元: _panel_impl の note_self_started）。
    {
        let now = ctx.data().vc.now();
        ctx.data().vc.auto_start_notes.lock().unwrap().note(
            guild_id.get() as i64,
            "music_panel",
            now,
        );
    }
    let guild_state = ctx.data().vc.music_guild(guild_id.get());
    let embed = {
        let guild = guild_state.lock().unwrap();
        queue_embed(&guild)
    };
    let reply = ctx
        .send(
            poise::CreateReply::default()
                .embed(embed)
                .components(panel_components()),
        )
        .await?;
    let mut message = reply.into_message().await?;
    // パネル参照を復旧スナップショット用に保持する（元: panel_message）。
    guild_state.lock().unwrap().panel_ref = Some((ctx.channel_id().get(), message.id.get()));
    // スナップショットへ新しいパネル参照を反映する（元: _panel_impl の
    // _save_music_snapshot）。
    save_music_snapshot(&ctx.data().vc, guild_id.get());
    let shard = ctx.serenity_context().shard.clone();
    let mut stream = Box::pin(
        message
            .await_component_interactions(&shard)
            .timeout(Duration::from_secs(
                crate::logic::vc::music::PANEL_TIMEOUT_SECONDS,
            ))
            .stream(),
    );
    while let Some(interaction) = stream.next().await {
        let action = interaction.data.custom_id.clone();
        let _ = interaction
            .create_response(
                ctx.serenity_context(),
                serenity::CreateInteractionResponse::Acknowledge,
            )
            .await;
        let env = MusicEnv {
            vc: &ctx.data().vc,
            serenity: ctx.serenity_context(),
            author_id: interaction.user.id,
            reply: MusicReply::Poise(ctx),
        };
        let close = handle_panel_action(&env, guild_id, &action).await;
        let embed = {
            let guild = guild_state.lock().unwrap();
            queue_embed(&guild)
        };
        let _ = message
            .edit(
                ctx.serenity_context(),
                serenity::EditMessage::new()
                    .embed(embed)
                    .components(panel_components()),
            )
            .await;
        if close {
            break;
        }
    }
    Ok(())
}

/// 操作パネルを serenity レベルで投稿し、駆動ループを別タスクで回す
/// （元: auto_start の _start_music_panel → _panel_impl の投稿部分）。
/// 戻り値は投稿したパネルメッセージ。パネル参照はスナップショットへ
/// 反映済み（呼び出し側は panel_ref の有無で成否を検証できる）。
pub async fn post_panel_serenity(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: u64,
    channel_id: u64,
) -> Result<serenity::Message, Error> {
    let guild_state = data.vc.music_guild(guild_id);
    let embed = {
        let guild = guild_state.lock().unwrap();
        queue_embed(&guild)
    };
    let message = ChannelId::new(channel_id)
        .send_message(
            ctx,
            CreateMessage::new()
                .embed(embed)
                .components(panel_components()),
        )
        .await?;
    guild_state.lock().unwrap().panel_ref = Some((channel_id, message.id.get()));
    save_music_snapshot(&data.vc, guild_id);
    spawn_panel_driver(ctx.clone(), data.vc.clone(), guild_id, message.clone());
    Ok(message)
}

/// 既存のパネルメッセージへ駆動ループを付け直す（復旧時の再装着。
/// 元: restore.py が panel_message を取り直して View を付け直す部分）。
/// 新規投稿はしない。
pub fn attach_panel_driver(
    ctx: &serenity::Context,
    vc: &Arc<super::VcState>,
    guild_id: u64,
    message: serenity::Message,
) {
    spawn_panel_driver(ctx.clone(), vc.clone(), guild_id, message);
}

/// パネル駆動ループを別タスクで起動する（serenity 文脈専用）。
fn spawn_panel_driver(
    ctx: serenity::Context,
    vc: Arc<super::VcState>,
    guild_id: u64,
    message: serenity::Message,
) {
    tokio::spawn(async move {
        drive_panel_loop(ctx, vc, guild_id, message).await;
    });
}

/// serenity 文脈のパネル駆動ループ。フィードバックはパネルの
/// チャンネルへの通常投稿（MusicReply::Channel）。
async fn drive_panel_loop(
    ctx: serenity::Context,
    vc: Arc<super::VcState>,
    guild_id: u64,
    mut message: serenity::Message,
) {
    use poise::futures_util::StreamExt;
    let shard = ctx.shard.clone();
    let mut stream = Box::pin(
        message
            .await_component_interactions(&shard)
            .timeout(Duration::from_secs(
                crate::logic::vc::music::PANEL_TIMEOUT_SECONDS,
            ))
            .stream(),
    );
    while let Some(interaction) = stream.next().await {
        let action = interaction.data.custom_id.clone();
        let _ = interaction
            .create_response(&ctx, serenity::CreateInteractionResponse::Acknowledge)
            .await;
        let env = MusicEnv {
            vc: &vc,
            serenity: &ctx,
            author_id: interaction.user.id,
            reply: MusicReply::Channel(message.channel_id),
        };
        let close = handle_panel_action(&env, GuildId::new(guild_id), &action).await;
        let embed = {
            let guild = vc.music_guild(guild_id);
            let guild = guild.lock().unwrap();
            queue_embed(&guild)
        };
        let _ = message
            .edit(
                &ctx,
                serenity::EditMessage::new()
                    .embed(embed)
                    .components(panel_components()),
            )
            .await;
        if close {
            break;
        }
    }
}

// ---------------------------------------------------------------- seek

/// シーク（元: playback.py の seek）。value は絶対秒。
async fn seek_impl(ctx: Context<'_>, guild_id: GuildId, value: Option<f64>) -> Result<(), Error> {
    let Some(seconds) = value else {
        ctx.send(
            poise::CreateReply::default()
                .content("シーク先の秒数を `value` に指定してください。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    };
    let handle = {
        let guild = ctx.data().vc.music_guild(guild_id.get());
        let guild = guild.lock().unwrap();
        guild.current_handle.clone()
    };
    let Some(handle) = handle else {
        ctx.send(
            poise::CreateReply::default()
                .content("再生中の曲がありません。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    };
    let position = Duration::from_secs_f64(seconds.max(0.0));
    // TrackHandle::seek はコマンドをキューへ送る（戻り値は完了通知用）。
    let _callback = handle.seek(position);
    ctx.say(format!("⏩ {} 秒の位置へシークしました。", seconds as i64))
        .await?;
    Ok(())
}

// ---------------------------------------------------------------- 自動再生・履歴

/// 自動再生の切替と再生履歴の表示（元: music_autoplay パネル）。
pub async fn autoplay_impl(ctx: Context<'_>, guild_id: GuildId) -> Result<(), Error> {
    ensure_history_loaded(&ctx.data().vc);
    let guild_state = ctx.data().vc.music_guild(guild_id.get());
    let now_on = {
        let mut guild = guild_state.lock().unwrap();
        guild.autoplay = !guild.autoplay;
        guild.autoplay
    };
    let (mine, global) = {
        let history = ctx.data().vc.music_history.lock().unwrap();
        (
            history.user_tracks(ctx.author().id.get() as i64),
            history.all_tracks(),
        )
    };
    let mut lines = vec![format!(
        "🔁 自動再生を **{}** にしました（キューが尽きたら履歴から補充します）。",
        if now_on { "ON" } else { "OFF" }
    )];
    if !mine.is_empty() {
        lines.push("\n🎧 **あなたの再生履歴（多い順）**".to_string());
        for track in mine.iter().take(5) {
            lines.push(format!(
                "- {}（{} 回）",
                track.title.clone().unwrap_or_else(|| track.key.clone()),
                track.count
            ));
        }
    }
    if !global.is_empty() {
        lines.push("\n🌐 **全体の再生履歴（多い順）**".to_string());
        for track in global.iter().take(5) {
            lines.push(format!(
                "- {}（{} 回）",
                track.title.clone().unwrap_or_else(|| track.key.clone()),
                track.count
            ));
        }
    }
    if mine.is_empty() && global.is_empty() {
        lines.push("再生履歴はまだありません。".to_string());
    }
    ctx.say(lines.join("\n")).await?;
    Ok(())
}

// ---------------------------------------------------------------- プレイリスト

/// プレイリストの保存先（元: playlists.py の個人プレイリスト）。
fn playlists_path() -> std::path::PathBuf {
    std::env::var("MUSIC_PLAYLISTS_PATH")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::path::PathBuf::from("data/music_playlists.json"))
}

fn load_playlists() -> serde_json::Value {
    std::fs::read_to_string(playlists_path())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_else(|| serde_json::json!({}))
}

fn save_playlists(value: &serde_json::Value) {
    let path = playlists_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, value.to_string()).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

/// ユーザーのプレイリスト名一覧。
fn user_playlist_names(store: &serde_json::Value, user_id: u64) -> Vec<String> {
    store
        .get(user_id.to_string())
        .and_then(|v| v.as_object())
        .map(|obj| obj.keys().cloned().collect())
        .unwrap_or_default()
}

/// プレイリストパネル（元: playlists.py の管理パネル）。
/// 保存（現在曲＋キュー）/ 読み込み / 削除ができる。
pub async fn open_playlist_panel(ctx: Context<'_>, guild_id: GuildId) -> Result<(), Error> {
    use poise::futures_util::StreamExt;
    let user_id = ctx.author().id.get();
    let store = load_playlists();
    let names = user_playlist_names(&store, user_id);
    let description = if names.is_empty() {
        "保存済みのプレイリストはありません。「保存」ボタンで現在曲＋キューを保存できます。"
            .to_string()
    } else {
        names
            .iter()
            .map(|name| {
                let count = store
                    .get(user_id.to_string())
                    .and_then(|u| u.get(name))
                    .and_then(|p| p.as_array())
                    .map(|a| a.len())
                    .unwrap_or(0);
                format!("- **{name}**（{count} 曲）")
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let mut components = vec![CreateActionRow::Buttons(vec![CreateButton::new(
        "playlist:save",
    )
    .label("💾 現在のキューを保存")])];
    if !names.is_empty() {
        let options: Vec<CreateSelectMenuOption> = names
            .iter()
            .take(25)
            .map(|name| CreateSelectMenuOption::new(name.clone(), name.clone()))
            .collect();
        components.push(CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                "playlist:load",
                CreateSelectMenuKind::String {
                    options: options.clone(),
                },
            )
            .placeholder("読み込むプレイリスト"),
        ));
        components.push(CreateActionRow::SelectMenu(
            CreateSelectMenu::new("playlist:delete", CreateSelectMenuKind::String { options })
                .placeholder("削除するプレイリスト"),
        ));
    }
    let reply = ctx
        .send(
            poise::CreateReply::default()
                .embed(
                    CreateEmbed::new()
                        .title("🎶 プレイリスト")
                        .description(description),
                )
                .components(components)
                .ephemeral(true),
        )
        .await?;
    let message = reply.into_message().await?;
    let shard = ctx.serenity_context().shard.clone();
    let mut stream = Box::pin(
        message
            .await_component_interactions(&shard)
            .author_id(ctx.author().id)
            .timeout(Duration::from_secs(300))
            .stream(),
    );
    while let Some(interaction) = stream.next().await {
        match interaction.data.custom_id.as_str() {
            "playlist:save" => {
                let modal = serenity::CreateModal::new("playlist:name", "プレイリストを保存")
                    .components(vec![CreateActionRow::InputText(
                        serenity::CreateInputText::new(
                            serenity::InputTextStyle::Short,
                            "プレイリスト名",
                            "name",
                        )
                        .required(true)
                        .max_length(50),
                    )]);
                let Some(submit) = crate::features::game::lobby::prompt_modal(
                    ctx.serenity_context(),
                    &shard,
                    &interaction,
                    modal,
                    "playlist:name",
                    user_id,
                    Duration::from_secs(300),
                )
                .await
                else {
                    continue;
                };
                let _ = submit
                    .create_response(
                        ctx.serenity_context(),
                        serenity::CreateInteractionResponse::Acknowledge,
                    )
                    .await;
                let name = match &submit.data.components[0].components[0] {
                    serenity::ActionRowComponent::InputText(input) => {
                        input.value.clone().unwrap_or_default()
                    }
                    _ => String::new(),
                };
                let name = name.trim().to_string();
                if name.is_empty() {
                    continue;
                }
                // 現在曲＋キューを保存形にする（元: _serialize_personal_playlist）。
                let tracks = {
                    let guild = ctx.data().vc.music_guild(guild_id.get());
                    let guild = guild.lock().unwrap();
                    let current = guild.current.as_ref().map(|t| CurrentTrack {
                        stream_url: t.input.clone(),
                        title: t.title.clone(),
                        duration: t.duration,
                        b62_id: None,
                        is_yt: t.is_yt,
                    });
                    let page_url = guild
                        .current
                        .as_ref()
                        .filter(|t| t.is_yt)
                        .map(|t| t.input.clone());
                    let queue: Vec<QueueItem> = guild
                        .queue
                        .iter()
                        .map(|t| QueueItem {
                            input: t.input.clone(),
                            title: t.title.clone(),
                            b62_id: None,
                            is_yt: t.is_yt,
                        })
                        .collect();
                    serialize_personal_playlist(current.as_ref(), page_url.as_deref(), &queue)
                };
                if tracks.is_empty() {
                    let _ = ctx.say("保存できる曲がありません。").await;
                    continue;
                }
                let mut store = load_playlists();
                let entry = serde_json::Value::Array(
                    tracks
                        .iter()
                        .map(|t| {
                            serde_json::json!({
                                "input": t.input,
                                "title": t.title,
                                "is_yt": t.is_youtube,
                            })
                        })
                        .collect(),
                );
                store
                    .as_object_mut()
                    .unwrap()
                    .entry(user_id.to_string())
                    .or_insert_with(|| serde_json::json!({}))
                    .as_object_mut()
                    .unwrap()
                    .insert(name.clone(), entry);
                save_playlists(&store);
                let _ = ctx
                    .say(format!(
                        "💾 プレイリスト「{name}」を保存しました（{} 曲）。",
                        tracks.len()
                    ))
                    .await;
            }
            "playlist:load" => {
                let _ = interaction
                    .create_response(
                        ctx.serenity_context(),
                        serenity::CreateInteractionResponse::Acknowledge,
                    )
                    .await;
                let serenity::ComponentInteractionDataKind::StringSelect { values } =
                    &interaction.data.kind
                else {
                    continue;
                };
                let Some(name) = values.first() else { continue };
                let store = load_playlists();
                let tracks = store
                    .get(user_id.to_string())
                    .and_then(|u| u.get(name))
                    .and_then(|p| p.as_array())
                    .cloned()
                    .unwrap_or_default();
                let mut added = 0usize;
                for item in tracks.iter().take(MAX_PLAYLIST_ITEMS) {
                    let Some(input) = item.get("input").and_then(|v| v.as_str()) else {
                        continue;
                    };
                    let track = MusicTrack {
                        input: input.to_string(),
                        title: item
                            .get("title")
                            .and_then(|v| v.as_str())
                            .unwrap_or(input)
                            .to_string(),
                        duration: None,
                        requester_id: user_id,
                        is_yt: item.get("is_yt").and_then(|v| v.as_bool()).unwrap_or(false),
                    };
                    if enqueue_and_kick(ctx, guild_id.get(), track).await.is_ok() {
                        added += 1;
                    }
                }
                let _ = ctx
                    .say(format!(
                        "🎶 プレイリスト「{name}」から {added} 曲をキューへ入れました。"
                    ))
                    .await;
            }
            "playlist:delete" => {
                let _ = interaction
                    .create_response(
                        ctx.serenity_context(),
                        serenity::CreateInteractionResponse::Acknowledge,
                    )
                    .await;
                let serenity::ComponentInteractionDataKind::StringSelect { values } =
                    &interaction.data.kind
                else {
                    continue;
                };
                let Some(name) = values.first() else { continue };
                let mut store = load_playlists();
                if let Some(obj) = store
                    .as_object_mut()
                    .and_then(|root| root.get_mut(&user_id.to_string()))
                    .and_then(|u| u.as_object_mut())
                {
                    obj.remove(name);
                }
                save_playlists(&store);
                let _ = ctx
                    .say(format!("🗑️ プレイリスト「{name}」を削除しました。"))
                    .await;
            }
            _ => {}
        }
    }
    Ok(())
}

/// ハブ（/vc パネル）から音楽パネルを開くための入口。
pub async fn open_panel(ctx: Context<'_>, guild_id: GuildId) -> Result<(), Error> {
    panel_impl(ctx, guild_id).await
}

/// ハブからキュー表示を開くための入口。
pub async fn open_queue(ctx: Context<'_>, guild_id: GuildId) -> Result<(), Error> {
    queue_impl(ctx, guild_id).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn py_float_matches_python_str() {
        assert_eq!(py_float(1.0), "1.0");
        assert_eq!(py_float(0.3), "0.3");
        assert_eq!(py_float(64.0), "64.0");
        assert_eq!(py_float(1.5), "1.5");
        assert_eq!(py_float(0.0), "0.0");
    }

    #[test]
    fn filter_chain_follows_python_rules() {
        // 既定（速度1・flat）でも原本 build_atempo_filters は atempo を
        // 必ず先頭に付ける（atempo=1.000000）＋音量。ffmpeg 経路の要否は別判定。
        let guild = MusicGuild::default();
        assert_eq!(
            build_filter_chain(&guild),
            vec!["atempo=1.000000".to_string(), "volume=1.000".to_string()]
        );
        assert!(!needs_ffmpeg(&guild, 0.0));
        // 速度を変えると atempo が付き、ffmpeg 経路になる。
        let guild = MusicGuild {
            speed: 2.0,
            ..Default::default()
        };
        let chain = build_filter_chain(&guild);
        assert!(chain.iter().any(|f| f.starts_with("atempo")), "{chain:?}");
        assert!(needs_ffmpeg(&guild, 0.0));
        // リアルタイムプリセット EQ が付く。
        let guild = MusicGuild {
            eq: "bass".to_string(),
            ..Default::default()
        };
        let chain = build_filter_chain(&guild);
        assert!(chain.iter().any(|f| f.contains("bass=g=10")), "{chain:?}");
        // spatial では音量も EQ も付けない（速度のみ）。
        let guild = MusicGuild {
            eq: "spatial".to_string(),
            speed: 1.5,
            ..Default::default()
        };
        let chain = build_filter_chain(&guild);
        assert!(chain.iter().all(|f| f.starts_with("atempo")), "{chain:?}");
        // 危険なカスタムフィルタは通らない。
        let guild = MusicGuild {
            eq: "custom".to_string(),
            custom_eq_filter: Some("volume=1,unknownfilter=2".to_string()),
            ..Default::default()
        };
        assert!(!needs_ffmpeg(&guild, 0.0));
    }

    #[test]
    fn spatial_requires_ffmpeg_path() {
        // 立体音響は速度・オフセットが既定でも PCM アダプタ経路になる。
        let guild = MusicGuild {
            eq: "spatial".to_string(),
            ..Default::default()
        };
        assert!(needs_ffmpeg(&guild, 0.0));
    }

    /// テスト用の子プロセス（cat でファイル内容を stdout へ流す）。
    /// 戻り値のパスは読み終わった後に呼び出し側で消すこと（spawn 直後に
    /// 消すと cat の open と競合する）。
    fn cat_source(bytes: &[u8], tag: &str) -> (FfmpegPipeSource, std::path::PathBuf) {
        let path = std::env::temp_dir().join(format!(
            "agobot-spatial-test-{}-{tag}.raw",
            std::process::id()
        ));
        std::fs::write(&path, bytes).unwrap();
        let mut child = std::process::Command::new("/bin/cat")
            .arg(&path)
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let stdout = child.stdout.take().unwrap();
        (FfmpegPipeSource { child, stdout }, path)
    }

    fn read_all(source: &mut SpatialPipeSource) -> Vec<f32> {
        use std::io::Read as _;
        let mut bytes = Vec::new();
        let mut buf = [0u8; 4096];
        loop {
            let n = source.read(&mut buf).unwrap();
            if n == 0 {
                break;
            }
            bytes.extend_from_slice(&buf[..n]);
        }
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_le_bytes(*c))
            .collect()
    }

    #[test]
    fn spatial_pipe_matches_engine_direct() {
        // アダプタ（フレーム切り・量子化・パラメータ受け渡し）を通した
        // 出力が、エンジンを直接駆動した結果と一致すること。
        let n_frames = 3;
        let total = n_frames * 960;
        let mut raw = Vec::new();
        let mut interleaved = vec![0.0f32; total * 2];
        for n in 0..total {
            let t = n as f64;
            let left = 0.45 * (2.0 * std::f64::consts::PI * 440.0 * t / 48000.0).sin()
                + 0.20 * (2.0 * std::f64::consts::PI * 997.0 * t / 48000.0 + 0.7).sin();
            let right = 0.38 * (2.0 * std::f64::consts::PI * 330.0 * t / 48000.0 + 0.3).sin()
                + 0.18 * (2.0 * std::f64::consts::PI * 1500.0 * t / 48000.0).sin();
            for (i, v) in [left, right].iter().enumerate() {
                let q = (v * 32767.0).round() as i16;
                raw.extend_from_slice(&q.to_le_bytes());
                interleaved[2 * n + i] = f32::from(q) / 32768.0;
            }
        }
        let guild = Arc::new(std::sync::Mutex::new(MusicGuild {
            eq: "spatial".to_string(),
            ..Default::default()
        }));
        let (inner, tmp_path) = cat_source(&raw, "engine");
        let mut source = SpatialPipeSource {
            inner,
            engine: crate::logic::vc::spatial::SpatialEngine::new(
                Arc::new(crate::logic::vc::spatial::HrtfTables::synthetic()),
                None,
            ),
            guild: guild.clone(),
            raw: Vec::new(),
            out: Vec::new(),
            out_pos: 0,
            inner_eof: false,
            failed: false,
        };
        let got = read_all(&mut source);
        drop(source);
        let _ = std::fs::remove_file(&tmp_path);
        let mut engine = crate::logic::vc::spatial::SpatialEngine::new(
            Arc::new(crate::logic::vc::spatial::HrtfTables::synthetic()),
            None,
        );
        let params = crate::logic::vc::spatial::SpatialParams::default();
        let mut want = Vec::new();
        for f in 0..n_frames {
            let frame = &interleaved[f * 1920..(f + 1) * 1920];
            for v in engine.process_frame(&params, frame) {
                want.push(f32::from((v * 32767.0) as i16) / 32768.0);
            }
        }
        assert_eq!(got.len(), want.len());
        for (i, (g, w)) in got.iter().zip(want.iter()).enumerate() {
            assert!((g - w).abs() < 1e-7, "sample {i}: {g} vs {w}");
        }
    }

    #[test]
    fn spatial_pipe_passthrough_when_eq_left_spatial() {
        // 再生中に eq が spatial から外れたら音量だけの素通しになる
        // （Python 版フォールバック相当）。
        let mut raw = Vec::new();
        for i in 0..1920i32 {
            raw.extend_from_slice(&((i % 2000 - 1000) as i16).to_le_bytes());
        }
        let guild = Arc::new(std::sync::Mutex::new(MusicGuild {
            eq: "flat".to_string(),
            volume: 0.5,
            ..Default::default()
        }));
        let (inner, tmp_path) = cat_source(&raw, "passthrough");
        let mut source = SpatialPipeSource {
            inner,
            engine: crate::logic::vc::spatial::SpatialEngine::new(
                Arc::new(crate::logic::vc::spatial::HrtfTables::synthetic()),
                None,
            ),
            guild,
            raw: Vec::new(),
            out: Vec::new(),
            out_pos: 0,
            inner_eof: false,
            failed: false,
        };
        let got = read_all(&mut source);
        drop(source);
        let _ = std::fs::remove_file(&tmp_path);
        assert_eq!(got.len(), 1920);
        for (i, g) in got.iter().enumerate() {
            let src = (i as i32 % 2000 - 1000) as f32;
            let want = ((src * 0.5).clamp(-32768.0, 32767.0) as i16) as f32 / 32768.0;
            assert!((g - want).abs() < 1e-7, "sample {i}: {g} vs {want}");
        }
    }

    #[test]
    fn spotify_embed_html_parsing() {
        // open.spotify.com/embed の __NEXT_DATA__ フィクスチャ。
        let fixture = serde_json::json!({
            "props": {"pageProps": {"state": {"data": {"entity": {
                "name": "テストプレイリスト",
                "trackList": [
                    {"title": "曲A", "subtitle": "歌手A, 歌手B"},
                    {"title": "曲B", "subtitle": ""},
                    {"title": "", "subtitle": "誰か"},
                    {"title": "曲C", "artists": [{"name": "歌手C"}, {"name": ""}]}
                ]
            }}}}}
        });
        let html = format!(
            "<html><body><script id=\"__NEXT_DATA__\" type=\"application/json\">{fixture}</script></body></html>"
        );
        let (name, tracks) = parse_spotify_embed_html(&html).expect("parse");
        assert_eq!(name, "テストプレイリスト");
        // 曲名の無い項目は読み飛ばす（原本 get_spotify_playlist_entries）。
        assert_eq!(tracks.len(), 3);
        assert_eq!(
            tracks[0],
            (
                "ytsearch1:曲A 歌手A, 歌手B".to_string(),
                "曲A — 歌手A, 歌手B".to_string()
            )
        );
        assert_eq!(tracks[1], ("ytsearch1:曲B".to_string(), "曲B".to_string()));
        assert_eq!(
            tracks[2],
            ("ytsearch1:曲C 歌手C".to_string(), "曲C — 歌手C".to_string())
        );
        // __NEXT_DATA__ が無ければ読み込みエラー文言。
        let error = parse_spotify_embed_html("<html></html>").unwrap_err();
        assert!(error.contains("読み込めませんでした"));
    }

    #[test]
    fn spotify_embed_html_caps_at_max_items() {
        let items: Vec<serde_json::Value> = (0..(MAX_PLAYLIST_ITEMS + 5))
            .map(|i| serde_json::json!({"title": format!("曲{i}"), "subtitle": "歌手"}))
            .collect();
        let fixture = serde_json::json!({
            "props": {"pageProps": {"state": {"data": {"entity": {
                "name": "大量", "trackList": items
            }}}}}
        });
        let html =
            format!("<script id=\"__NEXT_DATA__\" type=\"application/json\">{fixture}</script>");
        let (_, tracks) = parse_spotify_embed_html(&html).expect("parse");
        assert_eq!(tracks.len(), MAX_PLAYLIST_ITEMS);
    }

    #[test]
    fn loop_mode_cycles() {
        assert_eq!(LoopMode::Off.next(), LoopMode::Track);
        assert_eq!(LoopMode::Track.next(), LoopMode::Queue);
        assert_eq!(LoopMode::Queue.next(), LoopMode::Off);
    }

    #[test]
    fn direct_media_url_detection() {
        assert!(is_direct_media_url("https://example.com/a.mp3"));
        assert!(is_direct_media_url(
            "https://cdn.discordapp.com/attachments/1/2/a.ogg?ex=1"
        ));
        assert!(!is_direct_media_url("https://www.youtube.com/watch?v=abc"));
    }

    #[test]
    fn decide_next_respects_loop_modes() {
        let t1 = MusicTrack {
            input: "a".into(),
            title: "A".into(),
            duration: None,
            requester_id: 1,
            is_yt: true,
        };
        let t2 = MusicTrack {
            input: "b".into(),
            title: "B".into(),
            duration: None,
            requester_id: 1,
            is_yt: true,
        };
        let mut guild = MusicGuild::default();
        guild.queue.push_back(t2.clone());
        // off: キュー先頭
        let next = decide_next(&mut guild, Some(t1.clone())).unwrap();
        assert_eq!(next.title, "B");
        // track: 終了曲そのもの
        guild.loop_mode = LoopMode::Track;
        let next = decide_next(&mut guild, Some(t1.clone())).unwrap();
        assert_eq!(next.title, "A");
        // queue: 終了曲を末尾へ戻して先頭を取る
        guild.loop_mode = LoopMode::Queue;
        guild.queue.push_back(t2);
        let next = decide_next(&mut guild, Some(t1.clone())).unwrap();
        assert_eq!(next.title, "B");
        assert_eq!(guild.queue.len(), 1);
        assert_eq!(guild.queue[0].title, "A");
    }
}
