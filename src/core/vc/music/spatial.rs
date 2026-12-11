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

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/music/spatial.py:1:0)

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): edit_message_v2, edit_panel_view (core/vc/music/spatial.py:2:0)

// UNIMPLEMENTED: project import `core.vc.music.ui` has unresolved symbol(s): _require_same_vc (core/vc/music/spatial.py:3:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/music/spatial.py:4:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/music/spatial.py:5:0)

// import asyncio (mapped)

// import time (mapped)

// import types (types) (erased)

// import logging (mapped)

// UNIMPLEMENTED: import `string` has no Rust mapping (core/vc/music/spatial.py:10:0)

// import subprocess (mapped)

// import json (mapped)

// import io (mapped)

// import os (mapped)

// UNIMPLEMENTED: import `shlex` has no Rust mapping (core/vc/music/spatial.py:15:0)

// import tempfile (mapped)

// UNIMPLEMENTED: import `yt_dlp` has no Rust mapping (core/vc/music/spatial.py:17:0)

// UNIMPLEMENTED: import `struct` has no Rust mapping (core/vc/music/spatial.py:18:0)

// import math (mapped)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/music/spatial.py:20:0)

// import threading (mapped)

// import random (mapped)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/music/spatial.py:23:0)

// UNIMPLEMENTED: import `scipy` has no Rust mapping (core/vc/music/spatial.py:24:0)

// UNIMPLEMENTED: import `scipy.fft` has no Rust mapping (core/vc/music/spatial.py:25:0)

// UNIMPLEMENTED: import `scipy.fft` has no Rust mapping (core/vc/music/spatial.py:26:0)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/music/spatial.py:27:0)

// import re (mapped)

// UNIMPLEMENTED: import `wave` has no Rust mapping (core/vc/music/spatial.py:29:0)

// UNIMPLEMENTED: import `discord.opus` has no Rust mapping (core/vc/music/spatial.py:30:0)

// project import `core.vc` resolved via crate::

pub use crate::core::vc::voice_session::VoiceBusy;
// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): SHARED_FEATURES, get_manager (core/vc/music/spatial.py:32:0)

// UNIMPLEMENTED: project import `core.vc.voice_media` has unresolved symbol(s): add_audio_source, has_audio_source, remove_audio_source (core/vc/music/spatial.py:33:0)

pub use crate::core::support::legacy::Responder;

pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::MUSIC;
pub use crate::core::support::emojis::PAUSE;
pub use crate::core::support::emojis::RESTART;
pub use crate::core::support::emojis::SUCCESS;
pub use crate::core::support::emojis::VOL;

// UNIMPLEMENTED: project import `core.vc.music.music_activity` has unresolved symbol(s): build_music_activity_snapshot (core/vc/music/spatial.py:36:0)

pub use crate::core::vc::music::hrtf::load_hrtf_tables;

pub use crate::core::vc::music::measured::air_absorption_gain;
pub use crate::core::vc::music::measured::load_speakers;

// UNIMPLEMENTED: project import `core.vc.music.common` has unresolved symbol(s): * (core/vc/music/spatial.py:40:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.sio_music")))
}

// UNIMPLEMENTED: return type of `_wfs_tap_table` cannot be determined uniquely from its return statements (core/vc/music/spatial.py:46:0)

pub const _SINGLE_TAP: ((f64, f64),) = ((0.0, 1.0),);

pub const _FDN_OUT_GAIN: f64 = 0.34;

// UNIMPLEMENTED: class PythonSpatialAudioSource: inheritance from discord.AudioSource is not supported in v1 (core/vc/music/spatial.py:79:0)

// UNIMPLEMENTED: function `spatial_panel_embed` has unannotated parameter(s): cog (core/vc/music/spatial.py:647:0)

// UNIMPLEMENTED: class SpatialControlView: inheritance from discord.ui.View is not supported in v1 (core/vc/music/spatial.py:682:0)

pub fn main() {
    let mut _FDN_MATRIX = 0.5
        * np.array(vec![
            vec![1, 1, 1, 1],
            vec![1, -1, 1, -1],
            vec![1, 1, -1, -1],
            vec![1, -1, -1, 1],
        ]);
    let mut _LIVE_TAPS_NARROW = _wfs_tap_table(15.0, 7.5);
    let mut _LIVE_TAPS_WIDE = _wfs_tap_table(30.0, 10.0);
}
