//! 読み上げ（TTS）の Discord 配線。
//! 元: core/vc/tts.py（TTSCog）
//!
//! 呼び出し形態は Python 版どおり /voice の tts サブコマンド
//! （start / stop / say / settings）。開始したテキストチャンネルの発言を、
//! 同じ VC にいる人のものだけ自動で読み上げる（on_message 相当は
//! `handle_message` を main.rs のイベントハンドラから呼ぶ）。
//!
//! 合成の接続先は Python 版と同じ:
//! - VOICEVOX 系: tts.quest の v3 API（https://api.tts.quest/v3/voicevox）
//! - Sarashina: POST /audio/speech（logic::general::ai::sarashina の接続情報）
//!
//! 再生は Python 版と同じく ffmpeg で 48kHz ステレオ WAV へ変換し、
//! ピッチ/話速フィルタ（logic::vc::tts::build_tts_filters）を適用してから
//! Songbird で流す（音楽とは別トラックで重ねる。Python 版の
//! voice_media ミックス相当）。
//!
//! 既知の差分:
//! - tts.quest の API キーは Python 版ではソース内に直書きされているが、
//!   Rust 版は環境変数 TTS_QUEST_API_KEY から読む（無ければキー無しで呼ぶ）。
//! - say / settings は Python 版ではモーダルだが、Rust 版はサブコマンドの
//!   引数で受ける。
//! - 話者名の解決（名前の一部→ID）は tts.quest の話者一覧 API を引く。
//!   一覧が取れない場合は ID 直接指定のみ使える。

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::{GuildId, Message};
use songbird::events::TrackEvent;
use songbird::input::Input;

use crate::features::{Context, Error};
use crate::logic::general::ai::sarashina;
use crate::logic::vc::tts::{
    build_tts_filters, clean_message_text, is_ignored_message, settings_from_config,
    split_tts_text, validate_engine, validate_pitch, validate_speaker, validate_speed, ConfigValue,
    TtsEngine, TtsSettings, MAX_QUEUE_LENGTH,
};
use crate::shared::http::{HttpRequest, HttpTransport, ReqwestTransport};

const TTS_API_BASE: &str = "https://api.tts.quest/v3/voicevox";

/// 読み上げの配線状態（元: TTSCog の settings / read_channels / queues / workers）。
pub struct TtsState {
    pub settings: Mutex<HashMap<u64, TtsSettings>>,
    pub settings_path: PathBuf,
    /// 読み上げ対象のテキストチャンネル（ギルドごと）。
    pub read_channels: Mutex<HashMap<u64, u64>>,
    /// ギルドごとの読み上げキュー（テキスト, 投入時点の設定）。
    pub queues: Mutex<HashMap<u64, VecDeque<(String, TtsSettings)>>>,
    /// ワーカーが動いているギルド。
    pub worker_running: Mutex<HashSet<u64>>,
}

