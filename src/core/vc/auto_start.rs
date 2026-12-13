//! VC参加時の自動開始（/support「通知」>「VC参加時の自動開始」）。
//!
//! ボットが VC へ新規に参加したとき、ギルド設定で ON になっている共有機能を
//! 自動で開始する。対象は接続を共有できる4機能（SHARED_FEATURES）だけ:
//!
//! - 読み上げ (tts)
//! - 文字起こし (transcribe)
//! - ミュージックパネル (music_panel) — 音楽セッションに操作パネルを出す
//! - グローバルVC (global) — ルーム名の事前設定が必須
//!
//! 録音・カラオケ・やまびこ・ボイスチェンジャー等の排他機能は、共有接続と
//! 競合して参加自体を壊しかねないため自動開始の対象にしない。
//!
//! 発動は VoiceSessionManager.acquire が新規セッションを作ったときだけ
//! （fresh_session_hook 経由）。再起動復旧（main.py の _restore_voice_sessions）
//! の間は restore_suppression() で抑止し、復旧の既存仕様を優先する。

use std::collections::HashMap;

use std::collections::HashSet;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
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
fn __str_of(v: &serde_json::Value) -> String {
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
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
        "Forbidden" | "NotFound" => Some("HTTPException"),
        "HTTPException" | "RateLimited" | "GatewayNotFound" => Some("DiscordException"),
        "ClientException" | "CommandError" | "ExtensionError" => Some("DiscordException"),
        "InteractionResponded"
        | "LoginFailure"
        | "ConnectionClosed"
        | "PrivilegedIntentsRequired"
        | "InvalidData" => Some("ClientException"),
        "ExtensionFailed"
        | "ExtensionNotFound"
        | "NoEntryPointError"
        | "ExtensionAlreadyLoaded"
        | "ExtensionNotLoaded" => Some("ExtensionError"),
        "DiscordException" => Some("Exception"),
        "ClientError" => Some("Exception"),
        "ClientResponseError" | "ClientConnectionError" | "ClientPayloadError" => {
            Some("ClientError")
        }
        "CancelledError" => Some("BaseException"),
        "ParseError" => Some("SyntaxError"),
        "gaierror" => Some("OSError"),
        "HTTPError" => Some("URLError"),
        "URLError" => Some("OSError"),
        "ZoneInfoNotFoundError" => Some("KeyError"),
        "PackageNotFoundError" => Some("ModuleNotFoundError"),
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
        let target = target.rsplit('.').next().unwrap_or(target);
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
fn __xlate_monotonic() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f64()
}
fn __xlate_time_sleep(secs: f64) {
    if secs < 0.0 {
        __xlate_raise(
            "ValueError",
            "sleep length must be non-negative".to_string(),
        );
    }
    std::thread::sleep(std::time::Duration::from_secs_f64(secs));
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

// UNIMPLEMENTED: import `contextlib` has no Rust mapping (core/vc/auto_start.py:22:0)

// UNIMPLEMENTED: import `contextvars` has no Rust mapping (core/vc/auto_start.py:23:0)

// import logging (mapped)

// import time (mapped)

// typing import (Any, Optional) (erased)

pub use crate::core::support::embeds::we;

pub use crate::core::support::legacy::Responder;

pub use crate::core::support::panel_v2::as_embed_v2;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.vc.auto_start"))
}

pub const VC_AUTO_START_SECTION: &str = "vc_auto_start";

pub fn __data_AUTO_START_FEATURES() -> &'static Vec<(String, String, String)> {
    static DATA: std::sync::OnceLock<Vec<(String, String, String)>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            ("tts".to_string(), "読み上げ".to_string(), "tts".to_string()),
            (
                "transcribe".to_string(),
                "文字起こし".to_string(),
                "transcribe".to_string(),
            ),
            (
                "music_panel".to_string(),
                "ミュージックパネル".to_string(),
                "music".to_string(),
            ),
            (
                "global".to_string(),
                "グローバルVC".to_string(),
                "global".to_string(),
            ),
        )
    })
}

