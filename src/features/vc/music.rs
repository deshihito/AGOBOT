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
//! - speed / eq は ffmpeg フィルタ経路（RawAdapter への PCM 供給）で
//!   実装した。立体音響（spatial）の DSP 本体（spatial.py の
//!   PythonSpatialAudioSource）は未移植で、状態・パネル・引数検証と
//!   eq='spatial' の保持のみ実装し、再生音声への立体音響処理は
//!   かからない。spatial 選択時の速度変更は atempo のみ適用される。
//! - Spotify プレイリストの展開は未配線（API 連携待ち）。YouTube /
//!   SoundCloud のプレイリストは yt-dlp の flat 抽出で展開する。
//! - 再生履歴はメモリ上のみ（Python 版はファイルへ永続化する。
//!   ロジック側 MusicHistoryStore に直列化が無いため）。
//! - 再起動復旧（restore）は未配線。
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
    format_search_duration, select_autoplay_candidate, serialize_personal_playlist, source_kind,
    track_key, AutoplayRng, CurrentTrack, QueueItem, MAX_CONSECUTIVE_AUTO, MAX_PLAYLIST_ITEMS,
    MAX_QUEUE_SIZE,
};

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

/// 再生時の ffmpeg フィルタ列（元: playback.check_queue の audio_filters）。
/// 立体音響（spatial）のときは速度フィルタのみ（DSP 本体は未移植）。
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
}

