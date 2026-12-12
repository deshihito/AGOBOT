//! 24/7 ラジオ（/vc のアクション ``radio_panel``）。
//!
//! - 流すのは、各局が公式に公開しているストリーム URL の再生だけ。再配信・録音・
//!   ダウンロードはしない。収録局は、外部プレイヤーでの再生を公式に案内している
//!   SomaFM と Nightride FM のみ（YouTube 等、外部再生が規約で禁じられている
//!   音源は扱わない）。
//! - 接続は core/vc/voice_session の共有リース ``radio`` として持ち、再生は
//!   voice_media のミキサー経由（音楽・読み上げと併用できる）。
//! - 24/7 モード（サーバー設定 guild_settings の ``radio`` セクションに保存）:
//!   ON の間は誰もいなくても自動退出せず（idle_exempt）、切断・Bot 再起動の
//!   あともスーパーバイザーが同じチャンネル・同じ局で復帰させる。
//!   24/7 の切替はサーバー管理権限（manage_guild）がある人だけ。

use std::collections::HashMap;

use serde_json::Value;

#[derive(Clone, Debug)]
struct __XlateLogger {
    name: String,
}
fn __xlate_logger_levels() -> &'static std::sync::Mutex<std::collections::HashMap<String, i64>> {
    static LEVELS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, i64>>> =
        std::sync::OnceLock::new();
    LEVELS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}
#[allow(dead_code)]
struct __XlateLogCapture {
    target: Option<String>,
    level: i64,
    records: Vec<(i64, String, String)>,
}
fn __xlate_log_captures() -> &'static std::sync::Mutex<Vec<__XlateLogCapture>> {
    static CAPTURES: std::sync::OnceLock<std::sync::Mutex<Vec<__XlateLogCapture>>> =
        std::sync::OnceLock::new();
    CAPTURES.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}
fn __xlate_log_capture_begin(__target: Option<String>, __level: i64) {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .push(__XlateLogCapture {
            target: __target,
            level: __level,
            records: Vec::new(),
        });
}
fn __xlate_log_capture_end() -> Vec<(i64, String, String)> {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .pop()
        .map(|__c| __c.records)
        .unwrap_or_default()
}
fn __xlate_log_level_name(__lvl: i64) -> String {
    match __lvl {
        10 => "DEBUG".to_string(),
        20 => "INFO".to_string(),
        30 => "WARNING".to_string(),
        40 => "ERROR".to_string(),
        50 => "CRITICAL".to_string(),
        _ => format!("Level {}", __lvl),
    }
}
impl __XlateLogger {
    fn new(name: impl AsRef<str>) -> Self {
        Self {
            name: name.as_ref().to_string(),
        }
    }
    fn set_level(&self, level: i64) {
        __xlate_logger_levels()
            .lock()
            .unwrap()
            .insert(self.name.clone(), level);
    }
    fn eff_level(&self) -> i64 {
        *__xlate_logger_levels()
            .lock()
            .unwrap()
            .get(&self.name)
            .unwrap_or(&30)
    }
    fn emit(&self, lvl: i64, msg: impl AsRef<str>) {
        // assertLogs capture: a matching capture replaces the
        // handler chain (propagate=False in CPython), so matching
        // records are recorded and not printed.
        let mut __captured = false;
        {
            let mut __caps = __xlate_log_captures().lock().unwrap();
            for __cap in __caps.iter_mut() {
                let __matches = match &__cap.target {
                    None => true,
                    Some(__t) => &self.name == __t || self.name.starts_with(&format!("{}.", __t)),
                };
                if __matches {
                    __captured = true;
                    if lvl >= __cap.level {
                        __cap
                            .records
                            .push((lvl, self.name.clone(), msg.as_ref().to_string()));
                    }
                }
            }
        }
        if !__captured && lvl >= self.eff_level() {
            eprintln!("{}", msg.as_ref());
        }
    }
    fn debug(&self, msg: impl AsRef<str>) {
        self.emit(10, msg);
    }
    fn info(&self, msg: impl AsRef<str>) {
        self.emit(20, msg);
    }
    fn warning(&self, msg: impl AsRef<str>) {
        self.emit(30, msg);
    }
    fn error(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
    fn critical(&self, msg: impl AsRef<str>) {
        self.emit(50, msg);
    }
    fn exception(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
}

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import dataclasses (mapped)

// import logging (mapped)

// typing import (Any, Optional) (erased)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/radio.py:21:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/radio.py:22:0)

pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::SUCCESS;

pub use crate::core::support::guild_settings::get_store;

pub use crate::core::support::legacy::Responder;

// UNIMPLEMENTED: project import `core.vc.voice_media` has unresolved symbol(s): add_audio_source, has_audio_source, remove_audio_source (core/vc/radio.py:27:0)

pub use crate::core::vc::voice_session::VoiceBusy;
// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): get_manager (core/vc/radio.py:28:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.vc.radio"))
}

pub const FEATURE: &str = "radio";

pub const SOURCE_KEY: &str = "radio";

pub const SECTION: &str = "radio";

pub const RESTART_BACKOFF_START: f64 = 5.0;

pub const RESTART_BACKOFF_MAX: f64 = 60.0;

pub const FFMPEG_BEFORE_OPTIONS: &str = "-reconnect 1 -reconnect_streamed 1 -reconnect_delay_max 5";

#[derive(Clone, Debug, PartialEq)]
pub struct Station {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub url: String,
}
impl std::fmt::Display for Station {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "Station(")?;
        write!(
            __f,
            "id='{}'",
            self.id.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "name='{}'",
            self.name.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "desc='{}'",
            self.desc.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "url='{}'",
            self.url.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ")")
    }
}
impl Station {
    pub fn new(id: String, name: String, desc: String, url: String) -> Self {
        Self {
            id,
            name,
            desc,
            url,
        }
    }
}