// UNIMPLEMENTED: decorator `@contextlib.contextmanager` is unsupported by default (core/vc/auto_start.py:53:0)
pub fn restore_suppression() {
    let mut token = _RESTORING.set(true);
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<()> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                // UNIMPLEMENTED: expression Yield is not supported in v1 (core/vc/auto_start.py:57:8)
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
                __try_pend_2 = Some(__payload);
            }
        }
        _RESTORING.reset(token);
        if let Some(__p) = __try_pend_2 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_1 {
            return;
        }
    }
}

pub fn is_restoring() -> bool {
    _RESTORING.get()
}

pub fn __global__SELF_STARTED() -> &'static std::sync::Mutex<HashMap<i64, (String, f64)>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<HashMap<i64, (String, f64)>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

pub const _SELF_STARTED_TTL: f64 = 60.0;

pub fn note_self_started(guild_id: i64, key: String) {
    {
        let __k = guild_id;
        let __v = (key, __xlate_monotonic());
        __global__SELF_STARTED().lock().unwrap().insert(__k, __v);
    }
}

pub fn _consume_self_started(guild_id: i64, key: String) -> bool {
    let mut entry = __global__SELF_STARTED()
        .lock()
        .unwrap()
        .clone()
        .get(&guild_id)
        .cloned();
    if entry.is_none() {
        return false;
    }
    let (mut noted_key, mut noted_at) = entry.clone().unwrap();
    if noted_key != key || __xlate_monotonic() - noted_at > _SELF_STARTED_TTL {
        return false;
    }
    {
        let __ga0 = guild_id;
        let __ga1 = ();
        let mut __g = __global__SELF_STARTED().lock().unwrap();
        __g.remove(&__ga0).unwrap_or(__ga1)
    };
    true
}

pub fn get_vc_auto_start_settings(
    store: crate::core::support::guild_settings::GuildSettings,
    guild_id: i64,
) -> Value {
    let mut raw = store.get(guild_id, VC_AUTO_START_SECTION.to_string());
    if !(raw.is_object()) {
        raw = serde_json::Value::Object(vec![].into_iter().collect());
    }
    let mut settings: Value = serde_json::Value::Object(vec![].into_iter().collect());
    for (key, _label, _session_feature) in __data_AUTO_START_FEATURES() {
        settings[key] = serde_json::to_value(
            &(if ({
                let __v = &(__get(&raw, &key));
                (__v.is_boolean())
            }) {
                (__get(&raw, &key)).clone()
            } else {
                serde_json::to_value(&(false)).unwrap()
            }),
        )
        .unwrap();
    }
    let mut room = __get(&raw, "global_room");
    settings["global_room"] = serde_json::to_value(
        &(if (room.is_string())
            && !(room.as_str().unwrap().to_string().trim().to_string()).is_empty()
        {
            Some(room.as_str().unwrap().to_string().trim().to_string())
        } else {
            {
                let _ = (());
                None
            }
        }),
    )
    .unwrap();
    let mut password = __get(&raw, "global_password");
    settings["global_password"] = serde_json::to_value(
        &(if __truthy(
            &({
                let __v = (password.is_string()).clone();
                if __v {
                    (password.as_str().unwrap().to_string()).clone()
                } else {
                    serde_json::to_value(&(__v)).unwrap()
                }
            }),
        ) {
            Some(password.as_str().unwrap().to_string())
        } else {
            {
                let _ = (());
                None
            }
        }),
    )
    .unwrap();
    settings
}

pub fn plan_auto_start(
    settings: &Value,
    active_session_features: HashSet<String>,
) -> (Vec<String>, Vec<(String, String)>) {
    let mut start: Vec<String> = Vec::<String>::new();
    let mut skipped: Vec<(String, String)> = Vec::<(String, String)>::new();
    for (key, _label, session_feature) in __data_AUTO_START_FEATURES() {
        if !(__truthy(&(__get(&settings, &key)))) {
            continue;
        }
        if key.as_str() != "music_panel" && active_session_features.contains(&session_feature) {
            continue;
        }
        if key.as_str() == "global" && !(__truthy(&(__get(&settings, "global_room")))) {
            skipped.push((key, "ルーム名が未設定".to_string()));
            continue;
        }
        start.push(key.clone());
    }
    (start, skipped)
}