impl TtsState {
    /// 設定ファイルから読み込んで構築する（元: TTSCog.__init__ → _load_settings）。
    pub fn load() -> Self {
        let path = std::env::var("TTS_SETTINGS_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("data/tts_settings.json"));
        let mut settings = HashMap::new();
        if let Ok(raw) = std::fs::read_to_string(&path) {
            if let Ok(serde_json::Value::Object(map)) =
                serde_json::from_str::<serde_json::Value>(&raw)
            {
                for (user_id, value) in &map {
                    let Ok(user_id) = user_id.parse::<u64>() else {
                        continue;
                    };
                    let get = |key: &str| value.get(key).map(config_value);
                    let parsed = settings_from_config(
                        get("speaker").as_ref(),
                        get("pitch").as_ref(),
                        get("speed").as_ref(),
                        value.get("engine").and_then(|v| v.as_str()),
                        value.get("sarashina_voice").and_then(|v| v.as_str()),
                    );
                    if let Some(parsed) = parsed {
                        settings.insert(user_id, parsed);
                    }
                }
            }
        }
        Self {
            settings: Mutex::new(settings),
            settings_path: path,
            read_channels: Mutex::new(HashMap::new()),
            queues: Mutex::new(HashMap::new()),
            worker_running: Mutex::new(HashSet::new()),
        }
    }

    /// ユーザーの設定（無ければ既定値。元: get_settings）。
    pub fn get_settings(&self, user_id: u64) -> TtsSettings {
        self.settings
            .lock()
            .unwrap()
            .get(&user_id)
            .cloned()
            .unwrap_or_default()
    }

    /// 設定を検証して保存する（元: _apply_config）。
    #[allow(clippy::too_many_arguments)]
    pub fn apply_settings(
        &self,
        user_id: u64,
        speaker: Option<i64>,
        pitch: Option<f64>,
        speed: Option<f64>,
        engine: Option<&str>,
        sarashina_voice: Option<String>,
        speakers: Option<&[bool]>,
    ) -> Result<TtsSettings, String> {
        let mut cfg = self.get_settings(user_id);
        if let Some(speaker) = speaker {
            validate_speaker(speaker, speakers)?;
            cfg.speaker_id = speaker;
        }
        if let Some(pitch) = pitch {
            cfg.pitch = validate_pitch(pitch)?;
        }
        if let Some(speed) = speed {
            cfg.speed = validate_speed(speed)?;
        }
        if let Some(engine) = engine {
            cfg.engine = validate_engine(engine)?;
        }
        if let Some(voice) = sarashina_voice {
            cfg.sarashina_voice = crate::logic::vc::tts::resolve_sarashina_voice(&voice)?;
        }
        self.settings.lock().unwrap().insert(user_id, cfg.clone());
        self.save();
        Ok(cfg)
    }

    /// 設定ファイルへ書き出す（元: _save_settings。tmp へ書いて差し替える）。
    pub fn save(&self) {
        let settings = self.settings.lock().unwrap();
        let mut map = serde_json::Map::new();
        for (user_id, cfg) in settings.iter() {
            map.insert(
                user_id.to_string(),
                serde_json::json!({
                    "speaker": cfg.speaker_id,
                    "pitch": cfg.pitch,
                    "speed": cfg.speed,
                    "engine": cfg.engine.as_str(),
                    "sarashina_voice": cfg.sarashina_voice,
                }),
            );
        }
        if let Some(parent) = self.settings_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let tmp = self.settings_path.with_extension("tmp");
        if std::fs::write(&tmp, serde_json::Value::Object(map).to_string()).is_ok() {
            let _ = std::fs::rename(&tmp, &self.settings_path);
        }
    }
}

fn config_value(value: &serde_json::Value) -> ConfigValue {
    match value {
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                ConfigValue::Int(i)
            } else {
                ConfigValue::Float(n.as_f64().unwrap_or(0.0))
            }
        }
        serde_json::Value::String(s) => ConfigValue::Str(s.clone()),
        serde_json::Value::Bool(b) => ConfigValue::Bool(*b),
        _ => ConfigValue::Str(String::new()),
    }
}

/// 設定の表示行（元: _start_impl の voice_line）。
pub fn settings_line(cfg: &TtsSettings) -> String {
    match cfg.engine {
        TtsEngine::Sarashina => format!(
            "エンジン: **Sarashina** / 声: **{}** / ピッチ {:+} / 話速 {}倍",
            cfg.sarashina_voice, cfg.pitch, cfg.speed
        ),
        TtsEngine::Voicevox => format!(
            "話者ID: **{}** / ピッチ {:+} / 話速 {}倍",
            cfg.speaker_id, cfg.pitch, cfg.speed
        ),
    }
}

// ---------------------------------------------------------------- 合成

fn percent_encode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out += &format!("%{byte:02X}"),
        }
    }
    out
}

