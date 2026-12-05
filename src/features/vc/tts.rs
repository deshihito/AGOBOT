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
//! - say / settings は Python 版どおりモーダルで受ける（TTSSayModal /
//!   TTSSettingsModal）。スラッシュコマンドからは直接モーダルを開き、
//!   /vc パネルからはこのモジュール内の他フローと同じくボタン経由で開く。
//! - 話者名の解決（名前の一部→ID）は tts.quest の話者一覧 API を引く。
//!   一覧が取れない場合は ID 直接指定のみ使える。

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::{
    CreateActionRow, CreateButton, CreateEmbed, CreateInputText, CreateInteractionResponse,
    CreateInteractionResponseMessage, CreateModal, GuildId, InputTextStyle, Message,
    ModalInteraction,
};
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

/// 読み上げ文章の上限（元: TTS_MAX_CHARS。TTSSayModal の max_length）。
const TTS_MAX_CHARS: u16 = 300;

/// 一時メッセージの自動削除までの秒数（元: TRANSIENT_LOG_DELETE_AFTER_SECONDS）。
const TRANSIENT_DELETE_SECONDS: u64 = 15;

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
    /// 話者一覧のキャッシュ（元: TTSCog._speakers）。
    pub speakers: Mutex<Option<Vec<String>>>,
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
            speakers: Mutex::new(None),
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

/// Python の `{:g}` / `{:+g}` 書式（有効数字6桁、末尾ゼロ除去）。
fn fmt_g(value: f64) -> String {
    if value == 0.0 {
        return "0".to_string();
    }
    // {:.5e} で有効数字6桁の指数表記にしてから %g の規則で整形する。
    let sci = format!("{value:.5e}");
    let (mantissa, exp) = sci.split_once('e').expect("scientific notation");
    let exp: i32 = exp.parse().expect("exponent");
    let digits: String = mantissa
        .chars()
        .filter(|c| *c != '.' && *c != '-')
        .collect();
    let digits = digits.trim_end_matches('0');
    let digits = if digits.is_empty() { "0" } else { digits };
    let sign = if value < 0.0 { "-" } else { "" };
    if !(-4..6).contains(&exp) {
        let mut m = String::new();
        for (i, c) in digits.chars().enumerate() {
            if i == 1 {
                m.push('.');
            }
            m.push(c);
        }
        return format!(
            "{sign}{m}e{}{:02}",
            if exp < 0 { "-" } else { "+" },
            exp.abs()
        );
    }
    if exp >= 0 {
        let int_len = (exp + 1) as usize;
        if digits.len() <= int_len {
            let mut out = digits.to_string();
            while out.len() < int_len {
                out.push('0');
            }
            return format!("{sign}{out}");
        }
        return format!("{sign}{}.{}", &digits[..int_len], &digits[int_len..]);
    }
    let zeros = (-exp - 1) as usize;
    format!("{sign}0.{}{digits}", "0".repeat(zeros))
}

/// `{:g}` の符号付き版（`{:+g}`）。
fn fmt_g_signed(value: f64) -> String {
    if value > 0.0 {
        format!("+{}", fmt_g(value))
    } else {
        fmt_g(value)
    }
}

/// 話者一覧を取得する（元: _load_speakers）。取得できたらキャッシュする。
pub async fn load_speakers(state: &TtsState) -> Vec<String> {
    if let Some(cached) = state.speakers.lock().unwrap().clone() {
        return cached;
    }
    let transport = ReqwestTransport;
    let url = format!("{TTS_API_BASE}/speakers_array");
    let fetched = async {
        let resp = transport
            .request(HttpRequest::get(&url).timeout(Duration::from_secs(30)))
            .await
            .ok()?;
        let data = resp.json()?;
        let list = data.get("speakers")?.as_array()?;
        Some(
            list.iter()
                .map(|item| item.as_str().unwrap_or("").to_string())
                .collect::<Vec<String>>(),
        )
    }
    .await;
    match fetched {
        Some(speakers) => {
            *state.speakers.lock().unwrap() = Some(speakers.clone());
            speakers
        }
        None => Vec::new(),
    }
}

