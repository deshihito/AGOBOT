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

use serde_json::Value;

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
fn __xlate_fmt_f64(__v: f64) -> String {
    if __v.is_nan() {
        return "nan".to_string();
    }
    if __v.is_infinite() {
        return if __v.is_sign_negative() {
            "-inf".to_string()
        } else {
            "inf".to_string()
        };
    }
    if __v == 0.0 {
        return if __v.is_sign_negative() {
            "-0.0".to_string()
        } else {
            "0.0".to_string()
        };
    }
    let __abs = __v.abs();
    if __abs >= 1e16 || __abs < 1e-4 {
        let __raw = format!("{:e}", __v);
        if let Some((__mant, __exp_str)) = __raw.split_once('e') {
            let __exp: i32 = __exp_str.parse().unwrap_or(0);
            let __sign = if __exp < 0 { '-' } else { '+' };
            let __exp_abs = __exp.abs();
            return if __exp_abs < 10 {
                format!("{}e{}0{}", __mant, __sign, __exp_abs)
            } else {
                format!("{}e{}{}", __mant, __sign, __exp_abs)
            };
        }
        return __raw;
    }
    let __s = format!("{}", __v);
    if !__s.contains('.') && !__s.contains('e') {
        format!("{}.0", __s)
    } else {
        __s
    }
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

// import dataclasses (mapped)

// UNIMPLEMENTED: import `inspect` has no Rust mapping (core/vc/voice_session.py:27:0)

// import logging (mapped)

// import time (mapped)

// UNIMPLEMENTED: import `typing` has runtime use (Any, Callable) and is not erased (core/vc/voice_session.py:30:0)

pub use crate::core::support::embeds::we;

pub use crate::core::support::emojis::FAILED;

pub use crate::core::support::panel_v2::as_embed_v2;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.vc.voice_session"))
}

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
                    ("/vc の音楽操作パネルから停止").to_string(),
                ),
            ),
            (
                "record".to_string(),
                ("録音".to_string(), ("/vc のパネルから録音停止").to_string()),
            ),
            (
                "echo".to_string(),
                (
                    "やまびこ".to_string(),
                    ("/vc のパネルからやまびこ停止").to_string(),
                ),
            ),
            (
                "transcribe".to_string(),
                (
                    "文字起こし".to_string(),
                    ("/vc のパネルから文字起こし停止").to_string(),
                ),
            ),
            (
                "tts".to_string(),
                (
                    "読み上げ".to_string(),
                    ("/vc のパネルから読み上げ停止").to_string(),
                ),
            ),
            (
                "karaoke".to_string(),
                (
                    "カラオケ".to_string(),
                    ("/vc のパネルからカラオケ停止").to_string(),
                ),
            ),
            (
                "changer".to_string(),
                (
                    "ボイスチェンジャー".to_string(),
                    ("/vc のパネルからボイスチェンジャー停止").to_string(),
                ),
            ),
            (
                "match".to_string(),
                (
                    "ランダム通話".to_string(),
                    ("/vc のパネルからランダム通話退出").to_string(),
                ),
            ),
            (
                "global".to_string(),
                (
                    "グローバルVC".to_string(),
                    ("/vc のパネルからグローバルVC退出").to_string(),
                ),
            ),
            (
                "radio".to_string(),
                (
                    "ラジオ".to_string(),
                    ("/vc のラジオパネルから停止").to_string(),
                ),
            ),
        ])
    })
}

pub fn __data_SHARED_FEATURES() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "music".to_string(),
            "global".to_string(),
            "transcribe".to_string(),
            "tts".to_string(),
            "match".to_string(),
            "radio".to_string(),
        ])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
    })
}

pub fn __data_DEFAULT_NOTICES() -> &'static HashMap<String, Option<String>> {
    static DATA: std::sync::OnceLock<HashMap<String, Option<String>>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::from([("stop".to_string(), { None }), ("time_limit".to_string(), { None }), ("idle".to_string(), Some("ボイスチャンネルに誰もいない状態が{minutes}分続いたため、{label}を終了して退出しました。".to_string())), ("disconnected".to_string(), Some("ボイスチャンネルから切断されたため、{label}を終了しました。".to_string())), ("takeover".to_string(), Some(("{by} さんが{by_label}を始めたため、{label}を終了しました。").to_string())), ("leave".to_string(), Some(("{by} さんが `/vc` で退出操作を実行したため、{label}を終了しました。").to_string()))]))
}

pub fn feature_label(feature: String) -> String {
    (__data_FEATURES()
        .get(&feature)
        .cloned()
        .unwrap_or((feature, "".to_string())))
    .0
}

pub fn stop_hint(feature: String) -> String {
    (__data_FEATURES()
        .get(&feature)
        .cloned()
        .unwrap_or(("".to_string(), ("/vc のパネルからVC退出").to_string())))
    .1
}

// UNIMPLEMENTED: function `_display_name` has unannotated parameter(s): user (core/vc/voice_session.py:85:0)

// UNIMPLEMENTED: function `_is_admin` has unannotated parameter(s): member (core/vc/voice_session.py:89:0)

