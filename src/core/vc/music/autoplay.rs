use std::collections::HashMap;

fn __truthy(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        serde_json::Value::String(s) => !s.is_empty(),
        serde_json::Value::Array(a) => !a.is_empty(),
        serde_json::Value::Object(o) => !o.is_empty(),
    }
}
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
#[derive(Clone, Debug)]
struct __XlateMatch {
    groups: Vec<Option<String>>,
    start: i64,
    end: i64,
}
impl __XlateMatch {
    fn group(&self, __i: i64) -> String {
        self.groups
            .get(__i as usize)
            .cloned()
            .flatten()
            .unwrap_or_default()
    }
    fn groups(&self) -> Vec<String> {
        self.groups
            .iter()
            .skip(1)
            .map(|__g| __g.clone().unwrap_or_default())
            .collect()
    }
    fn start(&self) -> i64 {
        self.start
    }
    fn end(&self) -> i64 {
        self.end
    }
    fn span(&self) -> (i64, i64) {
        (self.start, self.end)
    }
}
#[derive(Clone)]
struct __XlatePattern {
    re: regex::Regex,
}
impl __XlatePattern {
    fn new(__pat: &str) -> Self {
        let __translated = __pat.replace("(?P<", "(?<");
        Self {
            re: regex::Regex::new(&__translated).unwrap_or_else(|__e| panic!("re.error: {}", __e)),
        }
    }
    fn __captures(&self, __text: &str, __anchored: bool, __full: bool) -> Option<__XlateMatch> {
        let __caps = if __full {
            let __re = regex::Regex::new(&format!("^(?:{})$", self.re.as_str())).ok()?;
            __re.captures(__text)?
        } else if __anchored {
            let __re = regex::Regex::new(&format!("^(?:{})", self.re.as_str())).ok()?;
            __re.captures(__text)?
        } else {
            self.re.captures(__text)?
        };
        let __whole = __caps.get(0)?;
        let __groups: Vec<Option<String>> = (0..__caps.len())
            .map(|__i| __caps.get(__i).map(|__m| __m.as_str().to_string()))
            .collect();
        Some(__XlateMatch {
            groups: __groups,
            start: __text[..__whole.start()].chars().count() as i64,
            end: __text[..__whole.end()].chars().count() as i64,
        })
    }
    fn search(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, false, false)
    }
    fn match_(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, true, false)
    }
    fn fullmatch(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, false, true)
    }
    fn findall(&self, __text: &str) -> Vec<String> {
        if self.re.captures_len() > 1 {
            self.re
                .captures_iter(__text)
                .map(|__c| {
                    __c.get(1)
                        .map(|__m| __m.as_str().to_string())
                        .unwrap_or_default()
                })
                .collect()
        } else {
            self.re
                .find_iter(__text)
                .map(|__m| __m.as_str().to_string())
                .collect()
        }
    }
    fn findall_groups(&self, __text: &str) -> Vec<Vec<String>> {
        self.re
            .captures_iter(__text)
            .map(|__c| {
                (1..__c.len())
                    .map(|__i| {
                        __c.get(__i)
                            .map(|__m| __m.as_str().to_string())
                            .unwrap_or_default()
                    })
                    .collect()
            })
            .collect()
    }
    fn sub(&self, __repl: &str, __text: &str) -> String {
        let mut __translated = String::new();
        let mut __chars = __repl.chars().peekable();
        while let Some(__c) = __chars.next() {
            if __c == '\\' {
                match __chars.peek() {
                    Some(__d) if __d.is_ascii_digit() => {
                        __translated.push('$');
                        __translated.push(__chars.next().unwrap());
                    }
                    Some('g') => {
                        __chars.next();
                        if __chars.peek() == Some(&'<') {
                            __chars.next();
                            __translated.push('$');
                            while let Some(__n) = __chars.next() {
                                if __n == '>' {
                                    break;
                                }
                                __translated.push(__n);
                            }
                        } else {
                            __translated.push_str("$$g");
                        }
                    }
                    Some('\\') => {
                        __chars.next();
                        __translated.push_str("$$");
                    }
                    _ => __translated.push_str("$$"),
                }
            } else if __c == '$' {
                __translated.push_str("$$");
            } else {
                __translated.push(__c);
            }
        }
        self.re
            .replace_all(__text, __translated.as_str())
            .into_owned()
    }
    fn split(&self, __text: &str) -> Vec<String> {
        self.re.split(__text).map(|__s| __s.to_string()).collect()
    }
}

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/music/autoplay.py:1:0)

pub use crate::core::support::panel_v2::as_embed_v2;
// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): edit_message_v2, wrap_panel_view (core/vc/music/autoplay.py:2:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/music/autoplay.py:3:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/music/autoplay.py:4:0)

