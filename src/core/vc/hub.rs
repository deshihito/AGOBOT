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

// UNIMPLEMENTED: project import `core.support.legacy` has unresolved symbol(s): Responder (core/vc/hub.py:20:0)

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