pub fn _has_humans(channel: Option<Value>) -> bool {
    let mut members = {
        let __v = ({
            let __xlate_default = serde_json::to_value(&(())).unwrap();
            (channel)
                .as_ref()
                .and_then(|__v| __v.get("members").cloned())
                .unwrap_or(__xlate_default)
        })
        .clone();
        if __truthy(&(__v)) {
            __v
        } else {
            serde_json::Value::Array(vec![])
        }
    };
    {
        let __v = (members);
        let mut __items: Vec<Value> = Vec::new();
        if let Some(__o) = __v.as_object() {
            __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
        } else if let Some(__a) = __v.as_array() {
            __items = __a.clone();
        } else if let Some(__s) = __v.as_str() {
            __items = __s
                .chars()
                .map(|__c| Value::String(__c.to_string()))
                .collect();
        }
        __items.into_iter()
    }
    .any(|m| {
        !(__truthy(
            &((*m)
                .get("bot")
                .cloned()
                .unwrap_or(serde_json::to_value(&(false)).unwrap())),
        ))
    })
}

#[derive(Clone, Debug)]
pub struct VoiceLease {
    pub feature: String,
    pub user_id: i64,
    pub user_name: String,
    pub started_at: f64,
    pub cleanup: Option<Cleanup>,
    pub text_channel: Value,
}
impl std::fmt::Display for VoiceLease {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "VoiceLease(")?;
        write!(
            __f,
            "feature='{}'",
            self.feature.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "user_id={}", self.user_id)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "user_name='{}'",
            self.user_name.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "started_at={}", __xlate_fmt_f64(self.started_at))?;
        write!(__f, ", ")?;
        write!(__f, "cleanup={:?}", self.cleanup)?;
        write!(__f, ", ")?;
        write!(__f, "text_channel={:?}", self.text_channel)?;
        write!(__f, ")")
    }
}
impl VoiceLease {
    pub fn __xlate_placeholder() -> Self {
        Self {
            feature: String::new(),
            user_id: 0i64,
            user_name: String::new(),
            started_at: 0.0f64,
            cleanup: None,
            text_channel: serde_json::Value::Null,
        }
    }
    pub fn new(
        feature: String,
        user_id: i64,
        user_name: String,
        started_at: f64,
        cleanup: Option<Cleanup>,
        text_channel: &Value,
    ) -> Self {
        Self {
            feature,
            user_id,
            user_name,
            started_at,
            cleanup,
            text_channel: (text_channel).clone(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct VoiceSession {
    pub guild: Value,
    pub feature: String,
    pub user_id: i64,
    pub user_name: String,
    pub channel_id: Option<i64>,
    pub started_at: f64,
    pub cleanup: Option<Cleanup>,
    pub text_channel: Value,
    pub vc: Value,
    pub idle_task: Option<Task>,
    pub idle_exempt: bool,
    pub shared_leases: HashMap<String, VoiceLease>,
}
impl std::fmt::Display for VoiceSession {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "VoiceSession(")?;
        write!(__f, "guild={:?}", self.guild)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "feature='{}'",
            self.feature.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "user_id={}", self.user_id)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "user_name='{}'",
            self.user_name.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "channel_id={:?}", self.channel_id)?;
        write!(__f, ", ")?;
        write!(__f, "started_at={}", __xlate_fmt_f64(self.started_at))?;
        write!(__f, ", ")?;
        write!(__f, "cleanup={:?}", self.cleanup)?;
        write!(__f, ", ")?;
        write!(__f, "text_channel={:?}", self.text_channel)?;
        write!(__f, ", ")?;
        write!(__f, "vc={:?}", self.vc)?;
        write!(__f, ", ")?;
        write!(__f, "idle_task={:?}", self.idle_task)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "idle_exempt={}",
            if self.idle_exempt { "True" } else { "False" }
        )?;
        write!(__f, ", ")?;
        write!(__f, "shared_leases={:?}", self.shared_leases)?;
        write!(__f, ")")
    }
}
impl VoiceSession {
    pub fn __xlate_placeholder() -> Self {
        Self {
            guild: serde_json::Value::Null,
            feature: String::new(),
            user_id: 0i64,
            user_name: String::new(),
            channel_id: None,
            started_at: 0.0f64,
            cleanup: None,
            text_channel: serde_json::Value::Null,
            vc: serde_json::Value::Null,
            idle_task: None,
            idle_exempt: false,
            shared_leases: std::collections::HashMap::new(),
        }
    }
    pub fn new(
        guild: &Value,
        feature: String,
        user_id: i64,
        user_name: String,
        channel_id: Option<i64>,
        started_at: f64,
        cleanup: Option<Cleanup>,
        text_channel: &Value,
        vc: &Value,
        idle_task: Option<Task>,
        idle_exempt: bool,
        shared_leases: HashMap<String, VoiceLease>,
    ) -> Self {
        Self {
            guild: (guild).clone(),
            feature,
            user_id,
            user_name,
            channel_id,
            started_at,
            cleanup,
            text_channel: (text_channel).clone(),
            vc: (vc).clone(),
            idle_task,
            idle_exempt,
            shared_leases,
        }
    }
    pub fn guild_id(&self) -> i64 {
        (self
            .guild
            .get("id")
            .cloned()
            .unwrap_or(serde_json::Value::Null))
        .as_i64()
        .unwrap()
    }
    pub fn label(&self) -> String {
        feature_label(self.feature)
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct VoiceBusy {
    pub message: String,
}
impl VoiceBusy {
    pub fn new(message: String) -> Self {
        Self { message }
    }
    pub fn __xlate_placeholder() -> Self {
        Self {
            message: String::new(),
        }
    }
}
impl std::fmt::Display for VoiceBusy {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

// UNIMPLEMENTED: class VoiceSessionManager: field `bot` has no usable type annotation (from the __init__ parameter) (core/vc/voice_session.py:145:0)

// UNIMPLEMENTED: function `get_manager` has unannotated parameter(s): bot (core/vc/voice_session.py:495:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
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
