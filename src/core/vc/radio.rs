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

#[derive(Clone, Debug)]
struct __XlateLogger {
    name: String,
}
fn __xlate_logger_levels() -> &'static std::sync::Mutex<std::collections::HashMap<String, i64>> {
    static LEVELS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, i64>>> =
        std::sync::OnceLock::new();
    LEVELS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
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
        if lvl >= self.eff_level() {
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

// UNIMPLEMENTED: project import `core.support.legacy` has unresolved symbol(s): Responder (core/vc/radio.py:26:0)

// UNIMPLEMENTED: project import `core.vc.voice_media` has unresolved symbol(s): add_audio_source, has_audio_source, remove_audio_source (core/vc/radio.py:27:0)

// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): VoiceBusy, get_manager (core/vc/radio.py:28:0)

pub const FEATURE: &str = "radio";

pub const SOURCE_KEY: &str = "radio";

pub const SECTION: &str = "radio";

pub const RESTART_BACKOFF_START: f64 = 5.0;

pub const RESTART_BACKOFF_MAX: f64 = 60.0;

pub const FFMPEG_BEFORE_OPTIONS: &str = "-reconnect 1 -reconnect_streamed 1 -reconnect_delay_max 5";

pub struct Station {}
impl Station {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/vc/radio.py:45:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/vc/radio.py:46:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/vc/radio.py:47:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/vc/radio.py:48:4)
}

pub const DEFAULT_STATION: &str = "groovesalad";

// UNIMPLEMENTED: function `clean_radio_settings` has unannotated parameter(s): raw (core/vc/radio.py:70:0)

// UNIMPLEMENTED: function radio_settings: return type annotation has no Rust equivalent in v1 (core/vc/radio.py:87:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/vc/radio.py:91:0)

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
    let mut logger = __XlateLogger::new("core.vc.radio");
    let mut STATIONS: Vec<Station> = (
        Station::new(
            "groovesalad",
            "SomaFM Groove Salad",
            "アンビエント",
            "https://ice1.somafm.com/groovesalad-128-mp3",
        ),
        Station::new(
            "lush",
            "SomaFM Lush",
            "チルアウト",
            "https://ice1.somafm.com/lush-128-mp3",
        ),
        Station::new(
            "dronezone",
            "SomaFM Drone Zone",
            "ドローン／作業用",
            "https://ice1.somafm.com/dronezone-128-mp3",
        ),
        Station::new(
            "poptron",
            "SomaFM PopTron",
            "エレクトロポップ",
            "https://ice1.somafm.com/poptron-128-mp3",
        ),
        Station::new(
            "secretagent",
            "SomaFM Secret Agent",
            "ラウンジ／スパイジャズ",
            "https://ice1.somafm.com/secretagent-128-mp3",
        ),
        Station::new(
            "nightride",
            "Nightride FM",
            "シンセウェーブ",
            "https://stream.nightride.fm/nightride.mp3",
        ),
    );
    let mut STATION_BY_ID: HashMap<String, Station> = STATIONS
        .iter()
        .map(|s| ((*s).id, *s))
        .collect::<std::collections::HashMap<_, _>>();
}
