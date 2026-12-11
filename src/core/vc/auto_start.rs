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

// UNIMPLEMENTED: import `contextlib` has no Rust mapping (core/vc/auto_start.py:22:0)

// UNIMPLEMENTED: import `contextvars` has no Rust mapping (core/vc/auto_start.py:23:0)

// import logging (mapped)

// import time (mapped)

// typing import (Any, Optional) (erased)

// UNIMPLEMENTED: project import `core.support.embeds` has unresolved symbol(s): we (core/vc/auto_start.py:28:0)

// UNIMPLEMENTED: project import `core.support.legacy` has unresolved symbol(s): Responder (core/vc/auto_start.py:29:0)

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): as_embed_v2 (core/vc/auto_start.py:30:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.vc.auto_start"))
}

pub const VC_AUTO_START_SECTION: &str = "vc_auto_start";

pub fn __data_AUTO_START_FEATURES() -> &'static Vec<(String, String, String)> {
    static DATA: std::sync::OnceLock<Vec<(String, String, String)>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            ("tts", "読み上げ", "tts"),
            ("transcribe", "文字起こし", "transcribe"),
            ("music_panel", "ミュージックパネル", "music"),
            ("global", "グローバルVC", "global"),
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

pub fn __data__SELF_STARTED() -> &'static HashMap<i64, (String, f64)> {
    static DATA: std::sync::OnceLock<HashMap<i64, (String, f64)>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

pub const _SELF_STARTED_TTL: f64 = 60.0;

pub fn note_self_started(guild_id: i64, key: String) {
    __data__SELF_STARTED().insert(guild_id, (key, __xlate_monotonic()));
}

pub fn _consume_self_started(guild_id: i64, key: String) -> bool {
    let mut entry = __data__SELF_STARTED().get(&guild_id).cloned();
    if entry.is_none() {
        return false;
    }
    let (mut noted_key, mut noted_at) = entry;
    if noted_key != key || __xlate_monotonic() - noted_at > _SELF_STARTED_TTL {
        return false;
    }
    __data__SELF_STARTED().remove(&guild_id).unwrap_or(());
    true
}

// UNIMPLEMENTED: function `get_vc_auto_start_settings` has unannotated parameter(s): store (core/vc/auto_start.py:88:0)

// UNIMPLEMENTED: function `plan_auto_start` has unannotated parameter(s): settings (core/vc/auto_start.py:103:0)

// UNIMPLEMENTED: function `_flatten_send` has unannotated parameter(s): content, embed (core/vc/auto_start.py:125:0)

// UNIMPLEMENTED: class _CaptureContext: field `guild` has no usable type annotation (from the __init__ parameter) (core/vc/auto_start.py:134:0)

// UNIMPLEMENTED: class _PostingContext: inheritance from _CaptureContext is not supported in v1 (core/vc/auto_start.py:154:0)

// UNIMPLEMENTED: function `_start_tts` has unannotated parameter(s): bot, ctx (core/vc/auto_start.py:164:0)

// UNIMPLEMENTED: function `_start_transcribe` has unannotated parameter(s): bot, ctx (core/vc/auto_start.py:172:0)

// UNIMPLEMENTED: function `_start_music_panel` has unannotated parameter(s): bot, ctx (core/vc/auto_start.py:185:0)

// UNIMPLEMENTED: function `_start_global` has unannotated parameter(s): bot, ctx, settings (core/vc/auto_start.py:194:0)

pub fn __data__STARTERS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| serde_json::json!({ "tts": _start_tts, "transcribe": _start_transcribe, "music_panel": _start_music_panel }))
}

// UNIMPLEMENTED: function `_run_one` has unannotated parameter(s): bot, guild, text_channel, user, settings (core/vc/auto_start.py:215:0)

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
