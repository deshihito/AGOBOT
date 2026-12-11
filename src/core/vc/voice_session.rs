//! ボイスチャンネル接続の持ち主を1か所で管理する。
//!
//! Bot はサーバーごとに 1 つしか VC に入れない。以前は録音・やまびこ・文字起こし・カラオケ・
//! ボイスチェンジャー・!saito・!gvc join がそれぞれ「接続中なら強制切断して入り直す」実装だったため、
//! 別の機能を使っている人を黙って追い出していた（バグ10）。
//!
//! 音楽・GVC・読み上げ・文字起こしは、1つの VoiceClient を共有する複数リースとして記録する。
//! PCM再生と受信Sinkは ``core.vc.voice_media`` が合成・多重化し、各機能の停止は自分のリースだけを解放する。
//! それ以外の機能は従来どおり排他的に接続を所有する。
//!
//! - ``acquire()``: 同じVCチャンネルの共有対象機能は同じ接続に追加する。非対応機能は ``VoiceBusy``。
//!   ``force=True`` のときだけ、開始した本人・管理者（または全開始者が VC にいない場合）が排他機能へ切り替えられる。
//! - ``release()``: 指定機能のcleanupだけ実行し、最後のリースが解放されたときに接続を切断する。
//! - ``on_voice_state_update``（Bot に 1 つだけ登録）:
//!   - VC に人がいない状態が ``AUTO_LEAVE_SECONDS`` 続いたら、どの機能でも終了して退出する。
//!   - Bot が外部から切断された（キック・チャンネル削除など）ときも後片付けを呼ぶ。
//!     これでグローバルVC や録音の状態が「接続していないのに使用中」のまま残らない。
//!
//! 各 cog は ``get_manager(bot)`` で共有のインスタンスを取得する。
//! cleanup の中から同じサーバーの ``release()`` を await しないこと（ロックが再入できないため）。
//! 別サーバーを止めたいとき（/voice community の相手側など）は ``asyncio.create_task`` で呼ぶ。

use std::collections::HashMap;

use std::collections::HashSet;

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
        if target == "BaseException" {
            return true;
        }
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.as_str();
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
}

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import dataclasses (mapped)

// UNIMPLEMENTED: import `inspect` has no Rust mapping (core/vc/voice_session.py:27:0)

// import logging (mapped)

// import time (mapped)

// UNIMPLEMENTED: import `typing` has runtime use (Any, Callable) and is not erased (core/vc/voice_session.py:30:0)

// UNIMPLEMENTED: project import `core.support.embeds` has unresolved symbol(s): we (core/vc/voice_session.py:31:0)

pub use crate::core::support::emojis::FAILED;

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): as_embed_v2 (core/vc/voice_session.py:33:0)

pub const AUTO_LEAVE_SECONDS: i64 = 180;

pub const DISCONNECT_GRACE_SECONDS: f64 = 5.0;

pub const RECONNECT_DELAY_SECONDS: f64 = 1.0;

pub fn __data_FEATURES() -> &'static HashMap<String, (String, String)> {
    static DATA: std::sync::OnceLock<HashMap<String, (String, String)>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        HashMap::from([
            (
                "music".to_string(),
                (
                    "音楽再生".to_string(),
                    "/vc の音楽操作パネルから停止".to_string(),
                ),
            ),
            (
                "record".to_string(),
                ("録音".to_string(), "/vc のパネルから録音停止".to_string()),
            ),
            (
                "echo".to_string(),
                (
                    "やまびこ".to_string(),
                    "/vc のパネルからやまびこ停止".to_string(),
                ),
            ),
            (
                "transcribe".to_string(),
                (
                    "文字起こし".to_string(),
                    "/vc のパネルから文字起こし停止".to_string(),
                ),
            ),
            (
                "tts".to_string(),
                (
                    "読み上げ".to_string(),
                    "/vc のパネルから読み上げ停止".to_string(),
                ),
            ),
            (
                "karaoke".to_string(),
                (
                    "カラオケ".to_string(),
                    "/vc のパネルからカラオケ停止".to_string(),
                ),
            ),
            (
                "changer".to_string(),
                (
                    "ボイスチェンジャー".to_string(),
                    "/vc のパネルからボイスチェンジャー停止".to_string(),
                ),
            ),
            (
                "match".to_string(),
                (
                    "ランダム通話".to_string(),
                    "/vc のパネルからランダム通話退出".to_string(),
                ),
            ),
            (
                "global".to_string(),
                (
                    "グローバルVC".to_string(),
                    "/vc のパネルからグローバルVC退出".to_string(),
                ),
            ),
            (
                "radio".to_string(),
                (
                    "ラジオ".to_string(),
                    "/vc のラジオパネルから停止".to_string(),
                ),
            ),
        ])
    })
}