// import asyncio (mapped)

// import time (mapped)

// import types (types) (erased)

// import logging (mapped)

// UNIMPLEMENTED: import `string` has no Rust mapping (core/vc/music/autoplay.py:9:0)

// import subprocess (mapped)

// import json (mapped)

// import io (mapped)

// import os (mapped)

// UNIMPLEMENTED: import `shlex` has no Rust mapping (core/vc/music/autoplay.py:14:0)

// import tempfile (mapped)

// UNIMPLEMENTED: import `yt_dlp` has no Rust mapping (core/vc/music/autoplay.py:16:0)

// UNIMPLEMENTED: import `struct` has no Rust mapping (core/vc/music/autoplay.py:17:0)

// import math (mapped)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/music/autoplay.py:19:0)

// import threading (mapped)

// import random (mapped)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/music/autoplay.py:22:0)

// UNIMPLEMENTED: import `scipy` has no Rust mapping (core/vc/music/autoplay.py:23:0)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/music/autoplay.py:24:0)

// import re (mapped)

// UNIMPLEMENTED: import `wave` has no Rust mapping (core/vc/music/autoplay.py:26:0)

// UNIMPLEMENTED: import `discord.opus` has no Rust mapping (core/vc/music/autoplay.py:27:0)

// project import `core.vc` resolved via crate::

pub use crate::core::vc::voice_session::VoiceBusy;
// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): SHARED_FEATURES, get_manager (core/vc/music/autoplay.py:29:0)

// UNIMPLEMENTED: project import `core.vc.voice_media` has unresolved symbol(s): add_audio_source, has_audio_source, remove_audio_source (core/vc/music/autoplay.py:30:0)

pub use crate::core::support::legacy::Responder;

pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::MUSIC;
pub use crate::core::support::emojis::SUCCESS;

// UNIMPLEMENTED: project import `core.vc.music.music_activity` has unresolved symbol(s): build_music_activity_snapshot (core/vc/music/autoplay.py:33:0)

// UNIMPLEMENTED: project import `core.vc.music.common` has unresolved symbol(s): * (core/vc/music/autoplay.py:35:0)

// project import `core.vc.music` resolved via crate::

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.sio_music")))
}

pub const MAX_CONSECUTIVE_AUTO: i64 = 10;

pub const RELATED_FETCH_TIMEOUT_SECONDS: f64 = 25.0;

pub const RELATED_LIMIT: i64 = 25;

pub fn __data__YT_ID_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        __XlatePattern::new(&"(?:watch\\?v=|youtu\\.be/|/shorts/)([A-Za-z0-9_-]{6,})")
    })
}

pub fn youtube_video_id(url: Option<String>) -> Option<String> {
    let mut r#match = __data__YT_ID_RE().search(&{
        let __v = (url).clone();
        if __v.is_some() {
            __v
        } else {
            ""
        }
    });
    Some(if (r#match).is_some() {
        r#match.as_ref().unwrap().group(1)
    } else {
        ()
    })
}

