#[derive(Debug, Clone)]
struct __XlateExc {
    kind: String,
    msg: String,
}
impl std::fmt::Display for __XlateExc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.msg)
    }
}
fn __xlate_install_exc_hook() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if info.payload().is::<__XlateExc>() {
                return;
            }
            prev(info);
        }));
    });
}
fn __xlate_raise(kind: &str, msg: String) -> ! {
    __xlate_install_exc_hook();
    std::panic::panic_any(__XlateExc {
        kind: kind.to_string(),
        msg,
    })
}
fn __xlate_exc_parent(kind: &str) -> Option<&'static str> {
    match kind {
        "ZeroDivisionError" | "OverflowError" | "FloatingPointError" => Some("ArithmeticError"),
        "IndexError" | "KeyError" => Some("LookupError"),
        "ModuleNotFoundError" => Some("ImportError"),
        "UnboundLocalError" => Some("NameError"),
        "NotImplementedError" | "RecursionError" => Some("RuntimeError"),
        "UnicodeDecodeError" | "UnicodeEncodeError" | "UnicodeTranslateError" => {
            Some("UnicodeError")
        }
        "UnicodeError" | "JSONDecodeError" => Some("ValueError"),
        "ArgumentError" | "ArgumentTypeError" => Some("Exception"),
        "IndentationError" => Some("SyntaxError"),
        "TabError" => Some("IndentationError"),
        "BrokenPipeError"
        | "ConnectionAbortedError"
        | "ConnectionRefusedError"
        | "ConnectionResetError" => Some("ConnectionError"),
        "BlockingIOError" | "ChildProcessError" | "ConnectionError" | "FileExistsError"
        | "FileNotFoundError" | "InterruptedError" | "IsADirectoryError" | "NotADirectoryError"
        | "PermissionError" | "ProcessLookupError" | "TimeoutError" => Some("OSError"),
        "IOError" | "EnvironmentError" => Some("OSError"),
        "CalledProcessError" | "TimeoutExpired" => Some("SubprocessError"),
        "SubprocessError" => Some("Exception"),
        "ArithmeticError" | "AssertionError" | "AttributeError" | "BufferError" | "EOFError"
        | "ImportError" | "LookupError" | "MemoryError" | "NameError" | "OSError"
        | "ReferenceError" | "RuntimeError" | "StopIteration" | "StopAsyncIteration"
        | "SyntaxError" | "SystemError" | "TypeError" | "ValueError" | "Warning" | "Error" => {
            Some("Exception")
        }
        "EvalError" | "RangeError" | "URIError" => Some("Error"),
        "Exception" | "SystemExit" | "KeyboardInterrupt" | "GeneratorExit" => Some("BaseException"),
        _ => None,
    }
}
fn __xlate_exc_matches(exc: &__XlateExc, expected: &str) -> bool {
    if expected.is_empty() {
        return true;
    }
    expected.split('|').any(|target| {
        if target == "BaseException" || exc.kind.split('|').any(|k| k == target) {
            return true;
        }
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.split('|').next().unwrap_or(&exc.kind);
        loop {
            let cur_norm = if cur == "IOError" || cur == "EnvironmentError" {
                "OSError"
            } else {
                cur
            };
            if cur_norm == target_norm {
                return true;
            }
            match __xlate_exc_parent(cur) {
                Some(parent) => cur = parent,
                None => return false,
            }
        }
    })
}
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

// import io (mapped)

// import logging (mapped)

// import re (mapped)

// import subprocess (mapped)

// import threading (mapped)

// import time (mapped)

// UNIMPLEMENTED: import `wave` has no Rust mapping (core/vc/rec/entry.py:9:0)

// UNIMPLEMENTED: import `ctypes.util` has no Rust mapping (core/vc/rec/entry.py:10:0)

// import math (mapped)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/rec/entry.py:12:0)

// UNIMPLEMENTED: import `scipy.signal` has no Rust mapping (core/vc/rec/entry.py:13:0)

// import collections (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/rec/entry.py:15:0)

// UNIMPLEMENTED: import `discord.opus` has no Rust mapping (core/vc/rec/entry.py:16:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/rec/entry.py:17:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/rec/entry.py:18:0)

// project import `core.support.legacy` resolved via crate::

// project import `core.vc` resolved via crate::

// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): get_manager (core/vc/rec/entry.py:21:0)

// project import `core.vc.voice_recv_patch` resolved via crate::

// UNIMPLEMENTED: project import `core.support.messages` has unresolved symbol(s): VOICE_NOT_JOINED, voice_connection_failed (core/vc/rec/entry.py:23:0)

// project import `core.support.emojis` resolved via crate::

pub use crate::core::vc::rec::common::CHANNELS;
pub use crate::core::vc::rec::common::NOTE_NAMES_FLAT;
pub use crate::core::vc::rec::common::NOTE_NAMES_SHARP;
pub use crate::core::vc::rec::common::OPUS_SILENCE;
pub use crate::core::vc::rec::common::SAMPLE_RATE;
pub use crate::core::vc::rec::common::SAMPLE_WIDTH;
pub use crate::core::vc::rec::common::STATUS_UPDATE_INTERVAL;
// UNIMPLEMENTED: project import `core.vc.rec.common` has unresolved symbol(s): annotations, asyncio, io, logging, re, subprocess, threading, time, wave, ctypes, math, np, find_peaks, collections, discord, commands, voice_recv, Responder, vc_feature_restore, VoiceBusy, get_manager, patch_voice_recv_client, VOICE_NOT_JOINED, voice_connection_failed, CLOCK, FAILED, MUSIC, PAUSE, logger, FRAME_SIZE, BYTES_PER_SECOND, MIN_SAVE_BYTES, RECORD_LIMIT_SECONDS, RESYNC_THRESHOLD_BYTES, we (core/vc/rec/entry.py:25:0)