pub fn _flatten_send(
    content: &Value,
    embed: Option<Value>,
    _kwargs: HashMap<String, Value>,
) -> String {
    if __truthy(&(content)) {
        return __str_of(&content);
    }
    if embed.is_some() {
        let mut parts = vec![
            embed
                .clone()
                .unwrap()
                .get("title")
                .cloned()
                .unwrap_or(serde_json::to_value(&(())).unwrap()),
            embed
                .clone()
                .unwrap()
                .get("description")
                .cloned()
                .unwrap_or(serde_json::to_value(&(())).unwrap()),
        ];
        return (parts
            .iter()
            .cloned()
            .filter(|p| {
                let _ = (p);
                false
            })
            .map(|p| format!("{}", p)))
        .collect::<Vec<_>>()
        .join("\n");
    }
    "".to_string()
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct _CaptureContext {
    pub guild: Option<Value>,
    pub channel: Option<Value>,
    pub author: Option<Value>,
    pub sent: Vec<String>,
}
impl _CaptureContext {
    pub fn __xlate_placeholder() -> Self {
        Self {
            guild: None,
            channel: None,
            author: None,
            sent: Vec::new(),
        }
    }
    pub fn new(guild: Value, channel: Value, user: Value) -> Self {
        let mut __this = Self {
            guild: None,
            channel: None,
            author: None,
            sent: Vec::new(),
        };
        __this.guild = Some(guild);
        __this.channel = Some(channel);
        __this.author = Some(user);
        __this.sent = Vec::<String>::new();
        __this
    }
    pub async fn send(&mut self, content: &Value, kwargs: HashMap<String, Value>) {
        let mut text = _flatten_send(content, kwargs.get("embed").cloned(), HashMap::new());
        if !(text).is_empty() {
            self.sent.push(text.clone());
        }
        let _ = ();
    }
}

// UNIMPLEMENTED: class _PostingContext: inheritance from _CaptureContext is not supported in v1 (core/vc/auto_start.py:154:0)

// UNIMPLEMENTED: function `_start_tts` has unannotated parameter(s): bot, ctx (core/vc/auto_start.py:164:0)

// UNIMPLEMENTED: function `_start_transcribe` has unannotated parameter(s): bot, ctx (core/vc/auto_start.py:172:0)

// UNIMPLEMENTED: function `_start_music_panel` has unannotated parameter(s): bot, ctx (core/vc/auto_start.py:185:0)

// UNIMPLEMENTED: function `_start_global` has unannotated parameter(s): bot (core/vc/auto_start.py:194:0)

pub fn __data__STARTERS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::Value::Object(
            vec![
                (
                    ("tts").to_string(),
                    serde_json::to_value(&(_start_tts)).unwrap(),
                ),
                (
                    ("transcribe").to_string(),
                    serde_json::to_value(&(_start_transcribe)).unwrap(),
                ),
                (
                    ("music_panel").to_string(),
                    serde_json::to_value(&(_start_music_panel)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    })
}

// UNIMPLEMENTED: function `_run_one` has unannotated parameter(s): bot, guild, text_channel, user (core/vc/auto_start.py:215:0)

// UNIMPLEMENTED: function `on_fresh_session` has unannotated parameter(s): bot, session, user, text_channel (core/vc/auto_start.py:236:0)

// UNIMPLEMENTED: function `run_auto_start_now` has unannotated parameter(s): bot, session, user, text_channel (core/vc/auto_start.py:290:0)

pub const __all__: &[&str] = &[
    "VC_AUTO_START_SECTION",
    "AUTO_START_FEATURES",
    "FEATURE_LABELS",
    "get_vc_auto_start_settings",
    "plan_auto_start",
    "restore_suppression",
    "is_restoring",
    "note_self_started",
    "on_fresh_session",
    "run_auto_start_now",
];

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut FEATURE_LABELS = __data_AUTO_START_FEATURES()
            .iter()
            .filter_map(|__comp_item| {
                let (key, label, _) = __comp_item.clone();
                Some((key, label))
            })
            .collect::<std::collections::HashMap<_, _>>();
        let mut SESSION_FEATURE_OF = __data_AUTO_START_FEATURES()
            .iter()
            .filter_map(|__comp_item| {
                let (key, _, session_feature) = __comp_item.clone();
                Some((key, session_feature))
            })
            .collect::<std::collections::HashMap<_, _>>();
        // UNIMPLEMENTED: annotated assignment `_RESTORING` has an unsupported type annotation (core/vc/auto_start.py:47:0)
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
