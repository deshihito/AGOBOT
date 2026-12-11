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

// import logging (mapped)

// import threading (mapped)

// import time (mapped)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/voicechanger/common.py:6:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/voicechanger/common.py:8:0)

// UNIMPLEMENTED: import `discord.opus` has no Rust mapping (core/vc/voicechanger/common.py:9:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/voicechanger/common.py:10:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/voicechanger/common.py:11:0)

// UNIMPLEMENTED: project import `core.support.legacy` has unresolved symbol(s): Responder (core/vc/voicechanger/common.py:13:0)

// project import `core.vc` resolved via crate::

// UNIMPLEMENTED: project import `core.support.messages` has unresolved symbol(s): VOICE_NOT_JOINED, voice_connection_failed (core/vc/voicechanger/common.py:15:0)

pub use crate::core::vc::voice_session::VoiceBusy;
// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): get_manager (core/vc/voicechanger/common.py:16:0)

pub use crate::core::support::emojis::CLOCK;
pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::MUSIC;
pub use crate::core::support::emojis::PAUSE;
pub use crate::core::support::emojis::THU;

pub const SAMPLE_RATE: i64 = 48000;

pub const CHANNELS: i64 = 2;

pub const SAMPLE_WIDTH: i64 = 2;

pub const CHUNK_DURATION: f64 = 0.02;

pub const OPUS_SILENCE: &[u8] = vec![248u8, 255u8, 254u8];

pub const DEFAULT_TARGET_BUFFER_MS: f64 = 20.0;

pub const DEFAULT_MAX_BUFFER_MS: f64 = 40.0;

pub const DEFAULT_FADE_MS: f64 = 5.0;

// UNIMPLEMENTED: import `functools` has no Rust mapping (core/vc/voicechanger/common.py:40:0)

// UNIMPLEMENTED: project import `core.support.embeds` has unresolved symbol(s): we (core/vc/voicechanger/common.py:41:0)

pub fn main() {
    let mut logger = __XlateLogger::new(&format!("{}", "cogs.sio_voicechanger"));
    let mut FRAME_SIZE = CHANNELS * SAMPLE_WIDTH;
    let mut BYTES_PER_SECOND = SAMPLE_RATE * FRAME_SIZE;
    let mut CHUNK_BYTES = (CHUNK_DURATION * (BYTES_PER_SECOND as f64) as i64);
    let mut we = _partial(_shared_we);
}