/// 話者の表示名（元: _speaker_name）。範囲外・空名は「話者ID n」。
pub fn speaker_name(speakers: &[String], speaker: i64) -> String {
    if speaker >= 0 {
        if let Some(name) = speakers.get(speaker as usize) {
            if !name.is_empty() {
                return name.clone();
            }
        }
    }
    format!("話者ID {speaker}")
}

/// 現在の声の表示（元: _voice_display）。
pub fn voice_display(cfg: &TtsSettings, speakers: &[String]) -> String {
    match cfg.engine {
        TtsEngine::Sarashina => format!("Sarashina（{}）", cfg.sarashina_voice),
        TtsEngine::Voicevox => speaker_name(speakers, cfg.speaker_id),
    }
}

/// 話者の解決（元: _resolve_speaker）。数字なら ID、そうでなければ
/// 話者名の部分一致（大文字小文字を区別しない）で探す。
pub fn resolve_speaker(value: &str, speakers: &[String]) -> Result<i64, String> {
    let value = value.trim();
    if !value.is_empty() && value.chars().all(|c| c.is_ascii_digit()) {
        if let Ok(id) = value.parse::<i64>() {
            return Ok(id);
        }
    }
    if speakers.is_empty() {
        return Err("話者一覧を取得できませんでした。話者IDを数字で入力してください。".to_string());
    }
    let needle = value.to_lowercase();
    let matches: Vec<(usize, &String)> = speakers
        .iter()
        .enumerate()
        .filter(|(_, name)| !name.is_empty() && name.to_lowercase().contains(&needle))
        .collect();
    if matches.is_empty() {
        return Err(format!("「{value}」に当てはまる話者がいません。"));
    }
    if matches.len() == 1 {
        return Ok(matches[0].0 as i64);
    }
    let listing = matches
        .iter()
        .take(25)
        .map(|(i, name)| format!("`{i}` {name}"))
        .collect::<Vec<_>>()
        .join("\n");
    let more = if matches.len() > 25 {
        format!("\n…ほか {} 件", matches.len() - 25)
    } else {
        String::new()
    };
    Err(format!(
        "「{value}」は {} 件あります。IDで指定してください。\n{listing}{more}",
        matches.len()
    ))
}