fn temp_path(prefix: &str, suffix: &str) -> PathBuf {
    let name = format!(
        "{prefix}{}_{}_{suffix}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    );
    std::env::temp_dir().join(name)
}

/// tts.quest（VOICEVOX）で1チャンクを合成し、mp3 一時ファイルのパスを返す
/// （元: TTSCog._synthesize）。
async fn synthesize_voicevox(text: &str, speaker: i64) -> Result<PathBuf, String> {
    let transport = ReqwestTransport;
    let mut url = format!(
        "{TTS_API_BASE}/synthesis?speaker={speaker}&text={}",
        percent_encode(text)
    );
    if let Ok(key) = std::env::var("TTS_QUEST_API_KEY") {
        if !key.is_empty() {
            url += &format!("&key={}", percent_encode(&key));
        }
    }
    let mut data: serde_json::Value = serde_json::Value::Null;
    for _ in 0..3 {
        let resp = transport
            .request(HttpRequest::get(&url).timeout(Duration::from_secs(30)))
            .await
            .map_err(|e| e.message)?;
        data = resp
            .json()
            .ok_or_else(|| "tts.quest の応答を解釈できませんでした。".to_string())?;
        if data.get("success").and_then(|v| v.as_bool()) == Some(true) {
            break;
        }
        if let Some(retry) = data.get("retryAfter").and_then(|v| v.as_f64()) {
            tokio::time::sleep(Duration::from_secs_f64(retry.min(10.0))).await;
            continue;
        }
        return Err(data
            .get("errorMessage")
            .and_then(|v| v.as_str())
            .unwrap_or("tts.quest でエラーが発生しました。")
            .to_string());
    }
    if data.get("success").and_then(|v| v.as_bool()) != Some(true) {
        return Err(
            "tts.quest がビジー状態です。少し待ってからもう一度お試しください。".to_string(),
        );
    }
    let status_url = data
        .get("audioStatusUrl")
        .and_then(|v| v.as_str())
        .ok_or("tts.quest の応答に audioStatusUrl がありません。")?;
    let mut ready = false;
    for _ in 0..60 {
        let resp = transport
            .request(HttpRequest::get(status_url).timeout(Duration::from_secs(30)))
            .await
            .map_err(|e| e.message)?;
        let status = resp
            .json()
            .ok_or_else(|| "tts.quest の状態応答を解釈できませんでした。".to_string())?;
        if status.get("isAudioError").and_then(|v| v.as_bool()) == Some(true) {
            return Err(format!(
                "合成に失敗しました: {}",
                status
                    .get("status")
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown")
            ));
        }
        if status.get("isAudioReady").and_then(|v| v.as_bool()) == Some(true) {
            ready = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    if !ready {
        return Err("合成がタイムアウトしました。".to_string());
    }
    let download_url = data
        .get("mp3DownloadUrl")
        .and_then(|v| v.as_str())
        .ok_or("tts.quest の応答に mp3DownloadUrl がありません。")?;
    let mut audio: Option<Vec<u8>> = None;
    for _ in 0..5 {
        let resp = transport
            .request(HttpRequest::get(download_url).timeout(Duration::from_secs(30)))
            .await
            .map_err(|e| e.message)?;
        if resp.status == 200 {
            audio = Some(resp.body);
            break;
        }
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
    let audio = audio.ok_or("音声ファイルを取得できませんでした。")?;
    let path = temp_path("tts_", ".mp3");
    std::fs::write(&path, &audio).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Sarashina TTS で1チャンクを合成し、wav 一時ファイルのパスを返す
/// （元: TTSCog._synthesize_sarashina）。
async fn synthesize_sarashina(text: &str, voice: &str) -> Result<PathBuf, String> {
    let env = |key: &str| std::env::var(key).ok();
    let keys = sarashina::api_keys(&env);
    let key = keys
        .first()
        .ok_or("Sarashina の API キーが設定されていません。")?;
    let payload = serde_json::json!({
        "model": sarashina::tts_model(&env),
        "input": text,
        "voice": voice,
        "response_format": "wav",
        "speed": 1.0,
    });
    let url = format!("{}/audio/speech", sarashina::base_url(&env));
    let transport = ReqwestTransport;
    let resp = transport
        .request(
            HttpRequest::post_json(&url, &payload)
                .with_header("Authorization", format!("Bearer {key}"))
                .timeout(Duration::from_secs(90)),
        )
        .await
        .map_err(|e| e.message)?;
    if resp.status >= 400 {
        return Err(format!(
            "Sarashina TTS が HTTP {} を返しました。",
            resp.status
        ));
    }
    let path = temp_path("tts_sarashina_", ".wav");
    std::fs::write(&path, &resp.body).map_err(|e| e.to_string())?;
    Ok(path)
}

/// テキスト全体を合成して一時ファイル群を返す（元: _synthesize_all）。
async fn synthesize_all(text: &str, cfg: &TtsSettings) -> Result<Vec<PathBuf>, String> {
    match cfg.engine {
        TtsEngine::Sarashina => {
            // Sarashina は分割を最小限にする（Python 版と同じ方針）。
            let mut paths = Vec::new();
            for chunk in split_for_sarashina(text) {
                match synthesize_sarashina(&chunk, &cfg.sarashina_voice).await {
                    Ok(path) => paths.push(path),
                    Err(e) => {
                        for path in &paths {
                            let _ = std::fs::remove_file(path);
                        }
                        return Err(e);
                    }
                }
            }
            Ok(paths)
        }
        TtsEngine::Voicevox => {
            let mut paths = Vec::new();
            for chunk in split_tts_text(text) {
                match synthesize_voicevox(&chunk, cfg.speaker_id).await {
                    Ok(path) => paths.push(path),
                    Err(e) => {
                        for path in &paths {
                            let _ = std::fs::remove_file(path);
                        }
                        return Err(e);
                    }
                }
            }
            Ok(paths)
        }
    }
}

/// Sarashina 用の分割（上限は SARASHINA の TTS_MAX_CHARS。logic の分割を流用し
/// 長いチャンクは上限で切る）。
fn split_for_sarashina(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for chunk in split_tts_text(text) {
        let mut rest = chunk.as_str();
        while rest.chars().count() > sarashina::TTS_MAX_CHARS {
            let cut: String = rest.chars().take(sarashina::TTS_MAX_CHARS).collect();
            let byte_len = cut.len();
            out.push(cut);
            rest = &rest[byte_len..];
        }
        if !rest.is_empty() {
            out.push(rest.to_string());
        }
    }
    out
}

// ---------------------------------------------------------------- 再生

/// ffmpeg で 48kHz ステレオ WAV へ変換する（元: _play_file の FFmpegPCMAudio）。
async fn convert_with_ffmpeg(input: &PathBuf, cfg: &TtsSettings) -> Result<PathBuf, String> {
    let out = temp_path("tts_play_", ".wav");
    let filters = build_tts_filters(cfg.pitch, cfg.speed);
    let mut cmd = tokio::process::Command::new("ffmpeg");
    cmd.args(["-y", "-v", "error", "-i"])
        .arg(input)
        .args(["-vn", "-ar", "48000", "-ac", "2"]);
    if !filters.is_empty() {
        cmd.args(["-af", &filters]);
    }
    cmd.arg(&out);
    let status = cmd
        .status()
        .await
        .map_err(|e| format!("ffmpeg を起動できませんでした: {e}"))?;
    if !status.success() {
        return Err("ffmpeg での変換に失敗しました。".to_string());
    }
    Ok(out)
}

/// トラック終了を oneshot で知らせるハンドラ。
struct EndSignal(std::sync::Mutex<Option<tokio::sync::oneshot::Sender<()>>>);

#[async_trait::async_trait]
impl songbird::events::EventHandler for EndSignal {
    async fn act(
        &self,
        _ctx: &songbird::events::EventContext<'_>,
    ) -> Option<songbird::events::Event> {
        if let Some(tx) = self.0.lock().unwrap().take() {
            let _ = tx.send(());
        }
        None
    }
}

/// 1ファイルを再生して終わるまで待つ（元: _play_file、120秒で打ち切り）。
async fn play_file(
    ctx: &serenity::Context,
    guild_id: u64,
    path: &PathBuf,
    cfg: &TtsSettings,
) -> Result<(), String> {
    let converted = convert_with_ffmpeg(path, cfg).await?;
    let result = play_wav(ctx, guild_id, converted.clone()).await;
    let _ = std::fs::remove_file(&converted);
    result
}

async fn play_wav(ctx: &serenity::Context, guild_id: u64, path: PathBuf) -> Result<(), String> {
    let manager = super::songbird(ctx)
        .await
        .ok_or("音声基盤が初期化されていません。")?;
    let call = manager
        .get(GuildId::new(guild_id))
        .ok_or("ボイスチャンネルに参加していません。")?;
    let input: Input = songbird::input::File::new(path).into();
    let (tx, rx) = tokio::sync::oneshot::channel::<()>();
    let handle = {
        let mut handler = call.lock().await;
        handler.play_input(input)
    };
    let _ = handle.add_event(
        songbird::events::Event::Track(TrackEvent::End),
        EndSignal(std::sync::Mutex::new(Some(tx))),
    );
    match tokio::time::timeout(Duration::from_secs(120), rx).await {
        Ok(_) => Ok(()),
        Err(_) => {
            let _ = handle.stop();
            Err("読み上げの再生がタイムアウトしました。".to_string())
        }
    }
}

// ---------------------------------------------------------------- キュー/ワーカー

/// 読み上げキューへ積む（元: TTSCog.enqueue）。満杯なら false。
pub fn enqueue(
    ctx: &serenity::Context,
    data: &crate::features::Data,
    guild_id: u64,
    text: String,
    user_id: u64,
) -> bool {
    let state = &data.vc.tts;
    let cfg = state.get_settings(user_id);
    {
        let mut queues = state.queues.lock().unwrap();
        let queue = queues.entry(guild_id).or_default();
        if queue.len() >= MAX_QUEUE_LENGTH {
            return false;
        }
        queue.push_back((text, cfg));
    }
    let should_spawn = {
        let mut running = state.worker_running.lock().unwrap();
        if running.contains(&guild_id) {
            false
        } else {
            running.insert(guild_id);
            true
        }
    };
    if should_spawn {
        let sctx = ctx.clone();
        let vc_state = data.vc.clone();
        tokio::spawn(async move {
            worker(sctx, vc_state, guild_id).await;
        });
    }
    true
}

/// キューを捌くワーカー（元: TTSCog._worker）。
async fn worker(ctx: serenity::Context, state: Arc<super::VcState>, guild_id: u64) {
    loop {
        let next = {
            let mut queues = state.tts.queues.lock().unwrap();
            queues.get_mut(&guild_id).and_then(|q| q.pop_front())
        };
        let Some((text, cfg)) = next else {
            break;
        };
        // 接続が切れていたら残りを捨てて終わる（Python 版と同じ）。
        if super::bot_voice_channel(&ctx, GuildId::new(guild_id))
            .await
            .is_none()
        {
            state.tts.queues.lock().unwrap().remove(&guild_id);
            break;
        }
        match synthesize_all(&text, &cfg).await {
            Ok(paths) => {
                for path in &paths {
                    if let Err(e) = play_file(&ctx, guild_id, path, &cfg).await {
                        tracing::warn!("TTS再生に失敗: {e}");
                        break;
                    }
                }
                for path in &paths {
                    let _ = std::fs::remove_file(path);
                }
            }
            Err(e) => {
                tracing::warn!("TTS合成に失敗: {e}");
            }
        }
    }
    state.tts.worker_running.lock().unwrap().remove(&guild_id);
    // 読み上げが終わって対象チャンネルも無ければリースを返す（Python 版の
    // _worker 終了処理。接続自体は残る場合があるため release は任意）。
    if !state
        .tts
        .read_channels
        .lock()
        .unwrap()
        .contains_key(&guild_id)
    {
        // セッション記録だけ合わせる（実切断は release 側の判断）。
        let outcome = {
            let mut sessions = state.sessions.lock().unwrap();
            match sessions.get_mut(&guild_id) {
                Some(session) => session.release(Some("tts")),
                None => crate::logic::vc::voice_session::ReleaseOutcome::NotPresent,
            }
        };
        if outcome == crate::logic::vc::voice_session::ReleaseOutcome::FullRelease {
            state.sessions.lock().unwrap().remove(&guild_id);
            if let Some(manager) = super::songbird(&ctx).await {
                let _ = manager.leave(GuildId::new(guild_id)).await;
            }
        }
    }
}

// ---------------------------------------------------------------- 入口

/// 読み上げの接続を確保する（元: TTSCog._ensure_connection）。
async fn ensure_tts_connection(ctx: Context<'_>) -> Result<GuildId, String> {
    let guild_id = ctx
        .guild_id()
        .ok_or_else(|| "サーバーの中で実行してください。".to_string())?;
    // 既に接続済みならそのチャンネル、無ければ実行者のチャンネルへ。
    let channel = match super::bot_voice_channel(ctx.serenity_context(), guild_id).await {
        Some(channel) => channel,
        None => super::user_voice_channel(ctx.serenity_context(), guild_id, ctx.author().id)
            .ok_or_else(|| "先にボイスチャンネルに参加してください。".to_string())?,
    };
    super::acquire_connection(
        ctx.serenity_context(),
        ctx.data(),
        guild_id.get(),
        channel.get(),
        "tts",
        ctx.author().id.get(),
        &ctx.author().name,
        ctx.channel_id().get(),
    )
    .await?;
    Ok(guild_id)
}

/// /voice tts start（元: _start_impl）。
pub async fn start_impl(ctx: Context<'_>) -> Result<(), Error> {
    ctx.defer().await?;
    let guild_id = match ensure_tts_connection(ctx).await {
        Ok(id) => id,
        Err(message) => {
            ctx.say(message).await?;
            return Ok(());
        }
    };
    ctx.data()
        .vc
        .tts
        .read_channels
        .lock()
        .unwrap()
        .insert(guild_id.get(), ctx.channel_id().get());
    let cfg = ctx.data().vc.tts.get_settings(ctx.author().id.get());
    ctx.say(format!(
        "🗣️ **読み上げを開始しました**\n<#{}>
の発言を読み上げます（VC にいる人だけ）。\n{}",
        ctx.channel_id().get(),
        settings_line(&cfg)
    ))
    .await?;
    Ok(())
}

/// /voice tts stop（元: _stop_impl）。VC には残る。
pub async fn stop_impl(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().ok_or("サーバーの中で実行してください。")?;
    let state = &ctx.data().vc.tts;
    let was_active = state
        .read_channels
        .lock()
        .unwrap()
        .remove(&guild_id.get())
        .is_some();
    state.queues.lock().unwrap().remove(&guild_id.get());
    if was_active {
        ctx.say("🔇 読み上げを停止しました。VC には残っています（退出は `/voice connection` の「VC退出」）。")
            .await?;
    } else {
        ctx.send(
            poise::CreateReply::default()
                .content("読み上げは開始されていません。")
                .ephemeral(true),
        )
        .await?;
    }
    Ok(())
}

/// /voice tts say（元: _say_impl）。
pub async fn say_impl(ctx: Context<'_>, text: String) -> Result<(), Error> {
    let text = text.trim().to_string();
    if text.is_empty() {
        ctx.send(
            poise::CreateReply::default()
                .content("読み上げる文章を入力してください。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let guild_id = match ensure_tts_connection(ctx).await {
        Ok(id) => id,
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
    if enqueue(
        ctx.serenity_context(),
        ctx.data(),
        guild_id.get(),
        text,
        ctx.author().id.get(),
    ) {
        ctx.send(
            poise::CreateReply::default()
                .content("読み上げキューに追加しました。")
                .ephemeral(true),
        )
        .await?;
    } else {
        ctx.send(
            poise::CreateReply::default()
                .content("読み上げキューがいっぱいです。少し待ってからお試しください。")
                .ephemeral(true),
        )
        .await?;
    }
    Ok(())
}

/// /voice tts settings（元: TTSSettingsModal の送信処理）。
#[allow(clippy::too_many_arguments)]
pub async fn settings_impl(
    ctx: Context<'_>,
    speaker: Option<i64>,
    pitch: Option<f64>,
    speed: Option<f64>,
    engine: Option<String>,
    voice: Option<String>,
) -> Result<(), Error> {
    let result = ctx.data().vc.tts.apply_settings(
        ctx.author().id.get(),
        speaker,
        pitch,
        speed,
        engine.as_deref(),
        voice,
        None,
    );
    match result {
        Ok(cfg) => {
            ctx.send(
                poise::CreateReply::default()
                    .content(format!(
                        "読み上げ設定を保存しました。\n{}",
                        settings_line(&cfg)
                    ))
                    .ephemeral(true),
            )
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
    Ok(())
}

/// 発言の自動読み上げ（元: TTSCog.on_message）。
/// main.rs の Message イベントから呼ばれる。
pub async fn handle_message(ctx: &serenity::Context, msg: &Message, data: &crate::features::Data) {
    if msg.author.bot {
        return;
    }
    let Some(guild_id) = msg.guild_id else {
        return;
    };
    let state = &data.vc.tts;
    let target = state
        .read_channels
        .lock()
        .unwrap()
        .get(&guild_id.get())
        .copied();
    if target != Some(msg.channel_id.get()) {
        return;
    }
    // Bot が VC から切れていたら読み上げを止める（Python 版と同じ）。
    let Some(bot_channel) = super::bot_voice_channel(ctx, guild_id).await else {
        state.read_channels.lock().unwrap().remove(&guild_id.get());
        return;
    };
    // 発言者が同じ VC にいる場合だけ読む。
    let author_channel = super::user_voice_channel(ctx, guild_id, msg.author.id);
    if author_channel != Some(bot_channel) {
        return;
    }
    if is_ignored_message(&msg.content) {
        return;
    }
    let text = clean_message_text(&msg.content, !msg.attachments.is_empty());
    if text.is_empty() {
        return;
    }
    enqueue(ctx, data, guild_id.get(), text, msg.author.id.get());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_encode_keeps_unreserved() {
        assert_eq!(percent_encode("abc-_.~"), "abc-_.~");
        assert_eq!(percent_encode("あ"), "%E3%81%82");
        assert_eq!(percent_encode("a b"), "a%20b");
    }

    #[test]
    fn settings_line_formats_both_engines() {
        let mut cfg = TtsSettings::default();
        assert!(settings_line(&cfg).contains("話者ID"));
        cfg.engine = TtsEngine::Sarashina;
        assert!(settings_line(&cfg).contains("Sarashina"));
    }

    #[test]
    fn sarashina_split_respects_limit() {
        // Python 版 _split_text は両エンジン共通で 300 字に切り捨ててから
        // 分割する（tts.py の TTS_MAX_CHARS=300）。Sarashina の上限
        // 1,000 字はその内側にある。
        let text = "あ".repeat(250);
        let chunks = split_for_sarashina(&text);
        assert!(chunks
            .iter()
            .all(|c| c.chars().count() <= sarashina::TTS_MAX_CHARS));
        assert_eq!(chunks.concat(), text);
        // 300 字を超える入力は Python 版と同じく切り捨てられる。
        let long = "あ".repeat(2500);
        let chunks = split_for_sarashina(&long);
        assert_eq!(chunks.concat().chars().count(), 300);
    }
}
