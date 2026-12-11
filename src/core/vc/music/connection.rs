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

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/music/connection.py:1:0)

// UNIMPLEMENTED: project import `core.support.messages` has unresolved symbol(s): VOICE_NOT_JOINED (core/vc/music/connection.py:2:0)

pub use crate::core::support::panel_v2::as_embed_v2;
// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): edit_message_v2 (core/vc/music/connection.py:3:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/music/connection.py:4:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/music/connection.py:5:0)

// import asyncio (mapped)

// import time (mapped)

// import types (types) (erased)

// import logging (mapped)

// UNIMPLEMENTED: import `string` has no Rust mapping (core/vc/music/connection.py:10:0)

// import subprocess (mapped)

// import json (mapped)

// import io (mapped)

// import os (mapped)

// UNIMPLEMENTED: import `shlex` has no Rust mapping (core/vc/music/connection.py:15:0)

// import tempfile (mapped)

// UNIMPLEMENTED: import `yt_dlp` has no Rust mapping (core/vc/music/connection.py:17:0)

// UNIMPLEMENTED: import `struct` has no Rust mapping (core/vc/music/connection.py:18:0)

// import math (mapped)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/music/connection.py:20:0)

// import threading (mapped)

// import random (mapped)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/music/connection.py:23:0)

// UNIMPLEMENTED: import `scipy` has no Rust mapping (core/vc/music/connection.py:24:0)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/music/connection.py:25:0)

// import re (mapped)

// UNIMPLEMENTED: import `wave` has no Rust mapping (core/vc/music/connection.py:27:0)

// UNIMPLEMENTED: import `discord.opus` has no Rust mapping (core/vc/music/connection.py:28:0)

// project import `core.vc` resolved via crate::

pub use crate::core::vc::voice_session::VoiceBusy;
// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): SHARED_FEATURES, get_manager (core/vc/music/connection.py:30:0)

// UNIMPLEMENTED: project import `core.vc.voice_media` has unresolved symbol(s): add_audio_source, has_audio_source, remove_audio_source (core/vc/music/connection.py:31:0)

pub use crate::core::support::legacy::Responder;
pub use crate::core::support::legacy::TRANSIENT_LOG_DELETE_AFTER_SECONDS;

pub use crate::core::support::emojis::CLOCK;
pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::MUSIC;
pub use crate::core::support::emojis::SUCCESS;
pub use crate::core::support::emojis::VOL;

// UNIMPLEMENTED: project import `core.vc.music.music_activity` has unresolved symbol(s): build_music_activity_snapshot (core/vc/music/connection.py:34:0)

// UNIMPLEMENTED: project import `core.vc.music.common` has unresolved symbol(s): * (core/vc/music/connection.py:36:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.sio_music")))
}

pub struct ConnectionMixin {}
impl ConnectionMixin {
    // UNIMPLEMENTED: return type of `_join_impl` cannot be determined uniquely from its return statements (core/vc/music/connection.py:42:4)
    // UNIMPLEMENTED: return type of `_leave_impl` cannot be determined uniquely from its return statements (core/vc/music/connection.py:69:4)
    pub fn _stop_hint(feature: String) -> String {
        use crate::core::vc::voice_session::stop_hint;
        stop_hint(feature)
    }
    // UNIMPLEMENTED: decorator `@commands.command()` is unsupported by default (core/vc/music/connection.py:104:4)
    // UNIMPLEMENTED: function `ffversion` has unannotated parameter(s): ctx (core/vc/music/connection.py:104:4)
    pub async fn _ensure_music_connection(&self, r: Responder) -> Option<String> {
        let mut guild = r.guild;
        if guild.is_none() {
            return Some("サーバーの中で実行してください。".to_string());
        }
        if todo!("UNIMPLEMENTED: expression NamedExpr is not supported in v1") {
            return Some(busy);
        }
        let mut vc = guild.voice_client;
        if vc.is_some() && vc.is_connected() {
            let mut session = self.voice_sessions.get(guild.id);
            if session.is_some()
                && session.feature != "music"
                && !session.shared_leases.contains(&"music")
            {
                // UNIMPLEMENTED: except handler for unmodeled exception `VoiceBusy` is unsupported (inheritance hierarchy cannot be verified statically) (core/vc/music/connection.py:144:16)
            }
            return None;
        }
        let mut voice = getattr(r.user, "voice", ());
        let mut channel = voice
            .get("channel")
            .cloned()
            .unwrap_or(serde_json::json!(()));
        if channel.is_none() {
            return Some("先にボイスチャンネルに参加してください。".to_string());
        }
        // UNIMPLEMENTED: except handler for unmodeled exception `VoiceBusy` is unsupported (inheritance hierarchy cannot be verified statically) (core/vc/music/connection.py:156:8)
        None
    }
}

fn main() {}
