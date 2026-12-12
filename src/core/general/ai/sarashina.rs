//! Sarashina（SB Intuitions）の API クライアント。
//!
//! 音声認識 (ASR) と音声合成 (TTS) を使う。チャットは Luna 側の経路
//! （core/support/server_assist/features/luna_ai.py）が担当する。
//!
//! - ASR: ``POST /audio/transcriptions``（multipart、16kHz モノラル 16bit WAV、最大60秒）
//! - TTS: ``POST /audio/speech``（JSON、非ストリーミング、wav は 24kHz モノラル）
//!
//! キーは複数キー規約で集め、HTTP 429 のときだけ次のキーへ
//! 切り替える。レート制限は ASR 30 RPM / TTS 6 RPM（契約主体×モデル単位）。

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
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
}
fn __xlate_parse_float(s: &str) -> f64 {
    match s.trim().parse::<f64>() {
        Ok(v) => v,
        Err(_) => __xlate_raise(
            "ValueError",
            format!("could not convert string to float: '{}'", s),
        ),
    }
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

// import logging (mapped)

// import os (mapped)

// import time (mapped)

// import collections.abc (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `aiohttp` has no Rust mapping (core/general/ai/sarashina.py:20:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.general.ai.sarashina"))
}

pub const DEFAULT_BASE_URL: &str = "https://api.sarashina.ai/v1";

pub fn __data_VOICES() -> &'static Vec<String> {
    static DATA: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            "aiku".to_string(),
            "aika".to_string(),
            "aoi".to_string(),
            "arisa".to_string(),
            "ayumi".to_string(),
            "daichi".to_string(),
            "haruka".to_string(),
            "hiroto".to_string(),
            "ichika".to_string(),
            "kai".to_string(),
            "kazuki".to_string(),
            "keita".to_string(),
            "kenji".to_string(),
            "kenya".to_string(),
            "kenta".to_string(),
            "kentaro".to_string(),
            "kotaro".to_string(),
            "kyoka".to_string(),
            "mai".to_string(),
            "mana".to_string(),
            "megu".to_string(),
            "mikoto".to_string(),
            "mizuki".to_string(),
            "nagi".to_string(),
            "nanami".to_string(),
            "nana".to_string(),
            "naoki".to_string(),
            "nao".to_string(),
            "natsumi".to_string(),
            "nonoka".to_string(),
            "nozomi".to_string(),
            "osamu".to_string(),
            "rei".to_string(),
            "ren".to_string(),
            "riku".to_string(),
            "rina".to_string(),
            "rinka".to_string(),
            "ryuji".to_string(),
            "ryota".to_string(),
            "saki".to_string(),
            "sakura".to_string(),
            "satoshi".to_string(),
            "sayaka".to_string(),
            "shiori".to_string(),
            "shota".to_string(),
            "shun".to_string(),
            "soma".to_string(),
            "sotaro".to_string(),
            "takumi".to_string(),
            "tamaki".to_string(),
            "tatsuya".to_string(),
            "tsuyoshi".to_string(),
            "yuki".to_string(),
            "yuto".to_string(),
            "yuma".to_string(),
            "yuna".to_string(),
            "yuya".to_string(),
        )
    })
}

pub fn __data_DEFAULT_VOICE() -> &'static String {
    static DATA: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __xlate_index(&__data_VOICES(), 0 as i64))
}

pub const TTS_MAX_CHARS: i64 = 1000;

