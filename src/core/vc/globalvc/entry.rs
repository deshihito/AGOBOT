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
        std::panic::set_hook(std::boxed::Box::new(move |info| {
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

// UNIMPLEMENTED: import `array` has no Rust mapping (core/vc/globalvc/entry.py:2:0)

// import asyncio (mapped)

// import dataclasses (mapped)

// import io (mapped)

// import logging (mapped)

// import re (mapped)

// import sys (mapped)

// import threading (mapped)

// import time (mapped)

// import types (types) (erased)

// typing import (Optional) (erased)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/globalvc/entry.py:13:0)

// UNIMPLEMENTED: import `discord.opus` has no Rust mapping (core/vc/globalvc/entry.py:14:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/globalvc/entry.py:15:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/globalvc/entry.py:16:0)

// project import `core.vc` resolved via crate::

// project import `core.support.legacy` resolved via crate::

pub use crate::core::vc::voice_session::VoiceBusy;
// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): get_manager (core/vc/globalvc/entry.py:19:0)

pub use crate::core::vc::voice_recv_patch::patch_voice_recv_client;

// UNIMPLEMENTED: project import `core.support.messages` has unresolved symbol(s): VOICE_NOT_JOINED, voice_connection_failed (core/vc/globalvc/entry.py:21:0)

// UNIMPLEMENTED: project import `core.vc.voice_media` has unresolved symbol(s): add_audio_source, add_receive_sink, remove_audio_source, remove_receive_sink (core/vc/globalvc/entry.py:22:0)

pub use crate::core::vc::globalvc::audio::_JoinRefused;
pub use crate::core::vc::globalvc::audio::_Track;
pub use crate::core::vc::globalvc::audio::_start_room_playback;
pub use crate::core::vc::globalvc::audio::mix_pcm_frames;
// UNIMPLEMENTED: project import `core.vc.globalvc.audio` has unresolved symbol(s): logger, GlobalAudioSink, _SILENCE, GlobalAudioSource, _log_play_end, _ensure_playing, _request_playback (core/vc/globalvc/entry.py:27:0)

pub use crate::core::vc::globalvc::chat::ChatMixin;
// UNIMPLEMENTED: project import `core.vc.globalvc.chat` has unresolved symbol(s): logger (core/vc/globalvc/entry.py:28:0)

pub use crate::core::vc::globalvc::common::CHANNELS;
pub use crate::core::vc::globalvc::common::DISCORD_SAMPLE_RATE;
pub use crate::core::vc::globalvc::common::FRAME_DURATION;
pub use crate::core::vc::globalvc::common::JITTER_PREFILL_FRAMES;
pub use crate::core::vc::globalvc::common::MAX_BUFFER_FRAMES;
pub use crate::core::vc::globalvc::common::PLAYBACK_WATCHDOG_IDLE_SECONDS;
pub use crate::core::vc::globalvc::common::PLAYBACK_WATCHDOG_SECONDS;
pub use crate::core::vc::globalvc::common::SAMPLE_WIDTH;
pub use crate::core::vc::globalvc::common::STALE_VC_GRACE_SECONDS;
pub use crate::core::vc::globalvc::common::TAIL_FLUSH_SECONDS;
pub use crate::core::vc::globalvc::common::TRACK_IDLE_SECONDS;
// UNIMPLEMENTED: project import `core.vc.globalvc.common` has unresolved symbol(s): logger, FRAME_SIZE, FRAME_BYTE_SIZE (core/vc/globalvc/entry.py:29:0)

pub use crate::core::vc::globalvc::connect::ConnectMixin;
// UNIMPLEMENTED: project import `core.vc.globalvc.connect` has unresolved symbol(s): logger (core/vc/globalvc/entry.py:30:0)

pub use crate::core::support::legacy::Responder;
pub use crate::core::vc::globalvc::manage::ManageMixin;
// UNIMPLEMENTED: project import `core.vc.globalvc.manage` has unresolved symbol(s): logger (core/vc/globalvc/entry.py:31:0)

pub use crate::core::vc::globalvc::restore::RestoreMixin;
// UNIMPLEMENTED: project import `core.vc.globalvc.restore` has unresolved symbol(s): logger (core/vc/globalvc/entry.py:32:0)

pub use crate::core::vc::globalvc::rooms::_clear_join;
pub use crate::core::vc::globalvc::rooms::_load_rooms;
pub use crate::core::vc::globalvc::rooms::_persist_rooms;
pub use crate::core::vc::globalvc::rooms::_prune_dead_clients;
pub use crate::core::vc::globalvc::rooms::_room_user_count;
pub use crate::core::vc::globalvc::rooms::_safe_webhook_username;
pub use crate::core::vc::globalvc::rooms::_watchdog_interval_seconds;
pub use crate::core::vc::globalvc::rooms::ensure_official_rooms;
pub use crate::core::vc::globalvc::rooms::RoomConfig;
pub use crate::core::vc::globalvc::rooms::_WEBHOOK_BANNED_WORDS;
// UNIMPLEMENTED: project import `core.vc.globalvc.rooms` has unresolved symbol(s): logger, ROOMS, GLOBAL_ROOMS, _room_to_dict, _room_from_dict, _persist_join, _remove_vc_from_rooms, _disconnect_and_cleanup, _can_delete_room, rotate_room_themes, _room_members (core/vc/globalvc/entry.py:33:0)

pub use crate::core::vc::globalvc::themes::pool_for;
// UNIMPLEMENTED: project import `core.vc.globalvc.themes` has unresolved symbol(s): THEME_POOL, THEME_POOLS, theme_day, theme_for (core/vc/globalvc/entry.py:34:0)

pub use crate::core::vc::globalvc::lang::effective_filter_lang;
pub use crate::core::vc::globalvc::lang::locale_label;
pub use crate::core::vc::globalvc::lang::room_visible;
pub use crate::core::vc::globalvc::lang::server_locale;
pub use crate::core::vc::globalvc::lang::GVC_SETTINGS_SECTION;
pub use crate::core::vc::globalvc::lang::LANG_OVERRIDE_KEY;
pub use crate::core::vc::globalvc::lang::LOCALE_LABELS;

pub use crate::core::vc::globalvc::textlink::_persist_text_links;
pub use crate::core::vc::globalvc::textlink::_remove_text_link;
pub use crate::core::vc::globalvc::textlink::TextLink;
// UNIMPLEMENTED: project import `core.vc.globalvc.textlink` has unresolved symbol(s): logger, ROOM_TEXT_LINKS, CHANNEL_TO_ROOM, _text_link_to_dict, _restore_text_links (core/vc/globalvc/entry.py:36:0)

pub use crate::core::vc::globalvc::ui::_RoomJoinButton;
// UNIMPLEMENTED: project import `core.vc.globalvc.ui` has unresolved symbol(s): logger, _PrivateRoomJoinModal, GlobalRoomListView, _TextChatToggleView (core/vc/globalvc/entry.py:37:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.sio_globalVC")))
}

// UNIMPLEMENTED: class GlobalVCCog: inheritance from ConnectMixin, RestoreMixin, ManageMixin, ChatMixin, commands.Cog is not supported in v1 (core/vc/globalvc/entry.py:42:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/vc/globalvc/entry.py:118:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<()> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    // UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/globalvc/entry.py:24:4)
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
                                    let mut np = ();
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
