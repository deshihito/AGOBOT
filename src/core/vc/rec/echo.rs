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

// import io (mapped)

// import logging (mapped)

// import re (mapped)

// import subprocess (mapped)

// import threading (mapped)

// import time (mapped)

// UNIMPLEMENTED: import `wave` has no Rust mapping (core/vc/rec/echo.py:9:0)

// UNIMPLEMENTED: import `ctypes.util` has no Rust mapping (core/vc/rec/echo.py:10:0)

// import math (mapped)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/rec/echo.py:12:0)

// UNIMPLEMENTED: import `scipy.signal` has no Rust mapping (core/vc/rec/echo.py:13:0)

// import collections (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/rec/echo.py:15:0)

// UNIMPLEMENTED: import `discord.opus` has no Rust mapping (core/vc/rec/echo.py:16:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/rec/echo.py:17:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/rec/echo.py:18:0)

// UNIMPLEMENTED: project import `core.support.legacy` has unresolved symbol(s): Responder (core/vc/rec/echo.py:19:0)

// project import `core.vc` resolved via crate::

pub use crate::core::vc::voice_session::VoiceBusy;
// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): get_manager (core/vc/rec/echo.py:21:0)

pub use crate::core::vc::voice_recv_patch::patch_voice_recv_client;

pub use crate::core::support::messages::not_running;
// UNIMPLEMENTED: project import `core.support.messages` has unresolved symbol(s): VOICE_NOT_JOINED, voice_connection_failed (core/vc/rec/echo.py:23:0)

pub use crate::core::support::emojis::CLOCK;
pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::MUSIC;
pub use crate::core::support::emojis::PAUSE;

// UNIMPLEMENTED: project import `core.vc.rec.common` has unresolved symbol(s): * (core/vc/rec/echo.py:26:0)

// UNIMPLEMENTED: project import `core.vc.rec.sink` has unresolved symbol(s): RecordingSink (core/vc/rec/echo.py:27:0)

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): as_embed_v2 (core/vc/rec/echo.py:28:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.sio_rec")))
}

pub struct EchoMixin {}
impl EchoMixin {
    // UNIMPLEMENTED: return type of `_echo_impl` cannot be determined uniquely from its return statements (core/vc/rec/echo.py:34:4)
    // UNIMPLEMENTED: return type of `_echo_start` cannot be determined uniquely from its return statements (core/vc/rec/echo.py:63:4)
    // UNIMPLEMENTED: return type of `_echo_cleanup` cannot be determined uniquely from its return statements (core/vc/rec/echo.py:103:4)
}

fn main() {}
