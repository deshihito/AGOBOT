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

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// import threading (mapped)

// import time (mapped)

// import re (mapped)

// UNIMPLEMENTED: import `difflib` has no Rust mapping (core/vc/karaoke/entry.py:9:0)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/karaoke/entry.py:10:0)

// UNIMPLEMENTED: import `aiohttp` has no Rust mapping (core/vc/karaoke/entry.py:11:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/karaoke/entry.py:12:0)

// UNIMPLEMENTED: import `discord.opus` has no Rust mapping (core/vc/karaoke/entry.py:13:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/karaoke/entry.py:14:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/karaoke/entry.py:15:0)

// project import `core.support.legacy` resolved via crate::

// project import `core.vc` resolved via crate::

// UNIMPLEMENTED: project import `core.vc.vosk_model` has unresolved symbol(s): ensure_model (core/vc/karaoke/entry.py:18:0)

// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): get_manager (core/vc/karaoke/entry.py:19:0)

// project import `core.vc.voice_recv_patch` resolved via crate::

// UNIMPLEMENTED: project import `core.support.messages` has unresolved symbol(s): VOICE_NOT_JOINED (core/vc/karaoke/entry.py:21:0)

// project import `core.support.emojis` resolved via crate::

pub use crate::core::vc::karaoke::common::CHANNELS;
pub use crate::core::vc::karaoke::common::DISCORD_SAMPLE_RATE;
pub use crate::core::vc::karaoke::common::MODEL_PATH;
pub use crate::core::vc::karaoke::common::OPUS_SILENCE;
pub use crate::core::vc::karaoke::common::RMS_SILENCE_THRESHOLD;
pub use crate::core::vc::karaoke::common::SILENCE_THRESHOLD_SEC;
pub use crate::core::vc::karaoke::common::VOSK_SAMPLE_RATE;
// UNIMPLEMENTED: project import `core.vc.karaoke.common` has unresolved symbol(s): annotations, asyncio, json, logging, os, threading, time, re, SequenceMatcher, np, aiohttp, discord, commands, voice_recv, Responder, vc_feature_restore, ensure_model, VoiceBusy, get_manager, patch_voice_recv_client, VOICE_NOT_JOINED, FAILED, MUSIC, logger, _partial, _shared_we, we (core/vc/karaoke/entry.py:28:0)

pub use crate::core::vc::karaoke::dsp::clean_text;
pub use crate::core::vc::karaoke::dsp::resample_48k_to_16k;
// UNIMPLEMENTED: project import `core.vc.karaoke.dsp` has unresolved symbol(s): annotations, asyncio, json, logging, os, threading, time, re, SequenceMatcher, np, aiohttp, discord, commands, voice_recv, Responder, vc_feature_restore, ensure_model, VoiceBusy, get_manager, patch_voice_recv_client, VOICE_NOT_JOINED, FAILED, MUSIC, logger (core/vc/karaoke/entry.py:29:0)

pub use crate::core::vc::karaoke::restore::RestoreMixin;
// UNIMPLEMENTED: project import `core.vc.karaoke.restore` has unresolved symbol(s): annotations, asyncio, json, logging, os, threading, time, re, SequenceMatcher, np, aiohttp, discord, commands, voice_recv, Responder, vc_feature_restore, ensure_model, VoiceBusy, get_manager, patch_voice_recv_client, VOICE_NOT_JOINED, FAILED, MUSIC, logger (core/vc/karaoke/entry.py:30:0)

pub use crate::core::vc::karaoke::session::SessionMixin;
// UNIMPLEMENTED: project import `core.vc.karaoke.session` has unresolved symbol(s): annotations, asyncio, json, logging, os, threading, time, re, SequenceMatcher, np, aiohttp, discord, commands, voice_recv, Responder, vc_feature_restore, ensure_model, VoiceBusy, get_manager, patch_voice_recv_client, VOICE_NOT_JOINED, FAILED, MUSIC, logger (core/vc/karaoke/entry.py:31:0)

// UNIMPLEMENTED: project import `core.vc.karaoke.sink` has unresolved symbol(s): annotations, asyncio, json, logging, os, threading, time, re, SequenceMatcher, np, aiohttp, discord, commands, voice_recv, Responder, vc_feature_restore, ensure_model, VoiceBusy, get_manager, patch_voice_recv_client, VOICE_NOT_JOINED, FAILED, MUSIC, logger, KaraokeSink (core/vc/karaoke/entry.py:32:0)

pub use crate::core::support::panel_v2::as_embed_v2;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.sio_karaoke")))
}

// UNIMPLEMENTED: class KaraokeCog: inheritance from SessionMixin, RestoreMixin, commands.Cog is not supported in v1 (core/vc/karaoke/entry.py:38:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/vc/karaoke/entry.py:166:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<()> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    // UNIMPLEMENTED: import `vosk` has no Rust mapping (core/vc/karaoke/entry.py:24:4)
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
                        if __xlate_exc_matches(&__exc, "ImportError") {
                            let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<()> {
                                    let mut Model = ();
                                    let mut KaldiRecognizer = ();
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
