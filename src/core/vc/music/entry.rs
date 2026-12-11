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

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/music/entry.py:1:0)

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): edit_message_v2 (core/vc/music/entry.py:2:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/music/entry.py:3:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/music/entry.py:4:0)

// import asyncio (mapped)

// import time (mapped)

// import types (types) (erased)

// import logging (mapped)

// UNIMPLEMENTED: import `string` has no Rust mapping (core/vc/music/entry.py:9:0)

// import subprocess (mapped)

// import json (mapped)

// import io (mapped)

// import os (mapped)

// UNIMPLEMENTED: import `shlex` has no Rust mapping (core/vc/music/entry.py:14:0)

// import tempfile (mapped)

// UNIMPLEMENTED: import `yt_dlp` has no Rust mapping (core/vc/music/entry.py:16:0)

// UNIMPLEMENTED: import `struct` has no Rust mapping (core/vc/music/entry.py:17:0)

// import math (mapped)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/music/entry.py:19:0)

// import threading (mapped)

// import random (mapped)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/music/entry.py:22:0)

// UNIMPLEMENTED: import `scipy` has no Rust mapping (core/vc/music/entry.py:23:0)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/music/entry.py:24:0)

// import re (mapped)

// UNIMPLEMENTED: import `wave` has no Rust mapping (core/vc/music/entry.py:26:0)

// UNIMPLEMENTED: import `discord.opus` has no Rust mapping (core/vc/music/entry.py:27:0)

// project import `core.vc` resolved via crate::

pub use crate::core::vc::voice_session::VoiceBusy;
// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): SHARED_FEATURES, get_manager (core/vc/music/entry.py:29:0)

// UNIMPLEMENTED: project import `core.vc.voice_media` has unresolved symbol(s): add_audio_source, has_audio_source, remove_audio_source (core/vc/music/entry.py:30:0)

pub use crate::core::support::legacy::Responder;

pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::MUSIC;
pub use crate::core::support::emojis::SUCCESS;

// UNIMPLEMENTED: project import `core.vc.music.music_activity` has unresolved symbol(s): build_music_activity_snapshot (core/vc/music/entry.py:33:0)

pub use crate::core::vc::music::common::build_atempo_filters;
pub use crate::core::vc::music::common::encode_full_id;
pub use crate::core::vc::music::common::is_safe_custom_audio_filter;
pub use crate::core::vc::music::common::niconico_url_kind;
pub use crate::core::vc::music::common::soundcloud_url_kind;
pub use crate::core::vc::music::common::MAX_PLAYBACK_SPEED;
pub use crate::core::vc::music::common::MAX_PLAYLIST_ITEMS;
pub use crate::core::vc::music::common::MAX_QUEUE_SIZE;
pub use crate::core::vc::music::common::MAX_TTS_CHARS;
pub use crate::core::vc::music::common::MIN_PLAYBACK_SPEED;
pub use crate::core::vc::music::common::PANEL_TIMEOUT_SECONDS;
pub use crate::core::vc::music::common::SNAPSHOT_INTERVAL_SECONDS;
pub use crate::core::vc::music::common::YTDL_OPTIONS;
// UNIMPLEMENTED: project import `core.vc.music.common` has unresolved symbol(s): logger, YTDL_COOKIE_FILE, BASE62, SPOTIFY_PLAYLIST_RE, SOUNDCLOUD_URL_RE, NICOVIDEO_URL_RE, LOOP_CHOICES, PLAYLIST_ACTION_CHOICES, PLAYLIST_SCOPE_CHOICES, SAFE_CUSTOM_AUDIO_FILTERS, EQ_SETTINGS, FFMPEG_REALTIME_PRESETS, build_ffmpeg_headers, FFmpegPCMAudioDiagnostics, decode_full_id, we (core/vc/music/entry.py:34:0)

pub use crate::core::vc::music::autoplay::AutoplayMixin;
// UNIMPLEMENTED: project import `core.vc.music.autoplay` has unresolved symbol(s): logger (core/vc/music/entry.py:35:0)

pub use crate::core::vc::music::connection::ConnectionMixin;
// UNIMPLEMENTED: project import `core.vc.music.connection` has unresolved symbol(s): logger (core/vc/music/entry.py:36:0)

pub use crate::core::vc::music::loader::LoaderMixin;
// UNIMPLEMENTED: project import `core.vc.music.loader` has unresolved symbol(s): logger (core/vc/music/entry.py:37:0)

pub use crate::core::vc::music::panel::PanelMixin;
// UNIMPLEMENTED: project import `core.vc.music.panel` has unresolved symbol(s): logger (core/vc/music/entry.py:38:0)

pub use crate::core::vc::music::playback::PlaybackMixin;
// UNIMPLEMENTED: project import `core.vc.music.playback` has unresolved symbol(s): logger (core/vc/music/entry.py:39:0)

pub use crate::core::vc::music::playlists::PlaylistsMixin;
// UNIMPLEMENTED: project import `core.vc.music.playlists` has unresolved symbol(s): logger (core/vc/music/entry.py:40:0)

pub use crate::core::vc::music::restore::RestoreMixin;
// UNIMPLEMENTED: project import `core.vc.music.restore` has unresolved symbol(s): logger (core/vc/music/entry.py:41:0)

pub use crate::core::vc::music::search::SearchMixin;
// UNIMPLEMENTED: project import `core.vc.music.search` has unresolved symbol(s): logger (core/vc/music/entry.py:42:0)

pub use crate::core::vc::music::sink::MAX_GAP_SECONDS;
pub use crate::core::vc::music::sink::RECORDING_ENABLED;
// UNIMPLEMENTED: project import `core.vc.music.sink` has unresolved symbol(s): logger, BYTES_PER_SECOND, FRAME_SIZE, AudioSink (core/vc/music/entry.py:43:0)

pub use crate::core::vc::music::sources::SourcesMixin;
// UNIMPLEMENTED: project import `core.vc.music.sources` has unresolved symbol(s): logger (core/vc/music/entry.py:44:0)

// UNIMPLEMENTED: project import `core.vc.music.spatial` has unresolved symbol(s): logger, PythonSpatialAudioSource, SpatialControlView (core/vc/music/entry.py:45:0)

pub use crate::core::vc::music::state::StateMixin;
// UNIMPLEMENTED: project import `core.vc.music.state` has unresolved symbol(s): logger (core/vc/music/entry.py:46:0)

// UNIMPLEMENTED: project import `core.vc.music.ui` has unresolved symbol(s): logger, SearchModal, CustomEQModal, VoiceControlView, AutoplayToggleButton, build_music_panel_layout, PlaylistNameModal, PlaylistLibraryView (core/vc/music/entry.py:47:0)

// UNIMPLEMENTED: class VoiceCog: inheritance from StateMixin, LoaderMixin, ConnectionMixin, PanelMixin, SourcesMixin, SearchMixin, PlaybackMixin, PlaylistsMixin, RestoreMixin, AutoplayMixin, commands.Cog is not supported in v1 (core/vc/music/entry.py:52:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/vc/music/entry.py:91:0)

pub fn main() {
    let mut logger = __XlateLogger::new(&format!("{}", "cogs.sio_music"));
}
