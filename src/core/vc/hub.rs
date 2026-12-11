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

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// import re (mapped)

// UNIMPLEMENTED: import `shlex` has no Rust mapping (core/vc/hub.py:7:0)

// import subprocess (mapped)

// import tempfile (mapped)

// import time (mapped)

// import dataclasses (mapped)

// import pathlib (mapped)

// UNIMPLEMENTED: import `aiohttp` has no Rust mapping (core/vc/hub.py:13:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/hub.py:14:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/hub.py:15:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/hub.py:16:0)

pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::VOL;

// project import `core.general` resolved via crate::

// project import `core.support.usage_stats` resolved via crate::

pub use crate::core::support::legacy::Responder;

pub use crate::core::vc::voice_session::feature_label;
pub use crate::core::vc::voice_session::stop_hint;
pub use crate::core::vc::voice_session::VoiceBusy;
// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): get_manager (core/vc/hub.py:21:0)

// UNIMPLEMENTED: project import `core.vc.voice_media` has unresolved symbol(s): add_audio_source, remove_audio_source (core/vc/hub.py:22:0)

pub use crate::core::support::panel_v2::as_embed_v2;
pub use crate::core::support::panel_v2::as_panel_v2;
// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): edit_panel_v2, track_panel_message (core/vc/hub.py:23:0)

// UNIMPLEMENTED: project import `core.vc.common` has unresolved symbol(s): * (core/vc/hub.py:25:0)

pub use crate::core::vc::common::format_elapsed;
pub use crate::core::vc::common::vc_genre_for_action;
pub use crate::core::vc::common::COGS;
pub use crate::core::vc::common::GVC_ROOM_FORMS;
pub use crate::core::vc::common::LAZY_EXTENSIONS;
pub use crate::core::vc::common::VC_GENRE_ALIASES;
pub use crate::core::vc::common::VOICE_GENRES;
// UNIMPLEMENTED: project import `core.vc.common` has unresolved symbol(s): GVC_ROOM_ACTIONS, VOICE_ACTIONS_BY_GENRE (core/vc/hub.py:26:0)

// UNIMPLEMENTED: project import `core.vc.trigger` has unresolved symbol(s): VoiceTriggerManageView, VoiceTriggerRegisterView, _scan_recent_audios (core/vc/hub.py:27:0)

// UNIMPLEMENTED: project import `core.vc.tts` has unresolved symbol(s): TTSSayModal, TTSSettingsModal (core/vc/hub.py:28:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.sio_voice")))
}

// UNIMPLEMENTED: class VoiceHub: inheritance from commands.Cog is not supported in v1 (core/vc/hub.py:33:0)

// UNIMPLEMENTED: class VoiceGenreSelect: inheritance from discord.ui.Select is not supported in v1 (core/vc/hub.py:396:0)

// UNIMPLEMENTED: class VoiceActionSelect: inheritance from discord.ui.Select is not supported in v1 (core/vc/hub.py:417:0)

// UNIMPLEMENTED: class VoiceHistorySelect: inheritance from discord.ui.Select is not supported in v1 (core/vc/hub.py:442:0)

// UNIMPLEMENTED: class VoicePanelView: inheritance from discord.ui.View is not supported in v1 (core/vc/hub.py:464:0)

// UNIMPLEMENTED: class GlobalRoomModal: inheritance from discord.ui.Modal is not supported in v1 (core/vc/hub.py:534:0)

// UNIMPLEMENTED: class GvcRoomModal: inheritance from discord.ui.Modal is not supported in v1 (core/vc/hub.py:548:0)

// UNIMPLEMENTED: class MusicSearchModal: inheritance from discord.ui.Modal is not supported in v1 (core/vc/hub.py:569:0)

fn main() {}