impl TtsState {
    /// 設定を検証・保存し、完了メッセージを返す（元: _apply_config）。
    /// speakers は話者 ID の可用性検証用（取得できていなければ空でよい）。
    #[allow(clippy::too_many_arguments)]
    pub fn apply_config_message(
        &self,
        user_id: u64,
        speaker: Option<i64>,
        pitch: f64,
        speed: f64,
        engine: TtsEngine,
        sarashina_voice: Option<&str>,
        speakers: &[String],
    ) -> Result<String, String> {
        let availability: Vec<bool> = speakers.iter().map(|name| !name.is_empty()).collect();
        let availability = if availability.is_empty() {
            None
        } else {
            Some(availability.as_slice())
        };
        let mut cfg = self.get_settings(user_id);
        cfg.engine = engine;
        if let Some(voice) = sarashina_voice {
            cfg.sarashina_voice = crate::logic::vc::tts::resolve_sarashina_voice(voice)?;
        }
        if let Some(speaker) = speaker {
            validate_speaker(speaker, availability)?;
            cfg.speaker_id = speaker;
        }
        cfg.pitch = validate_pitch(pitch)?;
        cfg.speed = validate_speed(speed)?;
        self.settings.lock().unwrap().insert(user_id, cfg.clone());
        self.save();
        Ok(match cfg.engine {
            TtsEngine::Sarashina => format!(
                "🗣️ 読み上げ設定\nエンジン: **Sarashina**\n声: **{}**\nピッチ: **{}** 半音 / 話速: **{}** 倍",
                cfg.sarashina_voice,
                fmt_g_signed(cfg.pitch),
                fmt_g(cfg.speed)
            ),
            TtsEngine::Voicevox => format!(
                "🗣️ 読み上げ設定\n話者: **{}**（ID {}）\nピッチ: **{}** 半音 / 話速: **{}** 倍",
                speaker_name(speakers, cfg.speaker_id),
                cfg.speaker_id,
                fmt_g_signed(cfg.pitch),
                fmt_g(cfg.speed)
            ),
        })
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
    ensure_connection_for(
        ctx.serenity_context(),
        ctx.data(),
        guild_id,
        ctx.author().id,
        &ctx.author().name,
        ctx.channel_id().get(),
    )
    .await
}

/// 接続確保の serenity レベル版（モーダル送信後の処理からも使う）。
async fn ensure_connection_for(
    http: &serenity::Context,
    data: &crate::features::Data,
    guild_id: GuildId,
    user_id: serenity::UserId,
    user_name: &str,
    text_channel_id: u64,
) -> Result<GuildId, String> {
    // 既に接続済みならそのチャンネル、無ければ実行者のチャンネルへ。
    let channel = match super::bot_voice_channel(http, guild_id).await {
        Some(channel) => channel,
        None => super::user_voice_channel(http, guild_id, user_id)
            .ok_or_else(|| "先にボイスチャンネルに参加してください。".to_string())?,
    };
    super::acquire_connection(
        http,
        data,
        guild_id.get(),
        channel.get(),
        "tts",
        user_id.get(),
        user_name,
        text_channel_id,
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

/// スラッシュコマンドの応答として直接モーダルを開き、送信を待つ
/// （元: hub.voice_tts の send_modal。flash.rs と同じ型）。
async fn open_modal_direct(
    ctx: Context<'_>,
    modal: CreateModal,
    custom_id: String,
) -> Option<ModalInteraction> {
    let poise::Context::Application(app_ctx) = ctx else {
        return None;
    };
    let http = app_ctx.serenity_context;
    let shard = http.shard.clone();
    let author = app_ctx.interaction.user.id;
    app_ctx
        .interaction
        .create_response(http, CreateInteractionResponse::Modal(modal))
        .await
        .ok()?;
    serenity::collector::ModalInteractionCollector::new(&shard)
        .author_id(author)
        .timeout(Duration::from_secs(300))
        .filter(move |i| i.data.custom_id == custom_id)
        .await
}

/// パネル経由でモーダルを開く（ボタン→モーダルの2段。globalvc 等と同じ型）。
async fn open_modal_via_button(
    ctx: Context<'_>,
    button_id: &str,
    button_label: &str,
    modal: CreateModal,
    custom_id: &str,
) -> Option<ModalInteraction> {
    use poise::futures_util::StreamExt;
    let reply = ctx
        .send(
            poise::CreateReply::default()
                .content("フォームを開きます。")
                .components(vec![CreateActionRow::Buttons(vec![CreateButton::new(
                    button_id.to_string(),
                )
                .label(button_label.to_string())])])
                .ephemeral(true),
        )
        .await
        .ok()?;
    let message = reply.into_message().await.ok()?;
    let shard = ctx.serenity_context().shard.clone();
    let mut stream = Box::pin(
        message
            .await_component_interactions(&shard)
            .author_id(ctx.author().id)
            .timeout(Duration::from_secs(300))
            .stream(),
    );
    let interaction = stream.next().await?;
    crate::features::game::lobby::prompt_modal(
        ctx.serenity_context(),
        &shard,
        &interaction,
        modal,
        custom_id,
        ctx.author().id.get(),
        Duration::from_secs(300),
    )
    .await
}

/// 1回だけ読み上げのモーダル（元: TTSSayModal）。
fn say_modal() -> CreateModal {
    CreateModal::new("tts:say", "1回だけ読み上げ").components(vec![CreateActionRow::InputText(
        CreateInputText::new(InputTextStyle::Paragraph, "読み上げる文章", "text")
            .required(true)
            .max_length(TTS_MAX_CHARS),
    )])
}

/// 読み上げ設定のモーダル（元: TTSSettingsModal。初期値は現在の設定）。
fn settings_modal(cfg: &TtsSettings) -> CreateModal {
    CreateModal::new("tts:settings", "読み上げ設定").components(vec![
        CreateActionRow::InputText(
            CreateInputText::new(
                InputTextStyle::Short,
                "エンジン（voicevox / sarashina）",
                "engine",
            )
            .required(true)
            .max_length(10)
            .value(cfg.engine.as_str()),
        ),
        CreateActionRow::InputText(
            CreateInputText::new(
                InputTextStyle::Short,
                "話者（VOICEVOX用。IDか名前の一部。例: 3 / ずんだ）",
                "speaker",
            )
            .required(true)
            .max_length(40)
            .value(cfg.speaker_id.to_string()),
        ),
        CreateActionRow::InputText(
            CreateInputText::new(
                InputTextStyle::Short,
                "Sarashinaの声（名前。例: aiku / haruka）",
                "sarashina_voice",
            )
            .required(true)
            .max_length(40)
            .value(cfg.sarashina_voice.clone()),
        ),
        CreateActionRow::InputText(
            CreateInputText::new(
                InputTextStyle::Short,
                "ピッチ（半音 -12〜12、0が標準）",
                "pitch",
            )
            .required(true)
            .max_length(6)
            .value(fmt_g(cfg.pitch)),
        ),
        CreateActionRow::InputText(
            CreateInputText::new(
                InputTextStyle::Short,
                "話速（0.5〜2.0、1.0が標準）",
                "speed",
            )
            .required(true)
            .max_length(5)
            .value(fmt_g(cfg.speed)),
        ),
    ])
}

/// モーダル送信への ephemeral 応答（Defer 済みなら followup、未応答なら応答）。
async fn modal_ephemeral(
    http: &serenity::Context,
    submit: &ModalInteraction,
    deferred: bool,
    content: &str,
) {
    if deferred {
        let _ = submit
            .create_followup(
                http,
                serenity::CreateInteractionResponseFollowup::new()
                    .content(content)
                    .ephemeral(true),
            )
            .await;
    } else {
        let _ = submit
            .create_response(
                http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content(content)
                        .ephemeral(true),
                ),
            )
            .await;
    }
}

/// say モーダルの送信処理（元: TTSSayModal.on_submit → _say_impl）。
async fn run_say_submit(
    http: &serenity::Context,
    data: &crate::features::Data,
    submit: &ModalInteraction,
) {
    use crate::logic::support::emojis::FAILED;
    let text = crate::features::game::party::modal_field(submit, "text");
    let text = text.trim().to_string();
    if text.is_empty() {
        modal_ephemeral(
            http,
            submit,
            false,
            &format!("{FAILED} 読み上げる文章を入力してください。"),
        )
        .await;
        return;
    }
    let _ = submit
        .create_response(
            http,
            CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
        )
        .await;
    let Some(guild_id) = submit.guild_id else {
        modal_ephemeral(http, submit, true, "サーバーの中で実行してください。").await;
        return;
    };
    let guild_id = match ensure_connection_for(
        http,
        data,
        guild_id,
        submit.user.id,
        &submit.user.name,
        submit.channel_id.get(),
    )
    .await
    {
        Ok(id) => id,
        Err(message) => {
            modal_ephemeral(http, submit, true, &message).await;
            return;
        }
    };
    if !enqueue(http, data, guild_id.get(), text, submit.user.id.get()) {
        modal_ephemeral(
            http,
            submit,
            true,
            "読み上げ待ちがいっぱいです。少し待ってからもう一度どうぞ。",
        )
        .await;
        return;
    }
    let cfg = data.vc.tts.get_settings(submit.user.id.get());
    let speakers = load_speakers(&data.vc.tts).await;
    let message = submit
        .create_followup(
            http,
            serenity::CreateInteractionResponseFollowup::new().embed(
                CreateEmbed::new().description(format!(
                    "🗣️ 読み上げます（{}）",
                    voice_display(&cfg, &speakers)
                )),
            ),
        )
        .await;
    // 一時メッセージは15秒後に消す（元: delete_after=TRANSIENT）。
    if let Ok(sent) = message {
        let http = http.http.clone();
        let channel_id = sent.channel_id;
        let message_id = sent.id;
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(TRANSIENT_DELETE_SECONDS)).await;
            let _ = channel_id.delete_message(&http, message_id).await;
        });
    }
}