pub fn __data_DEFAULT_NOTICES() -> &'static HashMap<String, Option<String>> {
    static DATA: std::sync::OnceLock<HashMap<String, Option<String>>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::from([("stop".to_string(), ()), ("time_limit".to_string(), ()), ("idle".to_string(), "ボイスチャンネルに誰もいない状態が{minutes}分続いたため、{label}を終了して退出しました。"), ("disconnected".to_string(), "ボイスチャンネルから切断されたため、{label}を終了しました。"), ("takeover".to_string(), "{by} さんが{by_label}を始めたため、{label}を終了しました。"), ("leave".to_string(), "{by} さんが `/vc` で退出操作を実行したため、{label}を終了しました。")]))
}

pub fn feature_label(feature: String) -> String {
    (__data_FEATURES()
        .get(&feature)
        .cloned()
        .unwrap_or((feature, "")))
    .0
}

pub fn stop_hint(feature: String) -> String {
    (__data_FEATURES()
        .get(&feature)
        .cloned()
        .unwrap_or(("", "/vc のパネルからVC退出")))
    .1
}

// UNIMPLEMENTED: function `_display_name` has unannotated parameter(s): user (core/vc/voice_session.py:85:0)

// UNIMPLEMENTED: function `_is_admin` has unannotated parameter(s): member (core/vc/voice_session.py:89:0)

// UNIMPLEMENTED: function `_has_humans` has unannotated parameter(s): channel (core/vc/voice_session.py:97:0)

pub struct VoiceLease {}
impl VoiceLease {
    // UNIMPLEMENTED: class variable `feature` without a value is unsupported (core/vc/voice_session.py:104:4)
    // UNIMPLEMENTED: class variable `user_id` without a value is unsupported (core/vc/voice_session.py:105:4)
    // UNIMPLEMENTED: class variable `user_name` without a value is unsupported (core/vc/voice_session.py:106:4)
    // UNIMPLEMENTED: class variable `started_at` without a value is unsupported (core/vc/voice_session.py:107:4)
    fn __classvar_cleanup() -> Option<Cleanup> {
        static DATA: std::sync::OnceLock<Option<Cleanup>> = std::sync::OnceLock::new();
        DATA.get_or_init(|| ()).clone()
    }
    fn __classvar_text_channel() -> () {
        static DATA: std::sync::OnceLock<()> = std::sync::OnceLock::new();
        DATA.get_or_init(|| ()).clone()
    }
}

pub struct VoiceSession {}
impl VoiceSession {
    // UNIMPLEMENTED: class variable `guild` without a value is unsupported (core/vc/voice_session.py:114:4)
    // UNIMPLEMENTED: class variable `feature` without a value is unsupported (core/vc/voice_session.py:115:4)
    // UNIMPLEMENTED: class variable `user_id` without a value is unsupported (core/vc/voice_session.py:116:4)
    // UNIMPLEMENTED: class variable `user_name` without a value is unsupported (core/vc/voice_session.py:117:4)
    // UNIMPLEMENTED: class variable `channel_id` without a value is unsupported (core/vc/voice_session.py:118:4)
    // UNIMPLEMENTED: class variable `started_at` without a value is unsupported (core/vc/voice_session.py:119:4)
    fn __classvar_cleanup() -> Option<Cleanup> {
        static DATA: std::sync::OnceLock<Option<Cleanup>> = std::sync::OnceLock::new();
        DATA.get_or_init(|| ()).clone()
    }
    fn __classvar_text_channel() -> () {
        static DATA: std::sync::OnceLock<()> = std::sync::OnceLock::new();
        DATA.get_or_init(|| ()).clone()
    }
    fn __classvar_vc() -> () {
        static DATA: std::sync::OnceLock<()> = std::sync::OnceLock::new();
        DATA.get_or_init(|| ()).clone()
    }
    fn __classvar_idle_task() -> () {
        static DATA: std::sync::OnceLock<()> = std::sync::OnceLock::new();
        DATA.get_or_init(|| ()).clone()
    }
    pub const idle_exempt: bool = false;
    fn __classvar_shared_leases() -> HashMap<String, VoiceLease> {
        static DATA: std::sync::OnceLock<HashMap<String, VoiceLease>> = std::sync::OnceLock::new();
        DATA.get_or_init(|| dataclasses.field()).clone()
    }
    pub fn guild_id(&self) -> i64 {
        VoiceSession::__classvar_guild().id
    }
    pub fn label(&self) -> String {
        feature_label(VoiceSession::__classvar_feature())
    }
}

// UNIMPLEMENTED: class VoiceBusy: inheritance from Exception is not supported in v1 (core/vc/voice_session.py:137:0)

// UNIMPLEMENTED: class VoiceSessionManager: field `bot` has no usable type annotation (from the __init__ parameter) (core/vc/voice_session.py:145:0)

// UNIMPLEMENTED: function `get_manager` has unannotated parameter(s): bot (core/vc/voice_session.py:495:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut logger = __XlateLogger::new("core.vc.voice_session");
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<()> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    // project import `core.vc` resolved via crate::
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
                                    let mut voice_restore = ();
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
        let mut SHARED_FEATURES = std::collections::HashSet::from([
            "music".to_string(),
            "global".to_string(),
            "transcribe".to_string(),
            "tts".to_string(),
            "match".to_string(),
            "radio".to_string(),
        ])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>();
        let mut Cleanup = Callable[(vec![str], Any)];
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
