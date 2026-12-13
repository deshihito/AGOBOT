//! BOT fixer ①: AGOコマンド制限（/support「モデレーション」>「BOT fixer」）。
//!
//! ギルド管理者が AGO BOT 自身の機能（レジストリのアクション）をギルド単位で
//! 制限するための判定とレート制限カウンタ。設定は GuildSettings の
//! ``command_control`` セクションに保存する:
//!
//! - mode: ``off``（制限なし＝既定）/ ``deny``（リストしたアクションを使えない）/
//!   ``allow``（リストしたアクションしか使えない）
//! - actions: 対象アクションID（``general:xxx`` 等の完全ID）のリスト
//! - rates: アクションID -> {"count": N, "window_seconds": S}。
//!   そのギルドでそのユーザーは期間内に N 回まで（ユーザー単位）。
//!
//! 執行は各ルートの dispatch 入口（general / vc / support / game / help）が
//! 共通ヘルパー ``guard`` を呼ぶ形に寄せ、二重実装を避ける。右クリック
//! メニュー等のメッセージ経由の入口と常駐処理は原則対象外だが、メッセージ
//! 発動の3機能（今北産業／コメントガチャ／おみくじ）は ``guard_message``
//! で対象に含める。おみくじはパネル入口と共通の ``general:omikuji`` で
//! 判定し、今北産業とコメントガチャはメッセージ専用IDで判定する。
//!
//! ロックアウト防止:
//! - 設定アクション自身（support:bot_fixer）は常に対象外。
//! - ギルド管理者（administrator / manage_guild）は制限・レート制限とも対象外。
//!
//! レートのカウンタはメモリ内（再起動でリセットされる）。

use std::collections::HashMap;

use std::collections::HashSet;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
fn __get_or(v: &serde_json::Value, k: &str, default: serde_json::Value) -> serde_json::Value {
    v.get(k).cloned().unwrap_or(default)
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
fn __truediv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
    }
    a / b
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

// import math (mapped)

// import time (mapped)

// import collections (mapped)

// import dataclasses (mapped)

// typing import (Any, Optional) (erased)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.command_control"))
}

pub const COMMAND_CONTROL_SECTION: &str = "command_control";

pub const SELF_ACTION_ID: &str = "support:bot_fixer";

pub fn __data_SELF_ACTION_IDS() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            SELF_ACTION_ID.to_string(),
            "support:bot_fixer_bots".to_string(),
            "support:bot_fixer_rates".to_string(),
        ])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
    })
}

pub const OMIKUJI_ACTION_ID: &str = "general:omikuji";

pub const IMAKITA_ACTION_ID: &str = "general:imakita";

pub const COMMENTGACHA_ACTION_ID: &str = "general:commentgacha";

pub fn __data_MESSAGE_ONLY_ACTION_LABELS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::Value::Object(
            vec![
                (
                    (IMAKITA_ACTION_ID).to_string(),
                    serde_json::to_value(&("今北産業")).unwrap(),
                ),
                (
                    (COMMENTGACHA_ACTION_ID).to_string(),
                    serde_json::to_value(&("コメントガチャ")).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    })
}

pub const MODE_OFF: &str = "off";

pub const MODE_DENY: &str = "deny";

pub const MODE_ALLOW: &str = "allow";

pub fn __data_MODES() -> &'static (String, String, String) {
    static DATA: std::sync::OnceLock<(String, String, String)> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            MODE_OFF.to_string(),
            MODE_DENY.to_string(),
            MODE_ALLOW.to_string(),
        )
    })
}

pub fn __data_MODE_LABELS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::Value::Object(
            vec![
                (
                    (MODE_OFF).to_string(),
                    serde_json::to_value(&("制限なし")).unwrap(),
                ),
                (
                    (MODE_DENY).to_string(),
                    serde_json::to_value(&("禁止リスト")).unwrap(),
                ),
                (
                    (MODE_ALLOW).to_string(),
                    serde_json::to_value(&("許可リストのみ")).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    })
}

pub const RESTRICTED_MESSAGE: &str = "このサーバーでは管理者がこの機能の利用を制限しています。";

pub const RATE_MAX_COUNT: i64 = 1000;

pub fn __data_RATE_MAX_WINDOW_SECONDS() -> &'static i64 {
    static DATA: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    DATA.get_or_init(|| 7 * 24 * 60 * 60)
}