/// settings モーダルの送信処理（元: TTSSettingsModal.on_submit）。
async fn run_settings_submit(
    http: &serenity::Context,
    data: &crate::features::Data,
    submit: &ModalInteraction,
) {
    use crate::logic::support::emojis::FAILED;
    let field = |id: &str| crate::features::game::party::modal_field(submit, id);
    let _ = submit
        .create_response(
            http,
            CreateInteractionResponse::Defer(
                CreateInteractionResponseMessage::new().ephemeral(true),
            ),
        )
        .await;
    let fail = |message: String| format!("{FAILED} {message}");
    let engine_raw = field("engine").trim().to_lowercase();
    let engine = match engine_raw.as_str() {
        "voicevox" => TtsEngine::Voicevox,
        "sarashina" => TtsEngine::Sarashina,
        _ => {
            modal_ephemeral(
                http,
                submit,
                true,
                &fail("エンジンは voicevox か sarashina で入力してください。".to_string()),
            )
            .await;
            return;
        }
    };
    let (Ok(pitch), Ok(speed)) = (
        field("pitch").trim().parse::<f64>(),
        field("speed").trim().parse::<f64>(),
    ) else {
        modal_ephemeral(
            http,
            submit,
            true,
            &fail("ピッチと話速は数値で入力してください。".to_string()),
        )
        .await;
        return;
    };
    let state = &data.vc.tts;
    let result = match engine {
        // Sarashina 時は話者欄ではなく声の名前で指定する（話者IDは保持する）。
        TtsEngine::Sarashina => state.apply_config_message(
            submit.user.id.get(),
            None,
            pitch,
            speed,
            engine,
            Some(field("sarashina_voice").as_str()),
            &[],
        ),
        TtsEngine::Voicevox => {
            let speakers = load_speakers(state).await;
            match resolve_speaker(&field("speaker"), &speakers) {
                Ok(speaker) => state.apply_config_message(
                    submit.user.id.get(),
                    Some(speaker),
                    pitch,
                    speed,
                    engine,
                    None,
                    &speakers,
                ),
                Err(message) => Err(message),
            }
        }
    };
    match result {
        Ok(message) => {
            let _ = submit
                .create_followup(
                    http,
                    serenity::CreateInteractionResponseFollowup::new()
                        .embed(CreateEmbed::new().description(message))
                        .ephemeral(true),
                )
                .await;
        }
        Err(message) => {
            modal_ephemeral(http, submit, true, &fail(message)).await;
        }
    }
}