/// ユーザーが Bot と同じ VC にいることを要求する（元: is_same_voice_channel）。
/// だめなときは理由を返信して Err を返す。
async fn ensure_same_channel(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let Some(bot_channel) = super::bot_voice_channel(ctx.serenity_context(), guild_id).await else {
        ctx.send(
            poise::CreateReply::default()
                .content("ボットはボイスチャンネルに参加していません。")
                .ephemeral(true),
        )
        .await?;
        return Err("not connected".into());
    };
    let user_channel = super::user_voice_channel(ctx.serenity_context(), guild_id, ctx.author().id);
    if user_channel != Some(bot_channel) {
        ctx.send(
            poise::CreateReply::default()
                .content("Bot と同じボイスチャンネルに参加してください。")
                .ephemeral(true),
        )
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

// ---------------------------------------------------------------- 再生制御

/// プレイヤータスクを起動する（未起動なら）。終了通知を受けて次曲へ進める。
fn ensure_player_task(ctx: &serenity::Context, data: &Data, guild_id: u64) {
    let guild_state = data.vc.music_guild(guild_id);
    let mut guild = guild_state.lock().unwrap();
    if guild.advance_tx.is_some() {
        return;
    }
    let (tx, mut rx) = mpsc::unbounded_channel::<u64>();
    guild.advance_tx = Some(tx);
    drop(guild);
    let sctx = ctx.clone();
    let vc_state = data.vc.clone();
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

/// 通常経路の再生入力（直接メディアは HTTP、それ以外は YoutubeDl）。
fn fallback_input(state: &Arc<super::VcState>, track: &MusicTrack) -> Input {
    if is_direct_media_url(&track.input) {
        HttpRequest::new(state.songbird_client.clone(), track.input.clone()).into()
    } else {
        YoutubeDl::new(state.songbird_client.clone(), track.input.clone()).into()
    }
}

/// ffmpeg 経路が要るか（速度・EQ フィルタ・位置引き継ぎのいずれか）。
/// 音量だけの違いは通常経路の set_volume で賄う。
fn needs_ffmpeg(guild: &MusicGuild, offset: f64) -> bool {
    if offset > 0.5 || guild.speed_or_default() != 1.0 {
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
async fn ffmpeg_input(track: &MusicTrack, filters: &[String], offset: f64) -> Option<Input> {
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
    cmd.args(["-f", "f32le", "pipe:1"]);
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::null());
    cmd.stdin(std::process::Stdio::null());
    let mut child = cmd.spawn().ok()?;
    let stdout = child.stdout.take()?;
    let source = FfmpegPipeSource { child, stdout };
    let input: Input = songbird::input::RawAdapter::new(source, 48_000, 2).into();
    Some(input)
}

/// 1曲の再生を開始する（世代採番・ハンドル保持・「再生中」投稿まで）。
async fn start_track(
    ctx: &serenity::Context,
    state: &Arc<super::VcState>,
    guild_id: u64,
    track: MusicTrack,
) {
    start_track_with(ctx, state, guild_id, track, 0.0, false).await;
}

/// 再生位置オフセットつきの開始（設定変更時の再開用）。
async fn start_track_with(
    ctx: &serenity::Context,
    state: &Arc<super::VcState>,
    guild_id: u64,
    track: MusicTrack,
    offset: f64,
    paused: bool,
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
    let mut via_ffmpeg = false;
    let input: Input = if use_ffmpeg {
        match ffmpeg_input(&track, &filters, offset).await {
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
    if text_channel_id != 0 {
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
        decide_next(&mut guild, finished)
    };
    if let Some(track) = next {
        start_track(ctx, state, guild_id, track).await;
        return;
    }
    autoplay_next(ctx, state, guild_id).await;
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

/// 曲をキューへ入れる。止まっていれば先頭を開始する。
/// 戻り値: (キューの位置。1始まり、開始した場合は 0)
async fn enqueue_and_kick(
    ctx: Context<'_>,
    guild_id: u64,
    track: MusicTrack,
) -> Result<usize, Error> {
    ensure_player_task(ctx.serenity_context(), ctx.data(), guild_id);
    let guild_state = ctx.data().vc.music_guild(guild_id);
    let kick = {
        let mut guild = guild_state.lock().unwrap();
        guild.text_channel_id = ctx.channel_id().get();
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
            start_track(ctx.serenity_context(), &ctx.data().vc, guild_id, track).await;
        }
        Ok(0)
    } else {
        let guild = guild_state.lock().unwrap();
        Ok(guild.queue.len())
    }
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
        MusicAction::Pause => pause_impl(ctx, guild_id).await,
        MusicAction::Skip => skip_impl(ctx, guild_id).await,
        MusicAction::Stop => stop_impl(ctx, guild_id).await,
        MusicAction::Queue => queue_impl(ctx, guild_id).await,
        MusicAction::Loop => loop_impl(ctx, guild_id, query).await,
        MusicAction::Shuffle => shuffle_impl(ctx, guild_id).await,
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
        ctx.say("Spotify プレイリストの展開は Rust 版ではまだ利用できません。")
            .await?;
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

async fn pause_impl(ctx: Context<'_>, guild_id: GuildId) -> Result<(), Error> {
    ensure_same_channel(ctx).await?;
    let guild_state = ctx.data().vc.music_guild(guild_id.get());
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
            ctx.send(
                poise::CreateReply::default()
                    .content("再生中の曲がありません。")
                    .ephemeral(true),
            )
            .await?;
        }
        Some(message) => {
            ctx.say(message).await?;
        }
    }
    Ok(())
}

async fn skip_impl(ctx: Context<'_>, guild_id: GuildId) -> Result<(), Error> {
    ensure_same_channel(ctx).await?;
    let guild_state = ctx.data().vc.music_guild(guild_id.get());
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
        ctx.send(
            poise::CreateReply::default()
                .content("再生中の曲がありません。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    if let Some(track) = next {
        start_track(
            ctx.serenity_context(),
            &ctx.data().vc,
            guild_id.get(),
            track,
        )
        .await;
    }
    ctx.say("⏭️ スキップしました。").await?;
    Ok(())
}

async fn stop_impl(ctx: Context<'_>, guild_id: GuildId) -> Result<(), Error> {
    ensure_same_channel(ctx).await?;
    let guild_state = ctx.data().vc.music_guild(guild_id.get());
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
    ctx.say("完全に停止し、キューをクリアしました。").await?;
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

async fn loop_impl(ctx: Context<'_>, guild_id: GuildId, mode: Option<String>) -> Result<(), Error> {
    let guild_state = ctx.data().vc.music_guild(guild_id.get());
    let new_mode = {
        let mut guild = guild_state.lock().unwrap();
        match mode.as_deref() {
            Some("off") => guild.loop_mode = LoopMode::Off,
            Some("track") => guild.loop_mode = LoopMode::Track,
            Some("queue") => guild.loop_mode = LoopMode::Queue,
            Some(_) => {
                drop(guild);
                ctx.send(
                    poise::CreateReply::default()
                        .content("ループは off / track / queue のいずれかで指定してください。")
                        .ephemeral(true),
                )
                .await?;
                return Ok(());
            }
            None => guild.loop_mode = guild.loop_mode.next(),
        }
        guild.loop_mode
    };
    ctx.say(format!("🔁 ループモード: **{}**", new_mode.label()))
        .await?;
    Ok(())
}

async fn shuffle_impl(ctx: Context<'_>, guild_id: GuildId) -> Result<(), Error> {
    let guild_state = ctx.data().vc.music_guild(guild_id.get());
    let on = {
        let mut guild = guild_state.lock().unwrap();
        guild.shuffle = !guild.shuffle;
        guild.shuffle
    };
    ctx.say(format!(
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
/// エンジン行は HRTF / スピーカー実測データが未移植のため「簡易」。
fn spatial_embed(guild: &MusicGuild) -> CreateEmbed {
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
            "現在のモード: **{}**\n音像の距離: **{}x**\n部屋のリバーブ: **{}**\n部屋の広さ: **{}**\nスピーカー特性: **{}**\n5帯域立体回転: **{}**\nエンジン: HRTF: **簡易** / リバーブ: **FDN** / スピーカー: **簡易**",
            guild.eq_mode(),
            py_float(guild.spatial_distance_or_default()),
            py_float(guild.spatial_room_size_or_default()),
            room_text,
            speaker_name,
            if guild.is_rotating() { "ON" } else { "OFF" },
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

/// 操作パネル（元: panel.py / ui.py の VoiceControlView）。
async fn panel_impl(ctx: Context<'_>, guild_id: GuildId) -> Result<(), Error> {
    use poise::futures_util::StreamExt;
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
        let mut close = false;
        match action.as_str() {
            "music:pause" => {
                let _ = pause_impl(ctx, guild_id).await;
            }
            "music:skip" => {
                let _ = skip_impl(ctx, guild_id).await;
            }
            "music:stop" => {
                let _ = stop_impl(ctx, guild_id).await;
                close = true;
            }
            "music:loop" => {
                let _ = loop_impl(ctx, guild_id, None).await;
            }
            "music:shuffle" => {
                let _ = shuffle_impl(ctx, guild_id).await;
            }
            _ => {}
        }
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