pub fn normalize_settings(mut raw: &Value) -> Value {
    if !(raw.is_object()) {
        raw = serde_json::Value::Object(vec![].into_iter().collect());
    }
    let mut mode = __get(&raw, "mode");
    if !__data_MODES().contains(&mode) {
        mode = MODE_OFF;
    }
    let mut actions: Vec<String> = Vec::<String>::new();
    let mut seen: HashSet<String> = {
        let __src: HashSet<Value> = (std::collections::HashSet::new());
        __src
            .into_iter()
            .map(|__x| __str_of(&(__x)))
            .collect::<HashSet<String>>()
    };
    for item in {
        let __v = ({
            let __v = (__get(&raw, "actions")).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::Value::Array(vec![])
            }
        });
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
    } {
        if __truthy(
            &({
                let __v = (item.is_string()).clone();
                if __v {
                    {
                        let __v = (item.as_str().unwrap().to_string()).clone();
                        if __truthy(&(__v)) {
                            {
                                let __v = (!__data_SELF_ACTION_IDS()
                                    .contains(&item.as_str().unwrap().to_string()))
                                .clone();
                                if __v {
                                    serde_json::to_value(
                                        &(!seen.contains(&item.as_str().unwrap().to_string())),
                                    )
                                    .unwrap()
                                } else {
                                    serde_json::to_value(&(__v)).unwrap()
                                }
                            }
                        } else {
                            __v
                        }
                    }
                } else {
                    serde_json::to_value(&(__v)).unwrap()
                }
            }),
        ) {
            {
                seen.insert(item.as_str().unwrap().to_string());
            };
            actions.push(item.as_str().unwrap().to_string().clone());
        }
    }
    let mut rates: HashMap<String, HashMap<String, i64>> = HashMap::new();
    let mut raw_rates = __get(&raw, "rates");
    if (raw_rates.is_object()) {
        for (action_id, rule) in raw_rates.as_object().unwrap().iter() {
            if !({
                let _ = &action_id;
                true
            }) || __data_SELF_ACTION_IDS().contains(action_id)
            {
                continue;
            }
            if !(rule.is_object()) {
                continue;
            }
            let mut count: i64 = 0i64;
            let mut window: i64 = 0i64;
            {
                __xlate_install_exc_hook();
                let mut __try_ret_2: Option<Value> = None;
                let mut __try_pend_3: Option<Box<dyn std::any::Any + Send>> = None;
                let mut __try_jump_0: u8 = 0;
                let __try_res_1 =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Value> {
                        count = (__get(&rule, "count") as i64);
                        window = (__get(&rule, "window_seconds") as i64);
                        None
                    }));
                match __try_res_1 {
                    Ok(__r) => {
                        if __r.is_some() {
                            __try_ret_2 = __r;
                        } else {
                        }
                    }
                    Err(__payload) => {
                        if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                            let __exc = __exc.clone();
                            if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                                let __h_res_4 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<Value> {
                                        {
                                            __try_jump_0 = 2;
                                            return None;
                                        }
                                        None
                                    }),
                                );
                                match __h_res_4 {
                                    Ok(__hr) => {
                                        __try_ret_2 = __hr;
                                    }
                                    Err(__hp) => {
                                        __try_pend_3 = Some(__hp);
                                    }
                                }
                            } else {
                                __try_pend_3 = Some(__payload);
                            }
                        } else {
                            __try_pend_3 = Some(__payload);
                        }
                    }
                }
                if let Some(__p) = __try_pend_3 {
                    std::panic::resume_unwind(__p);
                }
                if let Some(__v) = __try_ret_2 {
                    return __v;
                }
                if __try_jump_0 == 1 {
                    break;
                } else if __try_jump_0 == 2 {
                    continue;
                }
            }
            if {
                let __cmp_5 = count;
                (1 <= __cmp_5) && (__cmp_5 <= RATE_MAX_COUNT)
            } && {
                let __cmp_6 = window;
                (1 <= __cmp_6) && (__cmp_6 <= __data_RATE_MAX_WINDOW_SECONDS())
            } {
                rates.insert(
                    action_id.to_string(),
                    serde_json::Value::Object(
                        vec![
                            (
                                ("count").to_string(),
                                serde_json::to_value(&(count)).unwrap(),
                            ),
                            (
                                ("window_seconds").to_string(),
                                serde_json::to_value(&(window)).unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ),
                );
            }
        }
    }
    serde_json::Value::Object(
        vec![
            (("mode").to_string(), (mode).clone()),
            (
                ("actions").to_string(),
                serde_json::to_value(&(actions)).unwrap(),
            ),
            (
                ("rates").to_string(),
                serde_json::to_value(&(rates)).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

pub fn get_settings(
    store: crate::core::support::guild_settings::GuildSettings,
    guild_id: i64,
) -> Value {
    normalize_settings(&(store.get(guild_id, COMMAND_CONTROL_SECTION.to_string())))
}

pub fn is_manager(user: &Value) -> bool {
    let mut perms = user
        .get("guild_permissions")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    {
        let _ = &perms;
        false
    }
    || {
        let _ = &perms;
        false
    }
}

pub fn mode_blocks(settings: &Value, action_id: String) -> bool {
    if __data_SELF_ACTION_IDS().contains(&action_id) {
        return false;
    }
    let mut mode = __get_or(
        &settings,
        "mode",
        serde_json::to_value(&(MODE_OFF)).unwrap(),
    );
    let mut listed = {
        let __v = (__get(&settings, "actions")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::Value::Array(vec![])
        }
    }
    .get(&action_id)
    .is_some();
    if mode.as_str() == Some(MODE_DENY) {
        return listed;
    }
    if mode.as_str() == Some(MODE_ALLOW) {
        return !(listed);
    }
    false
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct RateCounter {
    pub _clock: Option<Value>,
    pub _hits: Value,
}
impl RateCounter {
    pub fn __xlate_placeholder() -> Self {
        Self {
            _clock: None,
            _hits: serde_json::Value::Null,
        }
    }
    pub fn new(clock: Value) -> Self {
        let mut __this = Self {
            _clock: None,
            _hits: serde_json::Value::Null,
        };
        __this._clock = Some(clock);
        __this._hits = serde_json::Value::Object(vec![].into_iter().collect());
        __this
    }
    pub fn _prune<__T0, __T1, __T2>(&mut self, __arg0: __T0, __arg1: __T1, __arg2: __T2) {
        todo!("UNIMPLEMENTED: method `_prune` has unannotated parameter `key`")
    }
    pub fn check_and_record(
        &mut self,
        guild_id: i64,
        user_id: i64,
        action_id: String,
        count: i64,
        window_seconds: i64,
        mut now: Option<f64>,
    ) -> Option<f64> {
        now = if now.is_none() {
            self._clock()
        } else {
            now.unwrap()
        };
        let mut key = (guild_id, user_id, action_id);
        let mut hits = self._prune(key, (window_seconds as f64), now);
        if ((hits).len() as i64) >= count {
            return (0.0).max(window_seconds - (now - hits[0 as usize]));
        }
        hits.push(now);
        self._hits[key] = serde_json::to_value(&(hits)).unwrap();
        {
            None
        }
    }
    pub fn reset(&mut self) {
        {
            (self._hits).as_object_mut().unwrap().clear();
        };
    }
}

pub fn __data__DEFAULT_COUNTER() -> &'static RateCounter {
    static DATA: std::sync::OnceLock<RateCounter> = std::sync::OnceLock::new();
    DATA.get_or_init(|| RateCounter::new(serde_json::to_value(&(time.monotonic)).unwrap()))
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Verdict {
    pub allowed: bool,
    pub reason: Option<String>,
    pub retry_after: Option<f64>,
}
impl std::fmt::Display for Verdict {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "Verdict(")?;
        write!(
            __f,
            "allowed={}",
            if self.allowed { "True" } else { "False" }
        )?;
        write!(__f, ", ")?;
        write!(__f, "reason={:?}", self.reason)?;
        write!(__f, ", ")?;
        write!(__f, "retry_after={:?}", self.retry_after)?;
        write!(__f, ")")
    }
}
impl Verdict {
    pub fn __xlate_placeholder() -> Self {
        Self {
            allowed: false,
            reason: None,
            retry_after: None,
        }
    }
    pub fn new(allowed: bool, reason: Option<String>, retry_after: Option<f64>) -> Self {
        Self {
            allowed,
            reason,
            retry_after,
        }
    }
}

pub fn check(
    settings: &Value,
    action_id: String,
    guild_id: i64,
    user_id: i64,
    manager: bool,
    mut counter: Option<RateCounter>,
    now: Option<f64>,
) -> Verdict {
    if manager || __data_SELF_ACTION_IDS().contains(&action_id) {
        return Verdict::new(true, { None }, { None });
    }
    if mode_blocks(settings, action_id) {
        return Verdict::new(false, Some("restricted".to_string()), { None });
    }
    let mut rule = __get(
        &{
            let __v = (__get(&settings, "rates")).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::Value::Object(vec![].into_iter().collect())
            }
        },
        &action_id,
    );
    if __truthy(&(rule)) {
        counter = Some({
            let __v = (counter).clone();
            if (__v).as_ref().is_some_and(|__x| true) {
                __v.unwrap()
            } else {
                __data__DEFAULT_COUNTER()
            }
        });
        let mut retry = counter.clone().unwrap().check_and_record(
            guild_id,
            user_id,
            action_id,
            ((rule)
                .get("count")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "count")))
                .clone())
            .as_i64()
            .unwrap(),
            ((rule)
                .get("window_seconds")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "window_seconds")))
                .clone())
            .as_i64()
            .unwrap(),
            now,
        );
        if retry.is_some() {
            return Verdict::new(false, Some("rate".to_string()), Some(retry.unwrap()));
        }
    }
    Verdict::new(true, { None }, { None })
}

pub fn format_retry_after(seconds: f64) -> String {
    let mut total = std::cmp::max(1, ((seconds as f64).ceil() as i64));
    if total >= 60 {
        return format!(
            "約{}分",
            ((__truediv((total as f64), 60.0) as f64).ceil() as i64)
        );
    }
    format!("約{}秒", total)
}

// UNIMPLEMENTED: function `guard` has unannotated parameter(s): interaction (core/support/command_control.py:198:0)

// UNIMPLEMENTED: function `guard_message` has unannotated parameter(s): message (core/support/command_control.py:238:0)

fn main() {}
