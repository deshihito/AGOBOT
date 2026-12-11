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

// import io (mapped)

// import logging (mapped)

// import re (mapped)

// import subprocess (mapped)

// import threading (mapped)

// import time (mapped)

// UNIMPLEMENTED: import `wave` has no Rust mapping (core/vc/rec/session.py:9:0)

// UNIMPLEMENTED: import `ctypes.util` has no Rust mapping (core/vc/rec/session.py:10:0)

// import math (mapped)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/rec/session.py:12:0)

// UNIMPLEMENTED: import `scipy.signal` has no Rust mapping (core/vc/rec/session.py:13:0)

// import collections (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/rec/session.py:15:0)

// UNIMPLEMENTED: import `discord.opus` has no Rust mapping (core/vc/rec/session.py:16:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/rec/session.py:17:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/rec/session.py:18:0)

// UNIMPLEMENTED: project import `core.support.legacy` has unresolved symbol(s): Responder (core/vc/rec/session.py:19:0)

// project import `core.vc` resolved via crate::

// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): VoiceBusy, get_manager (core/vc/rec/session.py:21:0)

pub use crate::core::vc::voice_recv_patch::patch_voice_recv_client;

pub use crate::core::support::messages::FEATURE_UNAVAILABLE_CONTACT;
// UNIMPLEMENTED: project import `core.support.messages` has unresolved symbol(s): VOICE_NOT_JOINED, voice_connection_failed (core/vc/rec/session.py:23:0)

pub use crate::core::support::emojis::CLOCK;
pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::MUSIC;
pub use crate::core::support::emojis::PAUSE;

// UNIMPLEMENTED: project import `core.vc.rec.common` has unresolved symbol(s): * (core/vc/rec/session.py:26:0)

// UNIMPLEMENTED: project import `core.vc.rec.common` has unresolved symbol(s): RECORD_LIMIT_SECONDS (core/vc/rec/session.py:27:0)

// UNIMPLEMENTED: project import `core.vc.rec.sink` has unresolved symbol(s): RecordingSink (core/vc/rec/session.py:28:0)

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): as_embed_v2 (core/vc/rec/session.py:29:0)

pub struct SessionMixin {}
impl SessionMixin {
    // UNIMPLEMENTED: return type of `_record_impl` cannot be determined uniquely from its return statements (core/vc/rec/session.py:35:4)
    // UNIMPLEMENTED: return type of `start_command` cannot be determined uniquely from its return statements (core/vc/rec/session.py:46:4)
    // UNIMPLEMENTED: return type of `_record_cleanup` cannot be determined uniquely from its return statements (core/vc/rec/session.py:115:4)
    // UNIMPLEMENTED: function `_announce_recording` has unannotated parameter(s): voice_channel (core/vc/rec/session.py:139:4)
    // UNIMPLEMENTED: return type of `stop_command` cannot be determined uniquely from its return statements (core/vc/rec/session.py:156:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/vc/rec/session.py:171:4)
    pub async fn status_command(&self, r: Responder) {
        let mut session = self.sessions.get(r.guild.id);
        if session {
            let mut sink: RecordingSink = session["sink"];
            let mut elapsed = (std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs_f64()
                - session["start"] as i64);
            let mut embed = discord.Embed();
        } else {
            let mut embed = discord.Embed();
        }
        (r.send()).await;
    }
}

pub fn main() {
    let mut logger = __XlateLogger::new(&format!("{}", "cogs.sio_rec"));
}
