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

// UNIMPLEMENTED: import `functools` has no Rust mapping (core/vc/transcription/entry.py:3:0)

// import io (mapped)

// import logging (mapped)

// import os (mapped)

// import threading (mapped)

// import time (mapped)

// UNIMPLEMENTED: import `wave` has no Rust mapping (core/vc/transcription/entry.py:9:0)

// import collections (mapped)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/transcription/entry.py:11:0)

// UNIMPLEMENTED: import `aiohttp` has no Rust mapping (core/vc/transcription/entry.py:12:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/transcription/entry.py:13:0)

// UNIMPLEMENTED: import `discord.opus` has no Rust mapping (core/vc/transcription/entry.py:14:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/transcription/entry.py:15:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/transcription/entry.py:16:0)

// project import `core.support.legacy` resolved via crate::

// project import `core.vc` resolved via crate::

// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): get_manager (core/vc/transcription/entry.py:19:0)

// project import `core.vc.voice_recv_patch` resolved via crate::

// UNIMPLEMENTED: project import `core.support.messages` has unresolved symbol(s): voice_connection_failed (core/vc/transcription/entry.py:21:0)

// UNIMPLEMENTED: project import `core.vc.voice_media` has unresolved symbol(s): add_receive_sink, remove_receive_sink (core/vc/transcription/entry.py:22:0)

// project import `core.vc.transcription.speech_vad` resolved via crate::

// project import `core.support.emojis` resolved via crate::

pub use crate::core::vc::transcription::buffer::UserAudioBuffer;
// UNIMPLEMENTED: project import `core.vc.transcription.buffer` has unresolved symbol(s): annotations, asyncio, functools, io, logging, os, threading, time, wave, deque, np, aiohttp, discord, commands, voice_recv, Responder, vc_feature_restore, VoiceBusy, get_manager, patch_voice_recv_client, voice_connection_failed, add_receive_sink, remove_receive_sink, SpeechDetector, FAILED, LOADING, LOUPE, PAUSE, logger (core/vc/transcription/entry.py:29:0)

pub use crate::core::vc::transcription::common::CHANNELS;
pub use crate::core::vc::transcription::common::CONFIRM_FRAMES;
pub use crate::core::vc::transcription::common::DISCORD_SAMPLE_RATE;
pub use crate::core::vc::transcription::common::FRAME_SEC;
pub use crate::core::vc::transcription::common::HANGOVER_SEC;
pub use crate::core::vc::transcription::common::HIGHPASS_HZ;
pub use crate::core::vc::transcription::common::MAX_GAIN;
pub use crate::core::vc::transcription::common::MAX_GAP_FILL_SEC;
pub use crate::core::vc::transcription::common::MAX_UTTERANCE_SECONDS;
pub use crate::core::vc::transcription::common::MIN_LOUD_FRAMES;
pub use crate::core::vc::transcription::common::MIN_UTTERANCE_SECONDS;
pub use crate::core::vc::transcription::common::MIN_VOICE_BAND_RATIO;
pub use crate::core::vc::transcription::common::MIN_VOICE_RATIO;
pub use crate::core::vc::transcription::common::MIN_VOICE_RMS;
pub use crate::core::vc::transcription::common::ONSET_FRAMES;
pub use crate::core::vc::transcription::common::OPUS_SILENCE;
pub use crate::core::vc::transcription::common::PRE_ROLL_SEC;
pub use crate::core::vc::transcription::common::SAMPLE_WIDTH;
pub use crate::core::vc::transcription::common::SILENCE_THRESHOLD_SEC;
pub use crate::core::vc::transcription::common::TAIL_PAD_SEC;
pub use crate::core::vc::transcription::common::TARGET_PEAK;
pub use crate::core::vc::transcription::common::TRANSCRIPTION_SAMPLE_RATE;
pub use crate::core::vc::transcription::common::VAD_AGGRESSIVENESS;
pub use crate::core::vc::transcription::common::VOICE_BAND_HZ;
pub use crate::core::vc::transcription::common::VOICE_SNR_RATIO;
// UNIMPLEMENTED: project import `core.vc.transcription.common` has unresolved symbol(s): annotations, asyncio, functools, io, logging, os, threading, time, wave, deque, np, aiohttp, discord, commands, voice_recv, Responder, vc_feature_restore, VoiceBusy, get_manager, patch_voice_recv_client, voice_connection_failed, add_receive_sink, remove_receive_sink, SpeechDetector, FAILED, LOADING, LOUPE, PAUSE, logger, FRAME_SIZE, DEBUG_DUMP_DIR, BYTES_PER_FRAME, _partial, _shared_we, we (core/vc/transcription/entry.py:30:0)

pub use crate::core::vc::transcription::dsp::_frame_features;
pub use crate::core::vc::transcription::dsp::resample_48k_to_16k;
// UNIMPLEMENTED: project import `core.vc.transcription.dsp` has unresolved symbol(s): annotations, asyncio, functools, io, logging, os, threading, time, wave, deque, np, aiohttp, discord, commands, voice_recv, Responder, vc_feature_restore, VoiceBusy, get_manager, patch_voice_recv_client, voice_connection_failed, add_receive_sink, remove_receive_sink, SpeechDetector, FAILED, LOADING, LOUPE, PAUSE, logger, _lowpass_taps, _LPF_TAPS, _spectrum_masks, _highpass (core/vc/transcription/entry.py:31:0)

pub use crate::core::vc::transcription::restore::RestoreMixin;
// UNIMPLEMENTED: project import `core.vc.transcription.restore` has unresolved symbol(s): annotations, asyncio, functools, io, logging, os, threading, time, wave, deque, np, aiohttp, discord, commands, voice_recv, Responder, vc_feature_restore, VoiceBusy, get_manager, patch_voice_recv_client, voice_connection_failed, add_receive_sink, remove_receive_sink, SpeechDetector, FAILED, LOADING, LOUPE, PAUSE, logger (core/vc/transcription/entry.py:32:0)

pub use crate::core::vc::transcription::session::SessionMixin;
// UNIMPLEMENTED: project import `core.vc.transcription.session` has unresolved symbol(s): annotations, asyncio, functools, io, logging, os, threading, time, wave, deque, np, aiohttp, discord, commands, voice_recv, Responder, vc_feature_restore, VoiceBusy, get_manager, patch_voice_recv_client, voice_connection_failed, add_receive_sink, remove_receive_sink, SpeechDetector, FAILED, LOADING, LOUPE, PAUSE, logger (core/vc/transcription/entry.py:33:0)

// UNIMPLEMENTED: project import `core.vc.transcription.sink` has unresolved symbol(s): annotations, asyncio, functools, io, logging, os, threading, time, wave, deque, np, aiohttp, discord, commands, voice_recv, Responder, vc_feature_restore, VoiceBusy, get_manager, patch_voice_recv_client, voice_connection_failed, add_receive_sink, remove_receive_sink, SpeechDetector, FAILED, LOADING, LOUPE, PAUSE, logger, TranscriptionSink (core/vc/transcription/entry.py:34:0)

// UNIMPLEMENTED: class TranscriptionCog: inheritance from SessionMixin, RestoreMixin, commands.Cog is not supported in v1 (core/vc/transcription/entry.py:39:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/vc/transcription/entry.py:47:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<()> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    // UNIMPLEMENTED: import `scipy.signal` has no Rust mapping (core/vc/transcription/entry.py:26:4)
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
                                || -> Option<()> {
                                    let mut resample_poly = ();
                                    None
                                },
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
                return;
            }
        }
        let mut logger = __XlateLogger::new(&format!("{}", "cogs.sio_transcription"));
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
