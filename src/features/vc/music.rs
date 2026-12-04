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
//! TODO（未配線・既知の差分）:
//! - seek / speed / eq / spatial / playlist（保存・ライブラリ）/ files
//!   （音声ファイル ID）は未配線で、案内文を返す。Python 版は ffmpeg
//!   フィルタや DB 連携で実現しており、Songbird には相当の実行部が無い。
//! - Spotify プレイリストの展開は未配線（API 連携待ち）。YouTube /
//!   SoundCloud のプレイリストは yt-dlp の flat 抽出で展開する。
//! - 自動再生（autoplay）・再生履歴・再起動復旧（restore）は未配線。
//! - パネルは Components V2 ではなく Embed＋ボタンで送る（既定方針）。

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::{ChannelId, CreateActionRow, CreateButton, CreateEmbed, CreateMessage, GuildId};
use songbird::events::TrackEvent;
use songbird::input::{HttpRequest, Input, YoutubeDl};
use songbird::tracks::TrackHandle;
use tokio::sync::mpsc;

use crate::features::{Context, Data, Error};
use crate::logic::vc::music::{format_search_duration, MAX_PLAYLIST_ITEMS, MAX_QUEUE_SIZE};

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
}

impl MusicGuild {
    fn volume_or_default(&self) -> f32 {
        if self.volume > 0.0 {
            self.volume as f32
        } else {
            1.0
        }
    }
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

/// 1曲の再生を開始する（世代採番・ハンドル保持・「再生中」投稿まで）。
async fn start_track(
    ctx: &serenity::Context,
    state: &Arc<super::VcState>,
    guild_id: u64,
    track: MusicTrack,
) {
    let guild_state = state.music_guild(guild_id);
    let (seq, volume, text_channel_id) = {
        let mut guild = guild_state.lock().unwrap();
        guild.current_seq += 1;
        guild.current = Some(track.clone());
        guild.paused = false;
        (
            guild.current_seq,
            guild.volume_or_default(),
            guild.text_channel_id,
        )
    };
    let Some(manager) = super::songbird(ctx).await else {
        return;
    };
    let Some(call) = manager.get(GuildId::new(guild_id)) else {
        return;
    };
    let input: Input = if is_direct_media_url(&track.input) {
        HttpRequest::new(state.songbird_client.clone(), track.input.clone()).into()
    } else {
        YoutubeDl::new(state.songbird_client.clone(), track.input.clone()).into()
    };
    let handle = {
        let mut handler = call.lock().await;
        handler.play_input(input)
    };
    let _ = handle.set_volume(volume);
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
        MusicAction::Seek
        | MusicAction::Speed
        | MusicAction::Eq
        | MusicAction::Spatial
        | MusicAction::Playlist
        | MusicAction::Files => {
            ctx.send(
                poise::CreateReply::default()
                    .content("その操作は Rust 版ではまだ利用できません。")
                    .ephemeral(true),
            )
            .await?;
            Ok(())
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
        if is_direct_media_url(&query) {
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