pub fn _base_url() -> String {
    {
        let __v = ({
            let __chars = "/";
            std::env::var(&"SARASHINA_BASE_URL")
                .unwrap_or_else(|_| DEFAULT_BASE_URL.to_string())
                .trim()
                .to_string()
                .trim_end_matches(|__c: char| __chars.contains(__c))
                .to_string()
        })
        .clone();
        if !(__v).is_empty() {
            __v
        } else {
            DEFAULT_BASE_URL.to_string()
        }
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct SarashinaHTTPError {
    pub message: String,
}
impl SarashinaHTTPError {
    pub fn new(message: String) -> Self {
        Self { message }
    }
    pub fn __xlate_placeholder() -> Self {
        Self {
            message: String::new(),
        }
    }
}
impl std::fmt::Display for SarashinaHTTPError {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

pub const DEFAULT_KEY_COOLDOWN_SECONDS: f64 = 3600.0;

pub const MAX_KEY_COOLDOWN_SECONDS: f64 = 86400.0;

pub fn __global__key_cooldown_until() -> &'static std::sync::Mutex<HashMap<String, f64>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<HashMap<String, f64>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

pub fn api_keys() -> Vec<String> {
    let mut candidates: Vec<Option<String>> = vec![std::env::var(&"SARASHINA_API_KEY").ok()];
    candidates.extend(
        (2..11)
            .collect::<Vec<i64>>()
            .iter()
            .cloned()
            .map(|i| std::env::var(&format!("SARASHINA_API_KEY_{}", i)).ok()),
    );
    candidates.extend(
        std::env::var(&"SARASHINA_API_KEYS")
            .unwrap_or_else(|_| "".to_string())
            .split(&",")
            .map(|__s| __s.to_string())
            .collect::<Vec<String>>(),
    );
    let mut keys: Vec<String> = Vec::<String>::new();
    for candidate in candidates {
        if candidate.is_none() {
            continue;
        }
        let mut key = candidate.clone().unwrap().trim().to_string();
        if __truthy(
            &({
                let __v = (key).clone();
                if !(__v).is_empty() {
                    serde_json::to_value(&(!keys.contains(&(key)))).unwrap()
                } else {
                    serde_json::to_value(&(__v)).unwrap()
                }
            }),
        ) {
            keys.push(key.clone());
        }
    }
    keys
}

pub fn api_key() -> Option<String> {
    let mut keys = api_keys();
    if !(keys).is_empty() {
        Some(__xlate_index(&keys, 0 as i64))
    } else {
        {
            let _ = (());
            None
        }
    }
}

pub fn _retry_after_seconds(retry_after: Option<String>) -> f64 {
    if (retry_after).as_ref().is_some_and(|__x| !__x.is_empty()) {
        let mut value: f64 = 0.0f64;
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<f64> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<f64> {
                    value = __xlate_parse_float(
                        &format!("{}", retry_after.clone().unwrap())
                            .trim()
                            .to_string(),
                    );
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
                        if __xlate_exc_matches(&__exc, "ValueError") {
                            let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<f64> {
                                    return Some(DEFAULT_KEY_COOLDOWN_SECONDS);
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
                return __v;
            }
        }
        return ((value).max(0.0)).min(MAX_KEY_COOLDOWN_SECONDS);
    }
    DEFAULT_KEY_COOLDOWN_SECONDS
}

pub fn _mark_key_cooldown(key: String, retry_after: Option<String>) {
    {
        let __k = key;
        let __v = __xlate_monotonic() + _retry_after_seconds(retry_after);
        __global__key_cooldown_until()
            .lock()
            .unwrap()
            .insert(__k, __v);
    }
}

pub fn _key_attempt_order() -> Vec<(i64, String)> {
    let mut keys = api_keys();
    if !(!(keys).is_empty()) {
        return Vec::<(i64, String)>::new();
    }
    let mut now = __xlate_monotonic();
    let mut indexed = keys
        .iter()
        .enumerate()
        .map(|(__i, __x)| (__i as i64 + 1, __x.clone()))
        .collect::<Vec<_>>()
        .iter()
        .cloned()
        .collect::<Vec<_>>();
    let mut available = indexed
        .iter()
        .filter_map(|__comp_item| {
            let (i, k) = __comp_item.clone();
            if __global__key_cooldown_until()
                .lock()
                .unwrap()
                .clone()
                .get(&k)
                .cloned()
                .unwrap_or(0.0)
                <= now
            {
                Some((i, k))
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    if available {
        return available;
    }
    vec![min(indexed)]
}

pub fn _note_key_429(
    order: Vec<(i64, String)>,
    pos: i64,
    index: i64,
    key: String,
    retry_after: Option<String>,
) {
    _mark_key_cooldown(key, retry_after);
    if pos + 1 < ((order).len() as i64) {
        __data_logger().warning(&format!(
            "Sarashina APIキー #{} が HTTP 429 のため、キー #{} へ切り替えます",
            index,
            (__xlate_index(&order, pos + 1 as i64)).0
        ));
    } else {
        __data_logger().warning(&format!(
            "Sarashina APIキーがすべて HTTP 429 を返しました（最後はキー #{}）",
            index
        ));
    }
}

// UNIMPLEMENTED: function `_with_key_failover` has unannotated parameter(s): attempt (core/general/ai/sarashina.py:131:0)

pub fn _transcription_form(audio: Vec<u8>, filename: String) -> FormData {
    let mut form = aiohttp.FormData();
    form.add_field("model", TRANSCRIPTION_MODEL);
    form.add_field("response_format", "json");
    form.add_field("file", audio);
    form
}

pub async fn transcribe_audio(audio: Vec<u8>, filename: String) -> String {
    let mut timeout = aiohttp.ClientTimeout();
    async fn _attempt(key: String) -> String {
        let mut headers = serde_json::Value::Object(
            vec![(
                ("Authorization").to_string(),
                serde_json::to_value(&(format!("Bearer {}", key))).unwrap(),
            )]
            .into_iter()
            .collect(),
        );
        let mut form = _transcription_form(audio, filename);
        // UNIMPLEMENTED: statement AsyncWith is not supported in v1 (core/general/ai/sarashina.py:172:8)
        if todo!("UNIMPLEMENTED: isinstance target/class is not statically known")
            && todo!("UNIMPLEMENTED: isinstance target/class is not statically known")
        {
            return result["text"].strip();
        }
        __data_logger().warning(&format!(
            "Sarashina 音声認識の応答に text がありません。応答の型: {}",
            r#type(result).__name__
        ));
        __xlate_raise(
            "RuntimeError",
            format!(
                "{}",
                "Sarashina 音声認識 API の応答に文字起こし結果がありませんでした。"
            ),
        );
    }
    __str_of(&((_with_key_failover(_attempt)).await))
}

pub async fn synthesize_speech(text: String, voice: String, speed: f64) -> Vec<u8> {
    if !__data_VOICES().contains(&(voice)) {
        __xlate_raise(
            "ValueError",
            format!("{}", format!("Sarashina の声 '{}' は使えません。", voice)),
        );
    }
    if ((text).chars().count() as i64) > TTS_MAX_CHARS {
        __xlate_raise(
            "ValueError",
            format!(
                "{}",
                format!(
                    "Sarashina TTS は1リクエスト {} 文字までです。",
                    TTS_MAX_CHARS
                )
            ),
        );
    }
    let mut timeout = aiohttp.ClientTimeout();
    let mut payload = serde_json::Value::Object(
        vec![
            (
                ("model").to_string(),
                serde_json::to_value(&(TTS_MODEL)).unwrap(),
            ),
            (
                ("input").to_string(),
                serde_json::to_value(&(text)).unwrap(),
            ),
            (
                ("voice").to_string(),
                serde_json::to_value(&(voice)).unwrap(),
            ),
            (
                ("response_format").to_string(),
                serde_json::to_value(&("wav")).unwrap(),
            ),
            (
                ("speed").to_string(),
                serde_json::to_value(&(speed)).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    );
    async fn _attempt(key: String) -> Vec<u8> {
        let mut headers = serde_json::Value::Object(
            vec![
                (
                    ("Authorization").to_string(),
                    serde_json::to_value(&(format!("Bearer {}", key))).unwrap(),
                ),
                (
                    ("Content-Type").to_string(),
                    serde_json::to_value(&("application/json")).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        // UNIMPLEMENTED: statement AsyncWith is not supported in v1 (core/general/ai/sarashina.py:209:8)
    }
    (_with_key_failover(_attempt)).await
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut TRANSCRIPTION_MODEL = {
            let __v = (std::env::var(&"SARASHINA_ASR_MODEL")
                .unwrap_or_else(|_| "sarashina3.2-asr".to_string())
                .trim()
                .to_string())
            .clone();
            if !(__v).is_empty() {
                __v
            } else {
                "sarashina3.2-asr".to_string()
            }
        };
        let mut TTS_MODEL = {
            let __v = (std::env::var(&"SARASHINA_TTS_MODEL")
                .unwrap_or_else(|_| "sarashina3.2-tts".to_string())
                .trim()
                .to_string())
            .clone();
            if !(__v).is_empty() {
                __v
            } else {
                "sarashina3.2-tts".to_string()
            }
        };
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