pub use crate::core::vc::rec::deliver::_pcm_to_wav;
pub use crate::core::vc::rec::deliver::DeliverMixin;
// UNIMPLEMENTED: project import `core.vc.rec.deliver` has unresolved symbol(s): annotations, asyncio, io, logging, re, subprocess, threading, time, wave, ctypes, math, np, find_peaks, collections, discord, commands, voice_recv, Responder, vc_feature_restore, VoiceBusy, get_manager, patch_voice_recv_client, VOICE_NOT_JOINED, voice_connection_failed, CLOCK, FAILED, MUSIC, PAUSE, logger (core/vc/rec/entry.py:26:0)

pub use crate::core::vc::rec::echo::EchoMixin;
// UNIMPLEMENTED: project import `core.vc.rec.echo` has unresolved symbol(s): annotations, asyncio, io, logging, re, subprocess, threading, time, wave, ctypes, math, np, find_peaks, collections, discord, commands, voice_recv, Responder, vc_feature_restore, VoiceBusy, get_manager, patch_voice_recv_client, VOICE_NOT_JOINED, voice_connection_failed, CLOCK, FAILED, MUSIC, PAUSE, logger (core/vc/rec/entry.py:27:0)

pub use crate::core::vc::rec::pitch::analyze_pitch_layers;
pub use crate::core::vc::rec::pitch::format_notes;
pub use crate::core::vc::rec::pitch::freq_to_notes;
pub use crate::core::vc::rec::pitch::midi_to_freq;
pub use crate::core::vc::rec::pitch::PitchMixin;
// UNIMPLEMENTED: project import `core.vc.rec.pitch` has unresolved symbol(s): annotations, asyncio, io, logging, re, subprocess, threading, time, wave, ctypes, math, np, find_peaks, collections, discord, commands, voice_recv, Responder, vc_feature_restore, VoiceBusy, get_manager, patch_voice_recv_client, VOICE_NOT_JOINED, voice_connection_failed, CLOCK, FAILED, MUSIC, PAUSE, logger (core/vc/rec/entry.py:28:0)

pub use crate::core::vc::rec::restore::RestoreMixin;
// UNIMPLEMENTED: project import `core.vc.rec.restore` has unresolved symbol(s): annotations, asyncio, io, logging, re, subprocess, threading, time, wave, ctypes, math, np, find_peaks, collections, discord, commands, voice_recv, Responder, vc_feature_restore, VoiceBusy, get_manager, patch_voice_recv_client, VOICE_NOT_JOINED, voice_connection_failed, CLOCK, FAILED, MUSIC, PAUSE, logger (core/vc/rec/entry.py:29:0)

pub use crate::core::vc::rec::session::SessionMixin;
// UNIMPLEMENTED: project import `core.vc.rec.session` has unresolved symbol(s): annotations, asyncio, io, logging, re, subprocess, threading, time, wave, ctypes, math, np, find_peaks, collections, discord, commands, voice_recv, Responder, vc_feature_restore, VoiceBusy, get_manager, patch_voice_recv_client, VOICE_NOT_JOINED, voice_connection_failed, CLOCK, FAILED, MUSIC, PAUSE, logger (core/vc/rec/entry.py:30:0)

// UNIMPLEMENTED: project import `core.vc.rec.sink` has unresolved symbol(s): annotations, asyncio, io, logging, re, subprocess, threading, time, wave, ctypes, math, np, find_peaks, collections, discord, commands, voice_recv, Responder, vc_feature_restore, VoiceBusy, get_manager, patch_voice_recv_client, VOICE_NOT_JOINED, voice_connection_failed, CLOCK, FAILED, MUSIC, PAUSE, logger, RecordingSink, _EchoAudioSource (core/vc/rec/entry.py:31:0)

pub fn ensure_opus() -> bool {
    if discord.opus.is_loaded() {
        return true;
    }
    let mut opus_path = ctypes.util.find_library("opus");
    if opus_path {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<bool> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<bool> {
                    discord.opus.load_opus(opus_path);
                    return Some(true);
                    None
                }));
            match __try_res_0 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_1 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<bool> { None },
                            ));
                            match __h_res_3 {
                                Ok(__hr) => {
                                    __try_ret_1 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_2 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_2 = Some(__payload);
                        }
                    } else {
                        __try_pend_2 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_2 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_1 {
                return __v;
            }
        }
    }
    let mut possible_paths = vec![
        "libopus.so.0".to_string(),
        "libopus.so".to_string(),
        "/usr/lib/aarch64-linux-gnu/libopus.so.0".to_string(),
        "/usr/lib/arm-linux-gnueabihf/libopus.so.0".to_string(),
        "/usr/lib/x86_64-linux-gnu/libopus.so.0".to_string(),
    ];
    for path in possible_paths {
        // UNIMPLEMENTED: `break`/`continue` inside `try`/`except` targeting an enclosing loop is unsupported (core/vc/rec/entry.py:59:8)
    }
    false
}

// UNIMPLEMENTED: class RecordingCog: inheritance from SessionMixin, PitchMixin, EchoMixin, RestoreMixin, DeliverMixin, commands.Cog is not supported in v1 (core/vc/rec/entry.py:68:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/vc/rec/entry.py:104:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut logger = __XlateLogger::new(&format!("{}", "cogs.sio_rec"));
    })) {
        if let Some(__e) = __payload.downcast_ref::<__XlateExc>() {
            if __e.msg.is_empty() {
                eprintln!("{}", __e.kind);
            } else {
                eprintln!("{}: {}", __e.kind, __e.msg);
            }
            std::process::exit(1);
        }
        std::panic::resume_unwind(__payload);
    }
}
