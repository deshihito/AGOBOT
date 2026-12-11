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

// import logging (mapped)

// import threading (mapped)

// import time (mapped)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/voicechanger/entry.py:5:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/voicechanger/entry.py:6:0)

// UNIMPLEMENTED: import `discord.opus` has no Rust mapping (core/vc/voicechanger/entry.py:7:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/voicechanger/entry.py:8:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/voicechanger/entry.py:9:0)

// project import `core.support.legacy` resolved via crate::

// project import `core.vc` resolved via crate::

// UNIMPLEMENTED: project import `core.support.messages` has unresolved symbol(s): VOICE_NOT_JOINED, voice_connection_failed (core/vc/voicechanger/entry.py:12:0)

// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): get_manager (core/vc/voicechanger/entry.py:13:0)

// project import `core.support.emojis` resolved via crate::

// UNIMPLEMENTED: import `functools` has no Rust mapping (core/vc/voicechanger/entry.py:15:0)

pub use crate::core::vc::voicechanger::common::CHANNELS;
pub use crate::core::vc::voicechanger::common::CHUNK_DURATION;
pub use crate::core::vc::voicechanger::common::DEFAULT_FADE_MS;
pub use crate::core::vc::voicechanger::common::DEFAULT_MAX_BUFFER_MS;
pub use crate::core::vc::voicechanger::common::DEFAULT_TARGET_BUFFER_MS;
pub use crate::core::vc::voicechanger::common::OPUS_SILENCE;
pub use crate::core::vc::voicechanger::common::SAMPLE_RATE;
pub use crate::core::vc::voicechanger::common::SAMPLE_WIDTH;
// UNIMPLEMENTED: project import `core.vc.voicechanger.common` has unresolved symbol(s): annotations, logging, threading, time, np, discord, commands, voice_recv, Responder, vc_feature_restore, VOICE_NOT_JOINED, voice_connection_failed, VoiceBusy, get_manager, CLOCK, FAILED, MUSIC, PAUSE, THU, logger, FRAME_SIZE, BYTES_PER_SECOND, CHUNK_BYTES, _partial, _shared_we, we (core/vc/voicechanger/entry.py:16:0)

pub use crate::core::vc::voicechanger::restore::RestoreMixin;
// UNIMPLEMENTED: project import `core.vc.voicechanger.restore` has unresolved symbol(s): annotations, logging, threading, time, np, discord, commands, voice_recv, Responder, vc_feature_restore, VOICE_NOT_JOINED, voice_connection_failed, VoiceBusy, get_manager, CLOCK, FAILED, MUSIC, PAUSE, THU, _partial, logger (core/vc/voicechanger/entry.py:17:0)

pub use crate::core::vc::voicechanger::session::SessionMixin;
// UNIMPLEMENTED: project import `core.vc.voicechanger.session` has unresolved symbol(s): annotations, logging, threading, time, np, discord, commands, voice_recv, Responder, vc_feature_restore, VOICE_NOT_JOINED, voice_connection_failed, VoiceBusy, get_manager, CLOCK, FAILED, MUSIC, PAUSE, THU, _partial, logger (core/vc/voicechanger/entry.py:18:0)

// UNIMPLEMENTED: project import `core.vc.voicechanger.shifter` has unresolved symbol(s): annotations, logging, threading, time, np, discord, commands, voice_recv, Responder, vc_feature_restore, VOICE_NOT_JOINED, voice_connection_failed, VoiceBusy, get_manager, CLOCK, FAILED, MUSIC, PAUSE, THU, _partial, logger, AdaptiveWSOLAPitchShifter (core/vc/voicechanger/entry.py:19:0)

// UNIMPLEMENTED: project import `core.vc.voicechanger.sink` has unresolved symbol(s): annotations, logging, threading, time, np, discord, commands, voice_recv, Responder, vc_feature_restore, VOICE_NOT_JOINED, voice_connection_failed, VoiceBusy, get_manager, CLOCK, FAILED, MUSIC, PAUSE, THU, _partial, logger, VoiceChangerSink (core/vc/voicechanger/entry.py:20:0)

// UNIMPLEMENTED: project import `core.vc.voicechanger.source` has unresolved symbol(s): annotations, logging, threading, time, np, discord, commands, voice_recv, Responder, vc_feature_restore, VOICE_NOT_JOINED, voice_connection_failed, VoiceBusy, get_manager, CLOCK, FAILED, MUSIC, PAUSE, THU, _partial, logger, WaitAndConnectAudioSource (core/vc/voicechanger/entry.py:21:0)

// UNIMPLEMENTED: class VoiceChangerCog: inheritance from SessionMixin, RestoreMixin, commands.Cog is not supported in v1 (core/vc/voicechanger/entry.py:26:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/vc/voicechanger/entry.py:33:0)

pub fn main() {
    let mut logger = __XlateLogger::new(&format!("{}", "cogs.sio_voicechanger"));
}
