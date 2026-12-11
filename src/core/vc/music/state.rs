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

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/music/state.py:1:0)

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): edit_message_v2 (core/vc/music/state.py:2:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/music/state.py:3:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/music/state.py:4:0)

// import asyncio (mapped)

// import time (mapped)

// import types (types) (erased)

// import logging (mapped)

// UNIMPLEMENTED: import `string` has no Rust mapping (core/vc/music/state.py:9:0)

// import subprocess (mapped)

// import json (mapped)

// import io (mapped)

// import os (mapped)

// UNIMPLEMENTED: import `shlex` has no Rust mapping (core/vc/music/state.py:14:0)

// import tempfile (mapped)

// UNIMPLEMENTED: import `yt_dlp` has no Rust mapping (core/vc/music/state.py:16:0)

// UNIMPLEMENTED: import `struct` has no Rust mapping (core/vc/music/state.py:17:0)

// import math (mapped)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/music/state.py:19:0)

// import threading (mapped)

// import random (mapped)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/music/state.py:22:0)

// UNIMPLEMENTED: import `scipy` has no Rust mapping (core/vc/music/state.py:23:0)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/music/state.py:24:0)

// import re (mapped)

// UNIMPLEMENTED: import `wave` has no Rust mapping (core/vc/music/state.py:26:0)

// UNIMPLEMENTED: import `discord.opus` has no Rust mapping (core/vc/music/state.py:27:0)

// project import `core.vc` resolved via crate::

pub use crate::core::vc::voice_session::VoiceBusy;
// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): SHARED_FEATURES, get_manager (core/vc/music/state.py:29:0)

// UNIMPLEMENTED: project import `core.vc.voice_media` has unresolved symbol(s): add_audio_source, has_audio_source, remove_audio_source (core/vc/music/state.py:30:0)

pub use crate::core::support::legacy::Responder;

pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::MUSIC;
pub use crate::core::support::emojis::SUCCESS;

// UNIMPLEMENTED: project import `core.vc.music.music_activity` has unresolved symbol(s): build_music_activity_snapshot (core/vc/music/state.py:33:0)

// UNIMPLEMENTED: project import `core.vc.music.common` has unresolved symbol(s): * (core/vc/music/state.py:35:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.sio_music")))
}

pub struct StateMixin {}
impl StateMixin {
    pub fn cog_unload(&self) {
        self._snapshot_loop.cancel();
        for state in self.states.values() {
            for task_name in ("playlist_load_task", "progress_task").into_iter() {
                let mut task = state.get(task_name);
                if task && !(task.done()) {
                    task.cancel();
                }
            }
        }
    }
    // UNIMPLEMENTED: return type of `get_state` cannot be determined uniquely from its return statements (core/vc/music/state.py:50:4)
    // UNIMPLEMENTED: function activity_snapshot: return type annotation has no Rust equivalent in v1 (core/vc/music/state.py:102:4)
    pub fn _reset_playback(&self, guild_id: i64) {
        let mut state = self.get_state(guild_id);
        for task_name in ("playlist_load_task", "progress_task").into_iter() {
            let mut task = state.get(task_name);
            if task && !(task.done()) {
                task.cancel();
            }
        }
        while !(state["queue"].empty()) {
            state["queue"].get_nowait();
        }
        // UNIMPLEMENTED: assignment target is unsupported (core/vc/music/state.py:118:8)
        // UNIMPLEMENTED: assignment target is unsupported (core/vc/music/state.py:119:8)
        // UNIMPLEMENTED: assignment target is unsupported (core/vc/music/state.py:120:8)
        // UNIMPLEMENTED: assignment target is unsupported (core/vc/music/state.py:121:8)
        // UNIMPLEMENTED: assignment target is unsupported (core/vc/music/state.py:122:8)
        // UNIMPLEMENTED: assignment target is unsupported (core/vc/music/state.py:123:8)
        // UNIMPLEMENTED: assignment target is unsupported (core/vc/music/state.py:124:8)
        // UNIMPLEMENTED: assignment target is unsupported (core/vc/music/state.py:125:8)
        // UNIMPLEMENTED: assignment target is unsupported (core/vc/music/state.py:126:8)
        // UNIMPLEMENTED: assignment target is unsupported (core/vc/music/state.py:127:8)
        // UNIMPLEMENTED: assignment target is unsupported (core/vc/music/state.py:128:8)
        // UNIMPLEMENTED: assignment target is unsupported (core/vc/music/state.py:129:8)
        // UNIMPLEMENTED: assignment target is unsupported (core/vc/music/state.py:130:8)
        self._clear_music_snapshot(guild_id);
    }
    // UNIMPLEMENTED: return type of `_music_cleanup` cannot be determined uniquely from its return statements (core/vc/music/state.py:134:4)
    // UNIMPLEMENTED: function `_busy_message` has unannotated parameter(s): guild (core/vc/music/state.py:140:4)
    // UNIMPLEMENTED: function `_acquire_music` has unannotated parameter(s): guild, channel, user, text_channel (core/vc/music/state.py:148:4)
    pub fn _start_progress_task(&self, guild_id: i64) {
        let mut state = self.get_state(guild_id);
        let mut task = state.get("progress_task");
        if task && !(task.done()) {
            return;
        }
        // UNIMPLEMENTED: assignment target is unsupported (core/vc/music/state.py:161:8)
    }
    pub async fn _progress_loop(&self, guild_id: i64) {
        // UNIMPLEMENTED: except handler for unmodeled exception `asyncio.CancelledError` is unsupported (inheritance hierarchy cannot be verified statically) (core/vc/music/state.py:165:8)
    }
}

fn main() {}