/// /voice tts say（元: hub.voice_tts の say → TTSSayModal を直接開く）。
pub async fn say_impl(ctx: Context<'_>) -> Result<(), Error> {
    if let Some(submit) = open_modal_direct(ctx, say_modal(), "tts:say".to_string()).await {
        run_say_submit(ctx.serenity_context(), ctx.data(), &submit).await;
    }
    Ok(())
}

/// /vc パネルからの say（ボタン経由で TTSSayModal を開く）。
pub async fn say_panel_flow(ctx: Context<'_>) -> Result<(), Error> {
    if let Some(submit) = open_modal_via_button(
        ctx,
        "tts:say_open",
        "🗣️ 1回だけ読み上げ",
        say_modal(),
        "tts:say",
    )
    .await
    {
        run_say_submit(ctx.serenity_context(), ctx.data(), &submit).await;
    }
    Ok(())
}

/// /voice tts settings（元: hub.voice_tts の settings → TTSSettingsModal）。
pub async fn settings_impl(ctx: Context<'_>) -> Result<(), Error> {
    let cfg = ctx.data().vc.tts.get_settings(ctx.author().id.get());
    if let Some(submit) =
        open_modal_direct(ctx, settings_modal(&cfg), "tts:settings".to_string()).await
    {
        run_settings_submit(ctx.serenity_context(), ctx.data(), &submit).await;
    }
    Ok(())
}