pub const DEFAULT_STATION: &str = "groovesalad";

pub fn clean_radio_settings(raw: &Value) -> Value {
    raw = if (raw.is_object()) {
        raw
    } else {
        serde_json::Value::Object(vec![].into_iter().collect())
    };
    let mut station = raw.get("station");
    if !STATION_BY_ID.contains_key(&station) {
        station = DEFAULT_STATION;
    }
    let mut channel_id = raw.get("channel_id");
    if !(todo!("UNIMPLEMENTED: isinstance target/class is not statically known"))
        || todo!("UNIMPLEMENTED: isinstance target/class is not statically known")
        || channel_id <= 0
    {
        channel_id = ();
    }
    serde_json::Value::Object(
        vec![
            (
                ("station").to_string(),
                serde_json::to_value(&(station)).unwrap(),
            ),
            (
                ("channel_id").to_string(),
                serde_json::to_value(&(channel_id)).unwrap(),
            ),
            (
                ("always_on").to_string(),
                serde_json::to_value(&(raw.get("always_on", false))).unwrap(),
            ),
            (
                ("playing").to_string(),
                serde_json::to_value(&(raw.get("playing", false))).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

pub fn radio_settings(guild_id: i64) -> Value {
    clean_radio_settings(get_store().get(guild_id, SECTION))
}

pub async fn save_radio_settings(guild_id: i64, values: HashMap<String, Value>) -> Value {
    (get_store().update(guild_id, SECTION)).await
}

// UNIMPLEMENTED: function make_stream_source: return type annotation has no Rust equivalent in v1 (core/vc/radio.py:95:0)

#[derive(Clone, Debug, PartialEq)]
pub struct RadioState {
    pub guild_id: i64,
    pub channel_id: Option<i64>,
    pub desired: bool,
}
impl std::fmt::Display for RadioState {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "RadioState(")?;
        write!(__f, "guild_id={}", self.guild_id)?;
        write!(__f, ", ")?;
        write!(__f, "channel_id={:?}", self.channel_id)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "desired={}",
            if self.desired { "True" } else { "False" }
        )?;
        write!(__f, ")")
    }
}
impl RadioState {
    pub fn new(guild_id: i64, channel_id: Option<i64>, desired: bool) -> Self {
        Self {
            guild_id,
            channel_id,
            desired,
        }
    }
    // UNIMPLEMENTED: dataclass field with non-literal default or unsupported annotation (core/vc/radio.py:107:4)
    // UNIMPLEMENTED: dataclass field with non-literal default or unsupported annotation (core/vc/radio.py:110:4)
    // UNIMPLEMENTED: dataclass field with non-literal default or unsupported annotation (core/vc/radio.py:111:4)
}

// UNIMPLEMENTED: class RadioCog: inheritance from commands.Cog is not supported in v1 (core/vc/radio.py:114:0)

// UNIMPLEMENTED: class RadioPanelView: inheritance from discord.ui.View is not supported in v1 (core/vc/radio.py:332:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/vc/radio.py:447:0)

pub fn main() {
    let mut STATIONS: Vec<Station> = (
        Station::new(
            "groovesalad".to_string(),
            "SomaFM Groove Salad".to_string(),
            "アンビエント".to_string(),
            "https://ice1.somafm.com/groovesalad-128-mp3".to_string(),
        ),
        Station::new(
            "lush".to_string(),
            "SomaFM Lush".to_string(),
            "チルアウト".to_string(),
            "https://ice1.somafm.com/lush-128-mp3".to_string(),
        ),
        Station::new(
            "dronezone".to_string(),
            "SomaFM Drone Zone".to_string(),
            "ドローン／作業用".to_string(),
            "https://ice1.somafm.com/dronezone-128-mp3".to_string(),
        ),
        Station::new(
            "poptron".to_string(),
            "SomaFM PopTron".to_string(),
            "エレクトロポップ".to_string(),
            "https://ice1.somafm.com/poptron-128-mp3".to_string(),
        ),
        Station::new(
            "secretagent".to_string(),
            "SomaFM Secret Agent".to_string(),
            "ラウンジ／スパイジャズ".to_string(),
            "https://ice1.somafm.com/secretagent-128-mp3".to_string(),
        ),
        Station::new(
            "nightride".to_string(),
            "Nightride FM".to_string(),
            "シンセウェーブ".to_string(),
            "https://stream.nightride.fm/nightride.mp3".to_string(),
        ),
    );
    let mut STATION_BY_ID: HashMap<String, Station> = STATIONS
        .iter()
        .map(|s| ((*s).id, *s))
        .collect::<std::collections::HashMap<_, _>>();
}
