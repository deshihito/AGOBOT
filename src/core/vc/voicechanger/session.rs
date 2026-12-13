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

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/voicechanger/session.py:5:0)

// import discord (subset mapped)

// UNIMPLEMENTED: import `discord.opus` has no Rust mapping (core/vc/voicechanger/session.py:7:0)

// import discord.ext (subset mapped)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/voicechanger/session.py:9:0)

pub use crate::core::support::legacy::Responder;

// project import `core.vc` resolved via crate::

pub use crate::core::support::messages::not_running;
pub use crate::core::support::messages::voice_connection_failed;
// UNIMPLEMENTED: project import `core.support.messages` has unresolved symbol(s): VOICE_NOT_JOINED (core/vc/voicechanger/session.py:12:0)

pub use crate::core::vc::voice_session::VoiceBusy;
// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): get_manager (core/vc/voicechanger/session.py:13:0)

pub use crate::core::support::emojis::CLOCK;
pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::MUSIC;
pub use crate::core::support::emojis::PAUSE;
pub use crate::core::support::emojis::THU;

// UNIMPLEMENTED: import `functools` has no Rust mapping (core/vc/voicechanger/session.py:15:0)

pub use crate::core::vc::voicechanger::common::*;

pub use crate::core::vc::voicechanger::common::DEFAULT_TARGET_BUFFER_MS;
// UNIMPLEMENTED: project import `core.vc.voicechanger.common` has unresolved symbol(s): we (core/vc/voicechanger/session.py:18:0)

// UNIMPLEMENTED: project import `core.vc.voicechanger.sink` has unresolved symbol(s): VoiceChangerSink (core/vc/voicechanger/session.py:19:0)

pub use crate::core::support::panel_v2::as_embed_v2;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.sio_voicechanger")))
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct SessionMixin {}
impl SessionMixin {
    pub fn __xlate_placeholder() -> Self {
        Self {}
    }
    // UNIMPLEMENTED: return type of `_changer_impl` cannot be determined uniquely from its return statements (core/vc/voicechanger/session.py:26:4)
    pub fn _resolve_buffer(
        current_target: f64,
        buffer_ms: Option<f64>,
        max_ms: Option<f64>,
    ) -> (Option<f64>, Option<f64>, Option<String>) {
        let mut target = if buffer_ms.is_none() {
            current_target
        } else {
            buffer_ms.unwrap()
        };
        if target < 20 {
            return (
                { None },
                { None },
                Some(format!(
                    "{} 目標バッファは20ms以上を指定してください。",
                    FAILED
                )),
            );
        }
        let mut resolved_max = if max_ms.is_some() {
            Some(max_ms.unwrap())
        } else {
            target * 2
        };
        if resolved_max < target {
            return (
                { None },
                { None },
                Some(format!(
                    "{} 上限バッファは目標バッファ以上にしてください。",
                    FAILED
                )),
            );
        }
        (target, resolved_max, { None })
    }
    // UNIMPLEMENTED: function `_apply` has unannotated parameter(s): pitch, buffer_ms, max_ms (core/vc/voicechanger/session.py:71:4)
    // UNIMPLEMENTED: return type of `_send_status` cannot be determined uniquely from its return statements (core/vc/voicechanger/session.py:92:4)
    // UNIMPLEMENTED: function `_start` has unannotated parameter(s): pitch, buffer_ms, max_ms (core/vc/voicechanger/session.py:103:4)
    // UNIMPLEMENTED: return type of `_cleanup` cannot be determined uniquely from its return statements (core/vc/voicechanger/session.py:144:4)
}

fn main() {}