/// /vc パネルからの settings（ボタン経由で TTSSettingsModal を開く）。
pub async fn settings_panel_flow(ctx: Context<'_>) -> Result<(), Error> {
    let cfg = ctx.data().vc.tts.get_settings(ctx.author().id.get());
    if let Some(submit) = open_modal_via_button(
        ctx,
        "tts:settings_open",
        "🗣️ 読み上げ設定",
        settings_modal(&cfg),
        "tts:settings",
    )
    .await
    {
        run_settings_submit(ctx.serenity_context(), ctx.data(), &submit).await;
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
    fn fmt_g_matches_python() {
        // Python の f"{v:g}" / f"{v:+g}" と同じ表記になること。
        assert_eq!(fmt_g(0.0), "0");
        assert_eq!(fmt_g(1.0), "1");
        assert_eq!(fmt_g(0.5), "0.5");
        assert_eq!(fmt_g(2.0), "2");
        assert_eq!(fmt_g(-3.5), "-3.5");
        assert_eq!(fmt_g(12.0), "12");
        assert_eq!(fmt_g(0.25), "0.25");
        assert_eq!(fmt_g(1.23456789), "1.23457");
        assert_eq!(fmt_g(0.00001234), "1.234e-05");
        assert_eq!(fmt_g(1234567.0), "1.23457e+06");
        assert_eq!(fmt_g(100000.0), "100000");
        assert_eq!(fmt_g_signed(3.0), "+3");
        assert_eq!(fmt_g_signed(-3.0), "-3");
        assert_eq!(fmt_g_signed(0.0), "0");
    }

    #[test]
    fn resolve_speaker_by_id_and_name() {
        let speakers: Vec<String> = vec![
            "".to_string(),
            "四国めたん".to_string(),
            "ずんだもん".to_string(),
            "春日部つむぎ".to_string(),
        ];
        // 数字は ID として解決する。
        assert_eq!(resolve_speaker("3", &speakers), Ok(3));
        assert_eq!(resolve_speaker(" 2 ", &speakers), Ok(2));
        // 名前の一部（大小無視）で解決する。
        assert_eq!(resolve_speaker("ずんだ", &speakers), Ok(2));
        // 当てはまらない場合と一覧が無い場合の文言。
        assert_eq!(
            resolve_speaker("不在", &speakers),
            Err("「不在」に当てはまる話者がいません。".to_string())
        );
        assert_eq!(
            resolve_speaker("ずんだ", &[]),
            Err("話者一覧を取得できませんでした。話者IDを数字で入力してください。".to_string())
        );
        // 複数件は候補一覧つきエラー。
        let err = resolve_speaker("ん", &speakers).unwrap_err();
        assert!(
            err.starts_with("「ん」は 2 件あります。IDで指定してください。\n"),
            "{err}"
        );
        assert!(err.contains("`2` ずんだもん"), "{err}");
        // 表示名: 空名・範囲外は「話者ID n」。
        assert_eq!(speaker_name(&speakers, 2), "ずんだもん");
        assert_eq!(speaker_name(&speakers, 0), "話者ID 0");
        assert_eq!(speaker_name(&speakers, 99), "話者ID 99");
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