pub struct AutoplayMixin {}
impl AutoplayMixin {
    // UNIMPLEMENTED: function `_note_track_started` has unannotated parameter(s): entry, requester_id, auto, title, source_input, is_yt, b62_id, artist (core/vc/music/autoplay.py:60:4)
    pub fn _note_track_finished(&self, guild_id: i64, completed: bool) {
        let mut state = self.get_state(guild_id);
        let mut requester_id = state.get("current_requester_id");
        let mut key = state.get("current_history_key");
        if requester_id && key {
            {
                __xlate_install_exc_hook();
                let mut __try_ret_1: Option<()> = None;
                let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_0 =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                        crate::core::vc::music::history::get_store()
                            .record_outcome(requester_id, key);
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
                                let __h_res_3 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<()> {
                                        __data_logger().debug(&format!(
                                            "{}",
                                            "再生履歴の結果記録に失敗しました"
                                        ));
                                        None
                                    }),
                                );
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
        }
    }
    // UNIMPLEMENTED: function `_autoplay_toggle_impl` has unannotated parameter(s): interaction (core/vc/music/autoplay.py:108:4)
    pub async fn _autoplay_panel_impl(&self, r: Responder) {
        // UNIMPLEMENTED: project import `core.vc.music.ui` has unresolved symbol(s): AutoplayHistoryView (core/vc/music/autoplay.py:137:8)
        let mut state = self.get_state(r.guild.id);
        let mut enabled = state.get("autoplay_enabled", false);
        let mut embed = we();
        let mut view = AutoplayHistoryView(self, r.guild.id, embed);
        (r.send()).await;
    }
    // UNIMPLEMENTED: function `_history_clear_impl` has unannotated parameter(s): interaction (core/vc/music/autoplay.py:153:4)
    // UNIMPLEMENTED: function `_autoplay_exclude_keys` has unannotated parameter(s): state (core/vc/music/autoplay.py:166:4)
    pub async fn _notify_autoplay_capped(&self, guild_id: i64) {
        let mut state = self.get_state(guild_id);
        if state.get("autoplay_notice_sent") {
            return;
        }
        // UNIMPLEMENTED: assignment target is unsupported (core/vc/music/autoplay.py:184:8)
        let mut ctx_or_interaction = state.get("current_ctx") || state.get("current_interaction");
        if ctx_or_interaction.is_some() {
            (self._send_message(ctx_or_interaction)).await;
        }
        (self.update_panel(guild_id)).await;
    }
    pub async fn maybe_autoplay_refill(&self, guild_id: i64) -> bool {
        let mut state = self.get_state(guild_id);
        if !(state.get("autoplay_enabled")) || state.get("autoplay_stopped") {
            return false;
        }
        if state.get("autoplay_auto_count", 0) >= MAX_CONSECUTIVE_AUTO {
            (self._notify_autoplay_capped(guild_id)).await;
            return false;
        }
        let mut guild = self.bot.get_guild(guild_id);
        let mut vc = if guild { guild.voice_client } else { () };
        if vc.is_none() || !(vc.is_connected()) {
            return false;
        }
        let mut channel = getattr(vc, "channel", ());
        let mut members = {
            let __v = (channel
                .get("members")
                .cloned()
                .unwrap_or(serde_json::json!(())))
            .clone();
            if __truthy(&__v) {
                __v
            } else {
                vec![]
            }
        }
        .into_iter()
        .filter(|m| !(__truthy(&getattr(m, "bot", false))))
        .map(|m| m)
        .collect::<Vec<_>>();
        if !(members) {
            return false;
        }
        if state["queue"].full() {
            return false;
        }
        let mut store = crate::core::vc::music::history::get_store();
        store.maybe_flush();
        let mut histories = members
            .into_iter()
            .map(|m| (m.id, store.user_tracks(m.id)))
            .collect::<std::collections::HashMap<_, _>>();
        let mut related = (self._fetch_related_tracks(guild_id, state)).await;
        let mut global_pool = store.all_tracks();
        let mut exclude = self._autoplay_exclude_keys(state);
        let mut member_names = members
            .into_iter()
            .map(|m| {
                (m.id, {
                    let __v = (getattr(m, "display_name", ())).clone();
                    if __truthy(&__v) {
                        __v
                    } else {
                        {
                            let __v = (getattr(m, "name", "")).clone();
                            if __truthy(&__v) {
                                __v
                            } else {
                                "メンバー"
                            }
                        }
                    }
                })
            })
            .collect::<std::collections::HashMap<_, _>>();
        for _attempt in 0..3 {
            let mut picked = history.select_autoplay_candidate();
            if picked.is_none() {
                return false;
            }
            let (mut candidate, mut kind) = picked;
            let mut track = (self._candidate_to_queue_track(guild_id, candidate)).await;
            if track.is_none() {
                exclude.add(candidate.get("key"));
                continue;
            }
            if kind == "history" {
                let mut label = format!(
                    "{}の履歴から",
                    member_names.get(candidate.get("user_id"), "メンバー")
                );
            } else if kind == "related" {
                let mut label = "関連曲";
            } else {
                let mut label = "よく聴かれている曲";
            }
            let mut ok = (self.enqueue_track(guild_id, track)).await;
            if !(ok) {
                return false;
            }
            // UNIMPLEMENTED: assignment target is unsupported (core/vc/music/autoplay.py:257:12)
            if candidate.get("user_id") {
                // UNIMPLEMENTED: assignment target is unsupported (core/vc/music/autoplay.py:259:16)
            }
            return true;
        }
        false
    }
    // UNIMPLEMENTED: function `_candidate_to_queue_track` has unannotated parameter(s): candidate (core/vc/music/autoplay.py:263:4)
    pub async fn _autoplay_prefetch(&self, guild_id: i64) {
        // UNIMPLEMENTED: except handler for unmodeled exception `asyncio.CancelledError` is unsupported (inheritance hierarchy cannot be verified statically) (core/vc/music/autoplay.py:282:8)
    }
    // UNIMPLEMENTED: function `_fetch_related_tracks` has unannotated parameter(s): state (core/vc/music/autoplay.py:299:4)
    // UNIMPLEMENTED: function _extract_flat_entries: return type annotation has no Rust equivalent in v1 (core/vc/music/autoplay.py:363:4)
}

fn main() {}
